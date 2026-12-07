package referencepfft

import (
	"errors"
	"math"
	"strings"
	"testing"
)

func TestInspectFreezesBiologyNeutralRP1AndSICoordinates(t *testing.T) {
	first, err := Inspect()
	if err != nil {
		t.Fatal(err)
	}
	second, err := Inspect()
	if err != nil {
		t.Fatal(err)
	}
	if first.ProfileID != ProfileID || first.ProfileHash == "" || first.ProfileHash != second.ProfileHash {
		t.Fatalf("unstable RP-1 profile hash: %q vs %q", first.ProfileHash, second.ProfileHash)
	}
	if !first.NonNormative || !first.Source.BiologyNeutral || first.RecordKind != "definition-event" {
		t.Fatalf("RP-1 metadata violated biology-neutral/non-normative boundary: %+v", first)
	}
	if first.Exterior.AmbientPressurePa != 101_325 || first.Exterior.AmbientTemperatureK != 293.15 ||
		first.Exterior.RelativeHumidityPct != 50 || first.Exterior.StandardGravityMS2 != 9.80665 {
		t.Fatalf("unexpected conventional exterior: %+v", first.Exterior)
	}
	if len(first.DefinitionVector.Components) != 10 {
		t.Fatalf("expected 10 comparison vector entries, got %d", len(first.DefinitionVector.Components))
	}
	notEvalCount := 0
	for _, c := range first.DefinitionVector.Components {
		if c.Status == "not-evaluated" {
			notEvalCount++
			if c.Value != nil || c.ReasonCode == "" {
				t.Fatalf("unevaluated component %s fabricated a value or omitted reason: %+v", c.Name, c)
			}
		} else if c.Status == "evaluated" {
			if c.Value == nil || math.IsNaN(*c.Value) || math.IsInf(*c.Value, 0) {
				t.Fatalf("evaluated component %s missing finite value: %+v", c.Name, c)
			}
		}
	}
	if notEvalCount != 3 {
		t.Fatalf("expected 3 explicitly unevaluated capabilities (acoustics/plume/multiphase), got %d", notEvalCount)
	}
	// Exact SI coordinate sanity check: 1 second = DeltaNuCsHz cycles.
	unit := ComputeSICoordinates(1, 1, 1, 1, 1, 1)
	if unit.TimeCoordinate != DeltaNuCsHz {
		t.Fatalf("time coordinate = %g, want %g", unit.TimeCoordinate, DeltaNuCsHz)
	}
	if math.Abs(unit.LengthCoordinate-DeltaNuCsHz/SpeedOfLightMPerS) > 1e-12 {
		t.Fatalf("length coordinate mismatch: %g", unit.LengthCoordinate)
	}
}

func TestRealizeCompareAndTraceMaintainDistinctIdentity(t *testing.T) {
	nonceA := strings.Repeat("a", 64)
	nonceB := strings.Repeat("b", 64)
	if _, err := Realize("not-a-nonce"); !errors.Is(err, ErrInvalidNonce) {
		t.Fatalf("invalid nonce error = %v", err)
	}
	if _, err := Realize(strings.Repeat("A", 64)); !errors.Is(err, ErrInvalidNonce) {
		t.Fatalf("uppercase nonce should be rejected, got %v", err)
	}
	realA1, err := Realize(nonceA)
	if err != nil {
		t.Fatal(err)
	}
	realA2, err := Realize(nonceA)
	if err != nil {
		t.Fatal(err)
	}
	realB, err := Realize(nonceB)
	if err != nil {
		t.Fatal(err)
	}
	if realA1.SameRecordAsDefinition || realA1.RecordKind != "everyday-realization" {
		t.Fatal("realization claimed identity with definition event")
	}
	if realA1.RealizedAmbientPa != realA2.RealizedAmbientPa {
		t.Fatal("same nonce produced non-deterministic realization")
	}
	if realA1.RealizedAmbientPa == realB.RealizedAmbientPa {
		t.Fatal("distinct nonces collapsed to identical realization")
	}
	cmp, err := Compare(realA1)
	if err != nil {
		t.Fatal(err)
	}
	if cmp.SameRecord || len(cmp.ComponentDeltas) != 10 {
		t.Fatalf("unexpected comparison report: %+v", cmp)
	}
	badReal := realA1
	badReal.ProfileHash = "0000"
	if _, err := Compare(badReal); err == nil {
		t.Fatal("compare accepted mismatched profile hash")
	}
	traceMass, err := Trace("emitted_mass_total")
	if err != nil || traceMass.EvaluatedStatus != "evaluated" || traceMass.Value == nil || len(traceMass.Chain) != 5 {
		t.Fatalf("trace emitted_mass_total = %+v, %v", traceMass, err)
	}
	traceAcoustic, err := Trace("observer_acoustic_exposure")
	if err != nil || traceAcoustic.EvaluatedStatus != "not-evaluated" || traceAcoustic.Value != nil {
		t.Fatalf("trace acoustic = %+v, %v", traceAcoustic, err)
	}
	if _, err := Trace("nonexistent_measurand"); !errors.Is(err, ErrUnknownQuantity) {
		t.Fatalf("unknown quantity error = %v", err)
	}
}
