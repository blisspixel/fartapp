package catalogclosure

import (
	"errors"
	"testing"

	"github.com/blisspixel/fartapp/internal/authoritymatching"
	"github.com/blisspixel/fartapp/internal/catalogregistration"
)

func TestCatalogClosureOutcomesStayStrictlySeparated(t *testing.T) {
	scope, err := catalogregistration.NewCatalogScopeRef("lab.catalog", "v1")
	if err != nil {
		t.Fatal(err)
	}
	otherScope, err := catalogregistration.NewCatalogScopeRef("lab.other", "v1")
	if err != nil {
		t.Fatal(err)
	}
	authA, err := catalogregistration.NewDeclarationAuthorityRef("auth.a", "v1")
	if err != nil {
		t.Fatal(err)
	}
	authB, err := catalogregistration.NewDeclarationAuthorityRef("auth.b", "v1")
	if err != nil {
		t.Fatal(err)
	}
	subject, err := catalogregistration.NewSubjectRef("conformance.opaque.minimal", "v0alpha1")
	if err != nil {
		t.Fatal(err)
	}
	capPresent, err := catalogregistration.NewCapabilityID("catalog.inspect")
	if err != nil {
		t.Fatal(err)
	}
	capAbsent, err := catalogregistration.NewCapabilityID("flow.subsonic")
	if err != nil {
		t.Fatal(err)
	}

	bindingPresent, err := catalogregistration.Bind(scope, authA, subject, capPresent)
	if err != nil {
		t.Fatal(err)
	}
	bindingAbsent, err := catalogregistration.Bind(scope, authA, subject, capAbsent)
	if err != nil {
		t.Fatal(err)
	}
	bindingOtherAuth, err := catalogregistration.Bind(scope, authB, subject, capPresent)
	if err != nil {
		t.Fatal(err)
	}
	bindingOtherScope, err := catalogregistration.Bind(otherScope, authA, subject, capPresent)
	if err != nil {
		t.Fatal(err)
	}
	regRes, err := catalogregistration.EvaluatedRegistered(bindingPresent)
	if err != nil {
		t.Fatal(err)
	}
	regPresent, ok := regRes.Registration()
	if !ok {
		t.Fatal("missing positive registration")
	}
	entries := []catalogregistration.Registration{regPresent}

	matchBindA, err := authoritymatching.NewAuthorityMatchBinding(scope, authA)
	if err != nil {
		t.Fatal(err)
	}
	recA, err := authoritymatching.NewDeclarationAuthorityRecord(matchBindA)
	if err != nil {
		t.Fatal(err)
	}

	// 1. Registered (unique authority + matching attribution + present in snapshot)
	got, err := Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, entries, bindingPresent, nil)
	if err != nil || got.Status != StatusRegistered {
		t.Fatalf("registered = %+v, %v", got, err)
	}

	// 2. Unresolved authority (0 matches)
	got, err = Evaluate(scope, nil, authA, entries, bindingPresent, nil)
	if err != nil || got.Status != StatusUnresolvedAuthority {
		t.Fatalf("unresolved = %+v, %v", got, err)
	}

	// 3. Ambiguous authority (multiple matches)
	got, err = Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA, recA}, authA, entries, bindingPresent, nil)
	if err != nil || got.Status != StatusAmbiguousAuthority {
		t.Fatalf("ambiguous = %+v, %v", got, err)
	}

	// 4. Attribution scope mismatch (resolved authA vs query attributed to authB)
	got, err = Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, entries, bindingOtherAuth, nil)
	if err != nil || got.Status != StatusAttributionMismatch {
		t.Fatalf("mismatch = %+v, %v", got, err)
	}

	// 5. Absent without closed witness -> open_catalog_incomplete (never product not_registered)
	got, err = Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, entries, bindingAbsent, nil)
	if err != nil || got.Status != StatusOpenCatalog || got.ReasonCode != "missing_closed_lookup_witness" {
		t.Fatalf("open catalog = %+v, %v", got, err)
	}

	// 6. Absent with tampered witness -> open_catalog_incomplete
	sealed, err := SealSnapshot(scope, entries)
	if err != nil {
		t.Fatal(err)
	}
	tampered := sealed
	tampered.SnapshotDigest = "0000"
	got, err = Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, entries, bindingAbsent, &tampered)
	if err != nil || got.Status != StatusOpenCatalog || got.ReasonCode != "closed_lookup_witness_mismatch" {
		t.Fatalf("tampered witness = %+v, %v", got, err)
	}

	// 7. Absent with valid sealed witness -> product not_registered
	got, err = Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, entries, bindingAbsent, &sealed)
	if err != nil || got.Status != StatusNotRegisteredClosed || got.ClosedWitness == nil || got.ClosedWitness.SnapshotDigest != sealed.SnapshotDigest {
		t.Fatalf("closed not_registered = %+v, %v", got, err)
	}

	// 8. Scope mismatch or invalid inputs refuse with error
	if _, err := Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, entries, bindingOtherScope, &sealed); !errors.Is(err, ErrInvalidClosureInput) {
		t.Fatalf("scope mismatch err = %v", err)
	}
	if _, err := Evaluate(catalogregistration.CatalogScopeRef{}, nil, authA, entries, bindingPresent, nil); !errors.Is(err, ErrInvalidClosureInput) {
		t.Fatalf("empty scope err = %v", err)
	}
	if _, err := SealSnapshot(catalogregistration.CatalogScopeRef{}, entries); err == nil {
		t.Fatal("SealSnapshot accepted empty scope")
	}
	if _, err := Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{{}}, authA, entries, bindingPresent, nil); err == nil {
		t.Fatal("Evaluate accepted invalid authority record")
	}
	if _, err := Evaluate(scope, []authoritymatching.DeclarationAuthorityRecord{recA}, authA, []catalogregistration.Registration{{}}, bindingPresent, nil); err == nil {
		t.Fatal("Evaluate accepted invalid registration entry")
	}
}
