package coupledblowdown

import (
	"errors"
	"math"

	"github.com/blisspixel/fartapp/internal/floatmath"
	"github.com/blisspixel/fartapp/internal/idealmixturereservoir"
	"github.com/blisspixel/fartapp/internal/restrictionflow"
)

// MaxAccuracyEvaluations bounds work independently of retained history size.
const MaxAccuracyEvaluations = 1000000

var (
	ErrInvalidAccuracyOptions    = errors.New("accuracy options are outside the supported range")
	ErrUnsupportedAccuracyConfig = errors.New("accurate blowdown does not support this configuration")
	ErrAccuracyBudgetExhausted   = errors.New("accurate blowdown exhausted its evaluation budget")
	ErrAccuracyNotAchieved       = errors.New("accurate blowdown cannot establish the requested numerical accuracy")
)

// AccuracyOptions has no implicit defaults. RelativeTolerance must be in
// [1e-12, 0.1], AbsoluteTimeToleranceSeconds must be finite and nonnegative,
// and MaxEvaluations must be in [15, MaxAccuracyEvaluations]. The time request
// is absolute tolerance + relative tolerance * elapsed time. Impulse and
// stroke use the relative tolerance alone.
type AccuracyOptions struct {
	RelativeTolerance            float64
	AbsoluteTimeToleranceSeconds float64
	MaxEvaluations               int
}

// AccuracyEvidence describes numerical quadrature on the ideal model path.
// Estimates are not rigorous bounds and exclude input uncertainty, physical
// model error, and floating-point representation of the path and endpoint.
// Error estimates are meaningful only on a nil error return. Work counters
// remain available on failure. ToleranceSatisfied does not imply completed
// discharge: the retained-history step budget can truncate an accurate run.
type AccuracyEvidence struct {
	EstimatedTimeErrorSeconds          float64
	EstimatedImpulseErrorNewtonSeconds float64
	EstimatedStrokeErrorMetres         float64
	RequestedTimeToleranceSeconds      float64
	Evaluations                        int
	AcceptedIntervals                  int
	Refinements                        int
	ToleranceSatisfied                 bool
	DischargeComplete                  bool
}

// SimulateAccurate is an opt-in regularized mass-coordinate integrator. It
// leaves Simulate's left-rate method and existing Config semantics unchanged.
// Flowing cases require positive prescribed area and support both complete
// discharge (MaxTimeSeconds()==0) and controlled fixed-time inversion
// (MaxTimeSeconds()>0) across choking and compliance-cap transitions. Both
// reservoir closures and capped linear compliance are supported. A
// zero-rest-area compliant opening has infinite equalization time and is
// refused. No-flow identities remain supported for every valid Config.
//
// MaxWithdrawalFractionPerStep selects retained mass samples; it does not
// control quadrature accuracy. Every completed mass step has a sample and
// MaxSteps still truncates the history. Completed time reaches the analytical
// equalization endpoint; its stored state is within the reported pressure
// tolerance and is never clamped below back pressure.
func SimulateAccurate(config Config, options AccuracyOptions) (Result, AccuracyEvidence, error) {
	evidence := AccuracyEvidence{}
	if err := validateAccuracyOptions(options); err != nil {
		return Result{}, evidence, err
	}
	if _, err := NewConfig(config.reservoir, config.closure, config.back, config.area,
		config.cd, config.maxFraction, config.maxSteps, config.maxTime); err != nil {
		return Result{}, evidence, err
	}
	flow, err := evaluateState(config.reservoir, config)
	if err != nil {
		return Result{}, evidence, err
	}
	if flow.MassFlow().KilogramsPerSecond() == 0 {
		result, err := Simulate(config)
		evidence.ToleranceSatisfied = err == nil
		evidence.RequestedTimeToleranceSeconds = options.AbsoluteTimeToleranceSeconds
		return result, evidence, err
	}
	if config.area.Prescribed().SquareMetres() == 0 {
		return Result{}, evidence, ErrUnsupportedAccuracyConfig
	}
	path, err := newAccuratePath(config)
	if err != nil {
		return Result{}, evidence, err
	}
	quadrature := accurateQuadrature{path: path, options: options, evidence: &evidence}
	result, err := accurateHistory(config, path, &quadrature, flow)
	if err != nil {
		return Result{}, evidence, err
	}
	evidence.RequestedTimeToleranceSeconds = options.AbsoluteTimeToleranceSeconds + options.RelativeTolerance*result.elapsed
	evidence.ToleranceSatisfied = finite(evidence.RequestedTimeToleranceSeconds) &&
		evidence.EstimatedTimeErrorSeconds <= evidence.RequestedTimeToleranceSeconds &&
		evidence.EstimatedImpulseErrorNewtonSeconds <= options.RelativeTolerance*result.impulse &&
		evidence.EstimatedStrokeErrorMetres <= options.RelativeTolerance*result.signature.strokeLength
	if !evidence.ToleranceSatisfied {
		return Result{}, evidence, ErrAccuracyNotAchieved
	}
	evidence.DischargeComplete = result.stop == StopEqualized
	return result, evidence, nil
}

func validateAccuracyOptions(options AccuracyOptions) error {
	if !finite(options.RelativeTolerance) || options.RelativeTolerance < 1e-12 || options.RelativeTolerance > 0.1 ||
		!finite(options.AbsoluteTimeToleranceSeconds) || options.AbsoluteTimeToleranceSeconds < 0 ||
		options.MaxEvaluations < 15 || options.MaxEvaluations > MaxAccuracyEvaluations {
		return ErrInvalidAccuracyOptions
	}
	return nil
}

func accurateHistory(config Config, path accuratePath, quadrature *accurateQuadrature, initialFlow restrictionflow.Result) (Result, error) {
	result := Result{config: config, final: config.reservoir, stop: StopMaxSteps}
	components := config.reservoir.Components()
	componentOut := make([]accumulator, len(components))
	first, err := retainedSample(0, result.final, initialFlow, componentOut)
	if err != nil {
		return Result{}, err
	}
	result.samples = append(make([]Sample, 0, min(config.maxSteps+1, 64)), first)
	choked := initialFlow.Regime() == restrictionflow.RegimeChoked
	peakMach := initialFlow.ThroatMach().Value()
	x, z := 1.0, 1.0
	var totals, estimated [3]accumulator
	for result.steps < config.maxSteps {
		nextX := math.Max(path.equalMassRatio, x*(1-config.maxFraction))
		if nextX >= x {
			return Result{}, ErrAccuracyNotAchieved
		}
		nextZ := math.Sqrt((nextX - path.equalMassRatio) / path.excessMassRatio)
		if nextZ >= z || !finite(nextZ) {
			return Result{}, ErrAccuracyNotAchieved
		}
		integral, estimate, err := quadrature.integrate(nextZ, z)
		if err != nil {
			return Result{}, err
		}
		hitMaxTime := false
		if config.maxTime > 0 && totals[0].value()+integral[0] > config.maxTime {
			remaining := config.maxTime - totals[0].value()
			if remaining <= 0 {
				return Result{}, ErrAccuracyNotAchieved
			}
			var inversionResidual float64
			nextZ, integral, estimate, inversionResidual, err = invertAccurateTime(
				path, quadrature, nextZ, z, integral[0], remaining, config.maxTime,
			)
			if err != nil {
				return Result{}, err
			}
			estimate[0] += inversionResidual
			nextX = path.equalMassRatio + path.excessMassRatio*nextZ*nextZ
			hitMaxTime = true
		} else if config.maxTime > 0 && nextZ > 0 && totals[0].value()+integral[0] == config.maxTime {
			hitMaxTime = true
		}
		for index := range totals {
			totals[index].add(integral[index])
			estimated[index].add(estimate[index])
			if !finite(totals[index].value()) || !finite(estimated[index].value()) {
				return Result{}, ErrAccuracyNotAchieved
			}
		}
		nextState, realizedX, err := path.state(nextX, nextZ == 0 && !hitMaxTime)
		if err != nil {
			return Result{}, err
		}
		if nextState.TotalMass().Kilograms() >= result.final.TotalMass().Kilograms() || totals[0].value() <= result.elapsed {
			return Result{}, ErrAccuracyNotAchieved
		}
		for index, component := range nextState.Components() {
			out := components[index].Mass().Kilograms() - component.Mass().Kilograms()
			if out <= componentOut[index].value() {
				return Result{}, ErrAccuracyNotAchieved
			}
			componentOut[index] = accumulator{sum: out}
		}
		flow, err := evaluateState(nextState, config)
		if err != nil {
			return Result{}, err
		}
		if flow.Regime() == restrictionflow.RegimeChoked {
			choked = true
		}
		if mach := flow.ThroatMach().Value(); mach > peakMach {
			peakMach = mach
		}
		last, err := retainedSample(totals[0].value(), nextState, flow, componentOut)
		if err != nil {
			return Result{}, err
		}
		result.samples = append(result.samples, last)
		result.final, result.elapsed = nextState, totals[0].value()
		result.steps++
		x, z = realizedX, nextZ
		if hitMaxTime {
			result.stop = StopMaxTime
			break
		}
		if z == 0 {
			result.stop = StopEqualized
			break
		}
	}
	result.impulse, result.recoilImpulse = totals[1].value(), -totals[1].value()
	result.signature = buildSignature(config, initialFlow, totals[2].value(), result.elapsed, choked, peakMach)
	if result.impulse <= 0 || result.signature.strokeLength <= 0 {
		return Result{}, ErrAccuracyNotAchieved
	}
	if err := accurateLedgers(&result, x, componentOut); err != nil {
		return Result{}, err
	}
	quadrature.evidence.EstimatedTimeErrorSeconds = estimated[0].value()
	quadrature.evidence.EstimatedImpulseErrorNewtonSeconds = estimated[1].value()
	quadrature.evidence.EstimatedStrokeErrorMetres = estimated[2].value()
	return result, nil
}

// invertAccurateTime solves integral_{z*}^{upper} Jt(v) dv = remaining on
// (lower, upper) by safeguarded Newton-bisection. Accepted upper segments are
// accumulated once so quadrature work stays bounded and monotone.
func invertAccurateTime(
	path accuratePath,
	quadrature *accurateQuadrature,
	lower, upper, fullTime, remaining, targetTime float64,
) (float64, [3]float64, [3]float64, float64, error) {
	eps := math.Nextafter(1, 2) - 1
	timeTol := 0.25 * (quadrature.options.AbsoluteTimeToleranceSeconds + quadrature.options.RelativeTolerance*targetTime)
	minTol := 64 * eps * targetTime
	if timeTol < minTol {
		timeTol = minTol
	}
	lo, hi := lower, upper
	loTime := fullTime
	var accVal, accErr [3]accumulator
	for iter := 0; iter < 64; iter++ {
		if hi-lo <= 8*eps*math.Max(1, hi) {
			break
		}
		need := remaining - accVal[0].value()
		if need <= timeTol {
			break
		}
		if quadrature.evidence.Evaluations >= quadrature.options.MaxEvaluations {
			return 0, [3]float64{}, [3]float64{}, 0, ErrAccuracyBudgetExhausted
		}
		quadrature.evidence.Evaluations++
		deriv, err := path.integrand(hi)
		if err != nil {
			return 0, [3]float64{}, [3]float64{}, 0, err
		}
		margin := 0.05 * (hi - lo)
		zTry := lo + (hi-lo)/2
		if deriv[0] > 0 {
			newton := hi - need/deriv[0]
			if finite(newton) && newton >= lo+margin && newton <= hi-margin {
				zTry = newton
			}
		}
		seg, segErr, err := quadrature.integrate(zTry, hi)
		if err != nil {
			return 0, [3]float64{}, [3]float64{}, 0, err
		}
		candTime := accVal[0].value() + seg[0]
		if candTime <= remaining {
			for index := range seg {
				accVal[index].add(seg[index])
				accErr[index].add(segErr[index])
			}
			hi = zTry
			if remaining-accVal[0].value() <= timeTol {
				break
			}
		} else {
			if candTime-remaining <= timeTol {
				for index := range seg {
					accVal[index].add(seg[index])
					accErr[index].add(segErr[index])
				}
				hi = zTry
				break
			}
			lo = zTry
			loTime = candTime
		}
		if loTime-accVal[0].value() <= timeTol {
			break
		}
	}
	if hi >= upper || hi <= lower {
		return 0, [3]float64{}, [3]float64{}, 0, ErrAccuracyNotAchieved
	}
	val := [3]float64{accVal[0].value(), accVal[1].value(), accVal[2].value()}
	errEst := [3]float64{accErr[0].value(), accErr[1].value(), accErr[2].value()}
	residual := math.Abs(remaining - val[0])
	if !finite(residual) || val[0] <= 0 || val[1] <= 0 || val[2] <= 0 {
		return 0, [3]float64{}, [3]float64{}, 0, ErrAccuracyNotAchieved
	}
	return hi, val, errEst, residual, nil
}

// Transfers are cumulative differences along the initial constant-composition
// path. They are independent of the retained sample count and quadrature work.
func accurateLedgers(result *Result, massRatio float64, componentOut []accumulator) error {
	initial := result.config.reservoir
	components := initial.Components()
	result.componentMassOut = make([]float64, len(components))
	result.ledgers.componentMassResiduals = make([]float64, len(components))
	var mass, enthalpy, heat accumulator
	for index, component := range result.final.Components() {
		out := componentOut[index].value()
		result.componentMassOut[index] = out
		result.ledgers.componentMassResiduals[index] = signedSum(component.Mass().Kilograms(), out, -components[index].Mass().Kilograms())
		mass.add(out)
		if result.config.closure == idealmixturereservoir.RigidIsothermal {
			r := components[index].SpecificGasConstant().JoulesPerKilogramKelvin()
			cv := components[index].IsochoricHeatCapacity().JoulesPerKilogramKelvin()
			enthalpy.add(floatmath.Product(out, r+cv, initial.Temperature().Kelvin()))
			heat.add(floatmath.Product(out, r, initial.Temperature().Kelvin()))
		}
	}
	result.massOut, result.enthalpyOut, result.heatIn = mass.value(), enthalpy.value(), heat.value()
	if result.config.closure == idealmixturereservoir.RigidAdiabatic {
		result.enthalpyOut = floatmath.Product(initial.InternalEnergy().Joules(), -math.Expm1(initial.HeatCapacityRatio()*math.Log(massRatio)))
	}
	if result.enthalpyOut <= 0 || (result.config.closure == idealmixturereservoir.RigidIsothermal && result.heatIn <= 0) {
		return ErrAccuracyNotAchieved
	}
	result.ledgers.massResidual = signedSum(result.final.TotalMass().Kilograms(), result.massOut, -initial.TotalMass().Kilograms())
	result.ledgers.energyResidual = signedSum(result.final.InternalEnergy().Joules(), result.enthalpyOut, -result.heatIn, -initial.InternalEnergy().Joules())
	result.ledgers.impulseResidual = signedSum(result.impulse, result.recoilImpulse)
	values := []float64{result.massOut, result.enthalpyOut, result.heatIn, result.signature.equivalentDiameter,
		result.signature.formationNumber, result.ledgers.massResidual, result.ledgers.energyResidual, result.ledgers.impulseResidual}
	for _, value := range append(values, result.ledgers.componentMassResiduals...) {
		if !finite(value) {
			return ErrAccuracyNotAchieved
		}
	}
	return nil
}
