package referencepfft

import (
	"crypto/sha256"
	"encoding/binary"
	"errors"
	"fmt"
	"math"
)

var (
	ErrInvalidNonce    = errors.New("record_nonce must be a 64-character lowercase hexadecimal 256-bit value")
	ErrUnknownQuantity = errors.New("unknown RP-1 traceable quantity")
)

// Realization is one distinct RP-1 everyday realization sampled from the
// declared low-energy uncertainty budget under an explicit 256-bit record nonce.
type Realization struct {
	Schema                 string                     `json:"schema"`
	ProfileID              string                     `json:"profile_id"`
	ProfileHash            string                     `json:"profile_hash"`
	RecordKind             string                     `json:"record_kind"`
	RecordNonce            string                     `json:"record_nonce"`
	SameRecordAsDefinition bool                       `json:"same_record_as_definition"`
	RealizedAmbientPa      float64                    `json:"realized_ambient_pressure_pa"`
	RealizedSource         SourceConvention           `json:"realized_source"`
	ComparisonVector       ComparisonVector           `json:"comparison_vector"`
	SICoordinates          DimensionlessSICoordinates `json:"si_coordinates"`
	Nonclaims              []string                   `json:"nonclaims"`
}

// ComponentDelta compares one measurand between a realization and RP-1.
type ComponentDelta struct {
	Name            string   `json:"name"`
	Status          string   `json:"status"`
	DefinitionValue *float64 `json:"definition_value,omitempty"`
	RealizedValue   *float64 `json:"realized_value,omitempty"`
	AbsoluteDelta   *float64 `json:"absolute_delta,omitempty"`
	RelativeDelta   *float64 `json:"relative_delta,omitempty"`
	Unit            string   `json:"unit,omitempty"`
	ReasonCode      string   `json:"reason_code,omitempty"`
}

// ComparisonReport compares an everyday realization against the RP-1 definition.
type ComparisonReport struct {
	Schema             string           `json:"schema"`
	ProfileID          string           `json:"profile_id"`
	ProfileHash        string           `json:"profile_hash"`
	RecordNonce        string           `json:"record_nonce"`
	SameRecord         bool             `json:"same_record"`
	ComponentDeltas    []ComponentDelta `json:"component_deltas"`
	NoSingleUnitNotice string           `json:"no_single_unit_notice"`
}

// TraceLink is one step in the metrological traceability chain.
type TraceLink struct {
	Stage       string `json:"stage"`
	Source      string `json:"source"`
	Provenance  string `json:"provenance"`
	Uncertainty string `json:"uncertainty"`
}

// TraceReport documents the unbroken SI-to-measurand chain for one quantity.
type TraceReport struct {
	Schema          string      `json:"schema"`
	ProfileID       string      `json:"profile_id"`
	ProfileHash     string      `json:"profile_hash"`
	Quantity        string      `json:"quantity"`
	EvaluatedStatus string      `json:"evaluated_status"`
	Value           *float64    `json:"value,omitempty"`
	Unit            string      `json:"unit,omitempty"`
	Chain           []TraceLink `json:"chain"`
}

// ValidateRecordNonce enforces a 64-character lowercase hex 256-bit nonce.
func ValidateRecordNonce(nonceHex string) error {
	if len(nonceHex) != 64 {
		return ErrInvalidNonce
	}
	for _, r := range nonceHex {
		if !((r >= '0' && r <= '9') || (r >= 'a' && r <= 'f')) {
			return ErrInvalidNonce
		}
	}
	return nil
}

// Realize evaluates one deterministic everyday realization for an explicit
// 256-bit record nonce using SHA-256 counter-derived bounded perturbations.
func Realize(nonceHex string) (Realization, error) {
	if err := ValidateRecordNonce(nonceHex); err != nil {
		return Realization{}, err
	}
	profile, err := Inspect()
	if err != nil {
		return Realization{}, err
	}
	budget := profile.Uncertainty
	pPerturb := 1 + budget.AmbientPressureRelSigma*boundedNormal(nonceHex, "ambient_pressure", budget.ClampSigmas)
	tPerturb := budget.AmbientTempSigmaK * boundedNormal(nonceHex, "ambient_temperature", budget.ClampSigmas)
	mPerturb := 1 + budget.SourceMassRelSigma*boundedNormal(nonceHex, "source_mass", budget.ClampSigmas)
	aPerturb := 1 + budget.AreaRelSigma*boundedNormal(nonceHex, "prescribed_area", budget.ClampSigmas)
	cdPerturb := 1 + budget.DischargeCoeffRelSigma*boundedNormal(nonceHex, "discharge_coefficient", budget.ClampSigmas)

	realizedAmbientPa := profile.Exterior.AmbientPressurePa * pPerturb
	realizedSource := profile.Source
	realizedSource.TemperatureK = profile.Source.TemperatureK + tPerturb
	realizedSource.PrescribedAreaM2 = profile.Source.PrescribedAreaM2 * aPerturb
	realizedSource.DischargeCoefficient = math.Min(1.0, math.Max(0.1, profile.Source.DischargeCoefficient*cdPerturb))
	realizedSource.ProvenanceClass = "sampled-everyday-realization"
	realizedSource.Components = make([]ComponentSpec, len(profile.Source.Components))
	for i, c := range profile.Source.Components {
		c.MassKg = c.MassKg * mPerturb
		c.ProvenanceClass = "sampled-everyday-realization"
		realizedSource.Components[i] = c
	}
	// Ensure realization stays strictly in the positive-overpressure low-energy regime
	// (cannot silently enter a laboratory high-pressure or adverse-pressure regime).
	defPressure := 0.0
	for _, c := range profile.Source.Components {
		defPressure += c.MassKg * c.SpecificGasConstantJPerKgK * profile.Source.TemperatureK / profile.Source.VolumeM3
	}
	tempRatio := realizedSource.TemperatureK / profile.Source.TemperatureK
	minMassScale := (realizedAmbientPa * 1.002) / (defPressure * tempRatio)
	if mPerturb < minMassScale {
		for i := range realizedSource.Components {
			realizedSource.Components[i].MassKg = profile.Source.Components[i].MassKg * minMassScale
		}
	}

	res, err := evaluateSource(realizedSource, realizedAmbientPa)
	if err != nil {
		return Realization{}, err
	}
	vec := buildComparisonVector(realizedSource, res)
	sig := res.Signature()
	coords := ComputeSICoordinates(
		res.ElapsedSeconds(),
		sig.EquivalentDiameterMetres(),
		res.MassOutKilograms(),
		res.EnthalpyOutJoules(),
		realizedSource.TemperatureK,
		realizedAmbientPa,
	)
	return Realization{
		Schema:                 RealizationSchema,
		ProfileID:              ProfileID,
		ProfileHash:            profile.ProfileHash,
		RecordKind:             "everyday-realization",
		RecordNonce:            nonceHex,
		SameRecordAsDefinition: false,
		RealizedAmbientPa:      realizedAmbientPa,
		RealizedSource:         realizedSource,
		ComparisonVector:       vec,
		SICoordinates:          coords,
		Nonclaims: []string{
			"one-time-realization-not-definition-event",
			"not-empirical-measurement",
			"no-resolved-exterior-plume",
			"no-physical-acoustics",
		},
	}, nil
}

// Compare compares a realization against the frozen RP-1 definition vector.
func Compare(realization Realization) (ComparisonReport, error) {
	profile, err := Inspect()
	if err != nil {
		return ComparisonReport{}, err
	}
	if realization.ProfileHash != profile.ProfileHash {
		return ComparisonReport{}, fmt.Errorf("realization profile hash %q does not match %s (%q)",
			realization.ProfileHash, ProfileID, profile.ProfileHash)
	}
	deltas := make([]ComponentDelta, 0, len(profile.DefinitionVector.Components))
	for i, defComp := range profile.DefinitionVector.Components {
		if i >= len(realization.ComparisonVector.Components) || realization.ComparisonVector.Components[i].Name != defComp.Name {
			return ComparisonReport{}, fmt.Errorf("comparison vector mismatch at index %d", i)
		}
		realComp := realization.ComparisonVector.Components[i]
		if defComp.Status != "evaluated" || realComp.Status != "evaluated" || defComp.Value == nil || realComp.Value == nil {
			deltas = append(deltas, ComponentDelta{
				Name:       defComp.Name,
				Status:     "not-comparable",
				ReasonCode: defComp.ReasonCode,
			})
			continue
		}
		absDelta := *realComp.Value - *defComp.Value
		var relPtr *float64
		if *defComp.Value != 0 {
			r := absDelta / *defComp.Value
			relPtr = &r
		}
		deltas = append(deltas, ComponentDelta{
			Name:            defComp.Name,
			Status:          "compared",
			DefinitionValue: defComp.Value,
			RealizedValue:   realComp.Value,
			AbsoluteDelta:   &absDelta,
			RelativeDelta:   relPtr,
			Unit:            defComp.Unit,
		})
	}
	return ComparisonReport{
		Schema:             ComparisonSchema,
		ProfileID:          ProfileID,
		ProfileHash:        profile.ProfileHash,
		RecordNonce:        realization.RecordNonce,
		SameRecord:         false,
		ComponentDeltas:    deltas,
		NoSingleUnitNotice: profile.DefinitionVector.NoSingleUnitStatement,
	}, nil
}

// Trace returns the unbroken SI-to-measurand traceability chain for a named
// quantity in the RP-1 comparison vector.
func Trace(quantity string) (TraceReport, error) {
	profile, err := Inspect()
	if err != nil {
		return TraceReport{}, err
	}
	var matched *VectorComponent
	for i := range profile.DefinitionVector.Components {
		if profile.DefinitionVector.Components[i].Name == quantity {
			matched = &profile.DefinitionVector.Components[i]
			break
		}
	}
	if matched == nil {
		return TraceReport{}, fmt.Errorf("%w: %+q", ErrUnknownQuantity, quantity)
	}
	chain := []TraceLink{
		{
			Stage:       "si-defining-constants",
			Source:      SIBrochureVersion,
			Provenance:  "exact-si-constant",
			Uncertainty: "zero (exact definitions)",
		},
		{
			Stage:       "conventional-exterior",
			Source:      "ref:rp1:v1 ambient 101325 Pa, 293.15 K, 50% RH, g=9.80665 m/s^2",
			Provenance:  "project-convention",
			Uncertainty: fmt.Sprintf("ambient pressure rel_sigma=%.4g, temp sigma=%.2g K in realizations", profile.Uncertainty.AmbientPressureRelSigma, profile.Uncertainty.AmbientTempSigmaK),
		},
		{
			Stage:       "synthetic-source-model",
			Source:      "rigid calorically perfect ideal N2/O2/CO2 mixture + quasi-steady converging restriction",
			Provenance:  "synthetic-calibration",
			Uncertainty: fmt.Sprintf("mass rel_sigma=%.4g, area rel_sigma=%.4g, Cd rel_sigma=%.4g in realizations", profile.Uncertainty.SourceMassRelSigma, profile.Uncertainty.AreaRelSigma, profile.Uncertainty.DischargeCoeffRelSigma),
		},
		{
			Stage:       "numerical-solver",
			Source:      "coupledblowdown.SimulateAccurate (regularized 7/15 Gauss-Kronrod, relTol=1e-10)",
			Provenance:  "code-verified-analytical-oracle",
			Uncertainty: "a posteriori quadrature estimate <= 1e-10 relative (not empirical validation)",
		},
		{
			Stage:       "derived-measurand",
			Source:      matched.Name,
			Provenance:  matched.Status,
			Uncertainty: matched.ReasonCode,
		},
	}
	if chain[len(chain)-1].Uncertainty == "" {
		chain[len(chain)-1].Uncertainty = "inherited from upstream chain"
	}
	return TraceReport{
		Schema:          TraceSchema,
		ProfileID:       ProfileID,
		ProfileHash:     profile.ProfileHash,
		Quantity:        matched.Name,
		EvaluatedStatus: matched.Status,
		Value:           matched.Value,
		Unit:            matched.Unit,
		Chain:           chain,
	}, nil
}

// boundedNormal produces a deterministic clamped standard-normal-like variate
// via Box-Muller over SHA-256 substreams keyed by (nonceHex, label).
func boundedNormal(nonceHex, label string, clamp float64) float64 {
	h := sha256.Sum256([]byte(ProfileID + ":" + nonceHex + ":" + label))
	u1 := (float64(binary.BigEndian.Uint64(h[0:8])>>11) + 0.5) / (1 << 53)
	u2 := (float64(binary.BigEndian.Uint64(h[8:16])>>11) + 0.5) / (1 << 53)
	z := math.Sqrt(-2*math.Log(u1)) * math.Cos(2*math.Pi*u2)
	if z > clamp {
		return clamp
	}
	if z < -clamp {
		return -clamp
	}
	return z
}
