// Package catalogclosure composes Declaration Authority Resolution,
// Declaration Attribution Scope, and query-bound Catalog Lookup Closure into a
// presentation-free product registration decision. Product not_registered
// requires an explicit, matching ClosedLookupWitness; absence from an unsealed
// snapshot remains open_catalog_incomplete.
package catalogclosure

import (
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"slices"

	"github.com/blisspixel/fartapp/internal/authoritymatching"
	"github.com/blisspixel/fartapp/internal/authorityresolution"
	"github.com/blisspixel/fartapp/internal/cataloglookup"
	"github.com/blisspixel/fartapp/internal/catalogregistration"
	"github.com/blisspixel/fartapp/internal/registrationauthoritybinding"
	"github.com/blisspixel/fartapp/internal/snapshotregistrationbinding"
)

const ClosureSchema = "fart.catalog-lookup-closure/v1"

var ErrInvalidClosureInput = errors.New("catalog closure input is invalid")

// ProductStatus separates structural registration outcomes from unresolved,
// ambiguous, attribution-mismatched, or open-catalog states.
type ProductStatus string

const (
	StatusRegistered          ProductStatus = "registered"
	StatusNotRegisteredClosed ProductStatus = "not_registered"
	StatusUnresolvedAuthority ProductStatus = "unresolved_authority"
	StatusAmbiguousAuthority  ProductStatus = "ambiguous_authority"
	StatusAttributionMismatch ProductStatus = "attribution_scope_mismatch"
	StatusOpenCatalog         ProductStatus = "open_catalog_incomplete"
)

// ClosedLookupWitness attests that one exact finite snapshot is closed for its
// catalog scope, permitting a product not_registered outcome.
type ClosedLookupWitness struct {
	Schema         string `json:"schema"`
	ScopeID        string `json:"scope_id"`
	ScopeRevision  string `json:"scope_revision"`
	SnapshotDigest string `json:"snapshot_digest"`
	EntryCount     int    `json:"entry_count"`
}

// EvaluationResult is the presentation-free composed product registration result.
type EvaluationResult struct {
	Schema        string               `json:"schema"`
	ScopeID       string               `json:"scope_id"`
	ScopeRevision string               `json:"scope_revision"`
	Status        ProductStatus        `json:"status"`
	ClosedWitness *ClosedLookupWitness `json:"closed_lookup_witness,omitempty"`
	ReasonCode    string               `json:"reason_code"`
}

// SealSnapshot creates a deterministic ClosedLookupWitness over one valid
// finite registration set for a single catalog scope.
func SealSnapshot(
	scope catalogregistration.CatalogScopeRef,
	entries []catalogregistration.Registration,
) (ClosedLookupWitness, error) {
	snapshot, err := cataloglookup.NewFiniteSnapshot(scope, entries)
	if err != nil {
		return ClosedLookupWitness{}, err
	}
	canonical := make([]string, 0, len(entries))
	for _, entry := range entries {
		b := entry.Binding()
		canonical = append(canonical, fmt.Sprintf("%s@%s|%s@%s|%s@%s|%s",
			b.CatalogScope().ID(), b.CatalogScope().Revision(),
			b.DeclarationAuthority().ID(), b.DeclarationAuthority().Revision(),
			b.Subject().ID(), b.Subject().Revision(),
			b.Capability().Value()))
	}
	slices.Sort(canonical)
	h := sha256.New()
	fmt.Fprintf(h, "%s@%s\n", snapshot.Scope().ID(), snapshot.Scope().Revision())
	for _, line := range canonical {
		fmt.Fprintf(h, "%s\n", line)
	}
	return ClosedLookupWitness{
		Schema:         ClosureSchema,
		ScopeID:        scope.ID(),
		ScopeRevision:  scope.Revision(),
		SnapshotDigest: hex.EncodeToString(h.Sum(nil)),
		EntryCount:     len(entries),
	}, nil
}

// Evaluate composes authority matching, authority resolution, exact
// registration-authority binding, finite snapshot lookup, positive binding
// composition, and optional closed-lookup attestation.
func Evaluate(
	scope catalogregistration.CatalogScopeRef,
	authorityRecords []authoritymatching.DeclarationAuthorityRecord,
	targetAuthority catalogregistration.DeclarationAuthorityRef,
	entries []catalogregistration.Registration,
	query catalogregistration.Binding,
	closedWitness *ClosedLookupWitness,
) (EvaluationResult, error) {
	if !scope.Valid() || !targetAuthority.Valid() || !query.Valid() {
		return EvaluationResult{}, ErrInvalidClosureInput
	}
	if query.CatalogScope() != scope {
		return EvaluationResult{}, fmt.Errorf("%w: query scope differs from catalog scope", ErrInvalidClosureInput)
	}
	authoritySnap, err := authoritymatching.NewFiniteAuthoritySnapshot(scope, authorityRecords)
	if err != nil {
		return EvaluationResult{}, err
	}
	matchBinding, err := authoritymatching.NewAuthorityMatchBinding(scope, targetAuthority)
	if err != nil {
		return EvaluationResult{}, err
	}
	match, err := authoritySnap.Match(matchBinding)
	if err != nil {
		return EvaluationResult{}, err
	}
	resolved, err := authorityresolution.ResolveInSnapshot(match)
	if err != nil {
		return EvaluationResult{}, err
	}
	outcome, ok := resolved.Outcome()
	if !ok {
		return EvaluationResult{}, ErrInvalidClosureInput
	}
	switch outcome {
	case authorityresolution.OutcomeNotResolvedNoMatchInSnapshot:
		return EvaluationResult{
			Schema:        ClosureSchema,
			ScopeID:       scope.ID(),
			ScopeRevision: scope.Revision(),
			Status:        StatusUnresolvedAuthority,
			ReasonCode:    "authority_not_present_in_snapshot",
		}, nil
	case authorityresolution.OutcomeNotResolvedMultipleMatchesInSnapshot:
		return EvaluationResult{
			Schema:        ClosureSchema,
			ScopeID:       scope.ID(),
			ScopeRevision: scope.Revision(),
			Status:        StatusAmbiguousAuthority,
			ReasonCode:    "multiple_authority_matches_in_snapshot",
		}, nil
	}

	resolvedAuth, ok := resolved.ResolvedAuthority()
	if !ok {
		return EvaluationResult{}, ErrInvalidClosureInput
	}
	queryResult, err := catalogregistration.EvaluatedRegistered(query)
	if err != nil {
		return EvaluationResult{}, err
	}
	queryReg, ok := queryResult.Registration()
	if !ok {
		return EvaluationResult{}, ErrInvalidClosureInput
	}
	decision, err := registrationauthoritybinding.Compare(
		registrationauthoritybinding.ExactAuthorityBindingV0Alpha1(),
		resolvedAuth,
		queryReg,
	)
	if err != nil {
		return EvaluationResult{}, err
	}
	exactBinding, matched := decision.ExactBindingWitness()
	if !matched {
		return EvaluationResult{
			Schema:        ClosureSchema,
			ScopeID:       scope.ID(),
			ScopeRevision: scope.Revision(),
			Status:        StatusAttributionMismatch,
			ReasonCode:    "registration_authority_does_not_match_resolved_authority",
		}, nil
	}

	snap, err := cataloglookup.NewFiniteSnapshot(scope, entries)
	if err != nil {
		return EvaluationResult{}, err
	}
	lookup, err := snap.Lookup(query)
	if err != nil {
		return EvaluationResult{}, err
	}
	if _, present := lookup.Registration(); present {
		if _, err := snapshotregistrationbinding.ComposePositive(lookup, exactBinding); err != nil {
			return EvaluationResult{}, err
		}
		return EvaluationResult{
			Schema:        ClosureSchema,
			ScopeID:       scope.ID(),
			ScopeRevision: scope.Revision(),
			Status:        StatusRegistered,
			ReasonCode:    "positive_snapshot_member_exact_binding",
		}, nil
	}

	if closedWitness == nil {
		return EvaluationResult{
			Schema:        ClosureSchema,
			ScopeID:       scope.ID(),
			ScopeRevision: scope.Revision(),
			Status:        StatusOpenCatalog,
			ReasonCode:    "missing_closed_lookup_witness",
		}, nil
	}
	expected, err := SealSnapshot(scope, entries)
	if err != nil {
		return EvaluationResult{}, err
	}
	if *closedWitness != expected {
		return EvaluationResult{
			Schema:        ClosureSchema,
			ScopeID:       scope.ID(),
			ScopeRevision: scope.Revision(),
			Status:        StatusOpenCatalog,
			ReasonCode:    "closed_lookup_witness_mismatch",
		}, nil
	}
	witnessCopy := *closedWitness
	return EvaluationResult{
		Schema:        ClosureSchema,
		ScopeID:       scope.ID(),
		ScopeRevision: scope.Revision(),
		Status:        StatusNotRegisteredClosed,
		ClosedWitness: &witnessCopy,
		ReasonCode:    "absent_from_sealed_closed_catalog",
	}, nil
}
