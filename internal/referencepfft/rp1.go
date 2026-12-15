// Package referencepfft defines the biology-neutral Reference Pfft calibration
// profile (ref:rp1:v1) pinned to the exact SI defining constants of BIPM SI
// Brochure 9th edition, version 4.01. It separates the deterministic RP-1
// definition event from one-time everyday realizations and preserves a
// multi-component comparison vector without inventing a single fart unit.
package referencepfft

import (
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"math"

	"github.com/blisspixel/fartapp/internal/coupledblowdown"
	"github.com/blisspixel/fartapp/internal/idealmixturereservoir"
	"github.com/blisspixel/fartapp/internal/restrictionflow"
)

const (
	ProfileID         = "ref:rp1:v1"
	ProfileSchema     = "fart.reference-pfft-profile/v1"
	RealizationSchema = "fart.reference-pfft-realization/v1"
	ComparisonSchema  = "fart.reference-pfft-comparison/v1"
	TraceSchema       = "fart.reference-pfft-trace/v1"
	SIBrochureVersion = "BIPM SI Brochure 9th edition, version 4.01"

	// Exact SI defining constants (BIPM SI Brochure 9th ed., v4.01).
	DeltaNuCsHz         = 9_192_631_770.0
	SpeedOfLightMPerS   = 299_792_458.0
	PlanckJouleS        = 6.626_070_15e-34
	BoltzmannJoulePerK  = 1.380_649e-23
	AvogadroPerMol      = 6.022_140_76e23
	StandardGravityMS2  = 9.806_65
	ReferencePressurePa = 101_325.0
	ReferenceTempK      = 293.15
	ReferenceRelHumPct  = 50.0
)

// SIConstants records the exact defining constants inherited from the SI.
type SIConstants struct {
	Source                string  `json:"source"`
	DeltaNuCsHz           float64 `json:"delta_nu_cs_hz"`
	SpeedOfLightMPerS     float64 `json:"speed_of_light_m_per_s"`
	PlanckJouleSeconds    float64 `json:"planck_j_s"`
	BoltzmannJoulePerK    float64 `json:"boltzmann_j_per_k"`
	AvogadroPerMol        float64 `json:"avogadro_per_mol"`
	NonNormativeStatement string  `json:"non_normative_statement"`
}

// DimensionlessSICoordinates expresses SI quantities in exact defining-constant
// coordinates as specified by docs/METROLOGY.md.
type DimensionlessSICoordinates struct {
	TimeCoordinate        float64 `json:"time_coordinate"`
	LengthCoordinate      float64 `json:"length_coordinate"`
	MassCoordinate        float64 `json:"mass_coordinate"`
	EnergyCoordinate      float64 `json:"energy_coordinate"`
	TemperatureCoordinate float64 `json:"temperature_coordinate"`
	PressureCoordinate    float64 `json:"pressure_coordinate"`
}

// ComputeSICoordinates maps practical SI values onto the exact SI defining
// constant coordinate chain.
func ComputeSICoordinates(timeS, lengthM, massKg, energyJ, tempK, pressurePa float64) DimensionlessSICoordinates {
	hNu := PlanckJouleS * DeltaNuCsHz
	return DimensionlessSICoordinates{
		TimeCoordinate:        timeS * DeltaNuCsHz,
		LengthCoordinate:      lengthM * DeltaNuCsHz / SpeedOfLightMPerS,
		MassCoordinate:        massKg * SpeedOfLightMPerS * SpeedOfLightMPerS / hNu,
		EnergyCoordinate:      energyJ / hNu,
		TemperatureCoordinate: BoltzmannJoulePerK * tempK / hNu,
		PressureCoordinate:    pressurePa * math.Pow(SpeedOfLightMPerS, 3) / (PlanckJouleS * math.Pow(DeltaNuCsHz, 4)),
	}
}

// ConventionalExterior fixes the abstract Earth-profile reference environment.
type ConventionalExterior struct {
	AmbientPressurePa      float64 `json:"ambient_pressure_pa"`
	AmbientTemperatureK    float64 `json:"ambient_temperature_k"`
	RelativeHumidityPct    float64 `json:"relative_humidity_pct"`
	StandardGravityMS2     float64 `json:"standard_gravity_m_per_s2"`
	SpatialModel           string  `json:"spatial_model"`
	ExteriorMedium         string  `json:"exterior_medium"`
	Enclosure              string  `json:"enclosure"`
	ObserverID             string  `json:"observer_id"`
	ObserverDistanceMetres float64 `json:"observer_distance_m"`
	ProvenanceClass        string  `json:"provenance_class"`
}

// ComponentSpec defines one explicit synthetic carrier species in RP-1.
type ComponentSpec struct {
	ID                         string  `json:"id"`
	MassKg                     float64 `json:"mass_kg"`
	SpecificGasConstantJPerKgK float64 `json:"specific_gas_constant_j_per_kg_k"`
	IsochoricHeatCapJPerKgK    float64 `json:"isochoric_heat_capacity_j_per_kg_k"`
	ProvenanceClass            string  `json:"provenance_class"`
}

// SourceConvention defines the biology-neutral synthetic calibration source.
type SourceConvention struct {
	VolumeM3             float64         `json:"volume_m3"`
	TemperatureK         float64         `json:"temperature_k"`
	Closure              string          `json:"closure"`
	PrescribedAreaM2     float64         `json:"prescribed_area_m2"`
	DischargeCoefficient float64         `json:"discharge_coefficient"`
	Components           []ComponentSpec `json:"components"`
	BiologyNeutral       bool            `json:"biology_neutral"`
	ProvenanceClass      string          `json:"provenance_class"`
	EmpiricalScopeCaveat string          `json:"empirical_scope_caveat"`
}

// UncertaintyBudget defines the declared relative/absolute spreads used to
// sample one-time RP-1 everyday realizations around the definition event.
type UncertaintyBudget struct {
	AmbientPressureRelSigma float64 `json:"ambient_pressure_rel_sigma"`
	AmbientTempSigmaK       float64 `json:"ambient_temperature_sigma_k"`
	SourceMassRelSigma      float64 `json:"source_mass_rel_sigma"`
	AreaRelSigma            float64 `json:"area_rel_sigma"`
	DischargeCoeffRelSigma  float64 `json:"discharge_coefficient_rel_sigma"`
	ClampSigmas             float64 `json:"clamp_sigmas"`
}

// VectorComponent represents one entry of the 10-component RP-1 comparison
// vector. Unsupported capabilities stay explicitly not-evaluated rather than
// receiving fabricated zeros.
type VectorComponent struct {
	Name       string   `json:"name"`
	Status     string   `json:"status"`
	Value      *float64 `json:"value,omitempty"`
	Unit       string   `json:"unit,omitempty"`
	ReasonCode string   `json:"reason_code,omitempty"`
}

// ComparisonVector is the 10-entry RP-1 measurand vector (docs/METROLOGY.md).
type ComparisonVector struct {
	NoSingleUnitStatement string             `json:"no_single_unit_statement"`
	Components            []VectorComponent  `json:"components"`
	SpeciesMassOutKg      map[string]float64 `json:"species_mass_out_kg"`
}

// RP1Profile is the frozen biology-neutral ref:rp1:v1 definition document.
type RP1Profile struct {
	Schema           string                     `json:"schema"`
	ProfileID        string                     `json:"profile_id"`
	ProfileHash      string                     `json:"profile_hash"`
	RecordKind       string                     `json:"record_kind"`
	NonNormative     bool                       `json:"non_normative"`
	SIConstants      SIConstants                `json:"si_constants"`
	Exterior         ConventionalExterior       `json:"conventional_exterior"`
	Source           SourceConvention           `json:"definition_source"`
	Uncertainty      UncertaintyBudget          `json:"uncertainty_budget"`
	DefinitionVector ComparisonVector           `json:"definition_comparison_vector"`
	SICoordinates    DimensionlessSICoordinates `json:"si_coordinates"`
	Nonclaims        []string                   `json:"nonclaims"`
}

// DefaultUncertainty returns the published spread model for everyday
// realizations around the RP-1 definition event.
func DefaultUncertainty() UncertaintyBudget {
	return UncertaintyBudget{
		AmbientPressureRelSigma: 0.005,
		AmbientTempSigmaK:       0.5,
		SourceMassRelSigma:      0.02,
		AreaRelSigma:            0.03,
		DischargeCoeffRelSigma:  0.01,
		ClampSigmas:             2.5,
	}
}

// DefaultSource returns the frozen biology-neutral synthetic dry-flow
// calibration fixture (100 mL rigid source with 78/21/1 mass-percent N2/O2/CO2
// giving R_mix = 287.9575 J/(kg*K) and P0 = 102,596.15 Pa, +1,271.15 Pa above
// 101,325 Pa; distinct from the 930 Pa single-species air bench surrogate).
func DefaultSource() SourceConvention {
	return SourceConvention{
		VolumeM3:             1e-4,
		TemperatureK:         ReferenceTempK,
		Closure:              "rigid-isothermal",
		PrescribedAreaM2:     1e-6,
		DischargeCoefficient: 0.8,
		Components: []ComponentSpec{
			{
				ID:                         "carrier.n2",
				MassKg:                     9.479978676885288e-5,
				SpecificGasConstantJPerKgK: 296.80,
				IsochoricHeatCapJPerKgK:    743.0,
				ProvenanceClass:            "synthetic-calibration",
			},
			{
				ID:                         "carrier.o2",
				MassKg:                     2.552301951469116e-5,
				SpecificGasConstantJPerKgK: 259.83,
				IsochoricHeatCapJPerKgK:    658.0,
				ProvenanceClass:            "synthetic-calibration",
			},
			{
				ID:                         "carrier.co2",
				MassKg:                     1.215381881651960e-6,
				SpecificGasConstantJPerKgK: 188.92,
				IsochoricHeatCapJPerKgK:    655.0,
				ProvenanceClass:            "synthetic-calibration",
			},
		},
		BiologyNeutral:       true,
		ProvenanceClass:      "synthetic-calibration",
		EmpiricalScopeCaveat: "Low-energy synthetic dry-flow calibration fixture; not a biological default, clinical norm, or empirical population measurement.",
	}
}

// DefaultExterior returns the abstract Earth-profile conventional exterior.
func DefaultExterior() ConventionalExterior {
	return ConventionalExterior{
		AmbientPressurePa:      ReferencePressurePa,
		AmbientTemperatureK:    ReferenceTempK,
		RelativeHumidityPct:    ReferenceRelHumPct,
		StandardGravityMS2:     StandardGravityMS2,
		SpatialModel:           "3d-euclidean-earth-continuum",
		ExteriorMedium:         "humid-air-reference-mixture@v1",
		Enclosure:              "reference-enclosure-neutral-boundary@v1",
		ObserverID:             "observer.rp1-nominal-1m",
		ObserverDistanceMetres: 1.0,
		ProvenanceClass:        "project-convention",
	}
}

// Inspect returns the complete frozen ref:rp1:v1 profile, including the
// deterministic RP-1 definition event evaluated with controlled adaptive
// quadrature.
func Inspect() (RP1Profile, error) {
	exterior := DefaultExterior()
	source := DefaultSource()
	uncertainty := DefaultUncertainty()
	result, err := evaluateSource(source, exterior.AmbientPressurePa)
	if err != nil {
		return RP1Profile{}, err
	}
	vec := buildComparisonVector(source, result)
	sig := result.Signature()
	coords := ComputeSICoordinates(
		result.ElapsedSeconds(),
		sig.EquivalentDiameterMetres(),
		result.MassOutKilograms(),
		result.EnthalpyOutJoules(),
		exterior.AmbientTemperatureK,
		exterior.AmbientPressurePa,
	)
	profile := RP1Profile{
		Schema:       ProfileSchema,
		ProfileID:    ProfileID,
		RecordKind:   "definition-event",
		NonNormative: true,
		SIConstants: SIConstants{
			Source:                SIBrochureVersion,
			DeltaNuCsHz:           DeltaNuCsHz,
			SpeedOfLightMPerS:     SpeedOfLightMPerS,
			PlanckJouleSeconds:    PlanckJouleS,
			BoltzmannJoulePerK:    BoltzmannJoulePerK,
			AvogadroPerMol:        AvogadroPerMol,
			NonNormativeStatement: "Inherits SI defining constants for coordinate traceability; ref:rp1:v1 is a project convention, not an SI unit or BIPM/NIST standard.",
		},
		Exterior:         exterior,
		Source:           source,
		Uncertainty:      uncertainty,
		DefinitionVector: vec,
		SICoordinates:    coords,
		Nonclaims: []string{
			"not-an-si-unit",
			"not-a-biological-default",
			"not-empirical-validation",
			"no-resolved-exterior-plume",
			"no-physical-acoustics",
			"no-multiphase-deposition",
		},
	}
	hash, err := profileHash(profile)
	if err != nil {
		return RP1Profile{}, err
	}
	profile.ProfileHash = hash
	return profile, nil
}

func evaluateSource(source SourceConvention, backPressurePa float64) (coupledblowdown.Result, error) {
	components := make([]idealmixturereservoir.Component, len(source.Components))
	for i, spec := range source.Components {
		m, err := idealmixturereservoir.NewMass(spec.MassKg)
		if err != nil {
			return coupledblowdown.Result{}, err
		}
		r, err := idealmixturereservoir.NewSpecificGasConstant(spec.SpecificGasConstantJPerKgK)
		if err != nil {
			return coupledblowdown.Result{}, err
		}
		cv, err := idealmixturereservoir.NewIsochoricHeatCapacity(spec.IsochoricHeatCapJPerKgK)
		if err != nil {
			return coupledblowdown.Result{}, err
		}
		comp, err := idealmixturereservoir.NewComponent(m, r, cv)
		if err != nil {
			return coupledblowdown.Result{}, err
		}
		components[i] = comp
	}
	vol, err := idealmixturereservoir.NewVolume(source.VolumeM3)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	temp, err := idealmixturereservoir.NewTemperature(source.TemperatureK)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	state, err := idealmixturereservoir.NewState(components, vol, temp)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	back, err := restrictionflow.NewPressure(backPressurePa)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	areaVal, err := restrictionflow.NewArea(source.PrescribedAreaM2)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	areaLaw, err := restrictionflow.NewPrescribedArea(areaVal)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	cd, err := restrictionflow.NewDischargeCoefficient(source.DischargeCoefficient)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	closure := idealmixturereservoir.RigidIsothermal
	if source.Closure == "rigid-adiabatic" {
		closure = idealmixturereservoir.RigidAdiabatic
	}
	cfg, err := coupledblowdown.NewConfig(state, closure, back, areaLaw, cd, 0.005, coupledblowdown.MaxSteps, 0)
	if err != nil {
		return coupledblowdown.Result{}, err
	}
	opts := coupledblowdown.AccuracyOptions{
		RelativeTolerance: 1e-10,
		MaxEvaluations:    100000,
	}
	res, _, err := coupledblowdown.SimulateAccurate(cfg, opts)
	return res, err
}

func buildComparisonVector(source SourceConvention, res coupledblowdown.Result) ComparisonVector {
	massOut := res.MassOutKilograms()
	impulse := res.ImpulseNewtonSeconds()
	duration := res.ElapsedSeconds()
	enthalpy := res.EnthalpyOutJoules()
	sig := res.Signature()
	ld, _ := sig.FormationNumber()
	ledgers := res.Ledgers()
	maxResidual := math.Max(math.Abs(ledgers.MassResidualKilograms()), math.Abs(ledgers.EnergyResidualJoules()))
	samples := res.Samples()
	peakVolFlow := 0.0
	if len(samples) > 0 && samples[0].Pressure() > 0 {
		// Peak volume flow at restriction exit conditions: Q_v = A_eff * u_exit.
		for _, s := range samples {
			qv := s.EffectiveArea() * s.ExitSpeed()
			if qv > peakVolFlow {
				peakVolFlow = qv
			}
		}
	}
	speciesOut := make(map[string]float64, len(source.Components))
	compOut := res.ComponentMassOutKilograms()
	for i, spec := range source.Components {
		if i < len(compOut) {
			speciesOut[spec.ID] = compOut[i]
		}
	}
	valPtr := func(v float64) *float64 { return &v }
	return ComparisonVector{
		NoSingleUnitStatement: "RP-1 uses an inspectable 10-component measurand vector; 'pffts' is never a physical unit.",
		SpeciesMassOutKg:      speciesOut,
		Components: []VectorComponent{
			{Name: "emitted_mass_total", Status: "evaluated", Value: valPtr(massOut), Unit: "kg"},
			{Name: "total_impulse", Status: "evaluated", Value: valPtr(impulse), Unit: "N s"},
			{Name: "duration", Status: "evaluated", Value: valPtr(duration), Unit: "s"},
			{Name: "peak_volume_flow", Status: "evaluated", Value: valPtr(peakVolFlow), Unit: "m^3/s"},
			{Name: "reservoir_enthalpy_out", Status: "evaluated", Value: valPtr(enthalpy), Unit: "J"},
			{Name: "observer_acoustic_exposure", Status: "not-evaluated", ReasonCode: "physical_acoustics_not_implemented"},
			{Name: "directional_plume_extent", Status: "not-evaluated", ReasonCode: "exterior_plume_not_implemented"},
			{Name: "droplet_particle_deposition", Status: "not-evaluated", ReasonCode: "multiphase_not_implemented"},
			{Name: "active_formation_number", Status: "evaluated", Value: valPtr(ld), Unit: "1"},
			{Name: "max_conservation_residual", Status: "evaluated", Value: valPtr(maxResidual), Unit: "si-mixed"},
		},
	}
}

func profileHash(profile RP1Profile) (string, error) {
	clone := profile
	clone.ProfileHash = ""
	raw, err := json.Marshal(clone)
	if err != nil {
		return "", fmt.Errorf("marshal RP-1 profile: %w", err)
	}
	sum := sha256.Sum256(raw)
	return hex.EncodeToString(sum[:]), nil
}
