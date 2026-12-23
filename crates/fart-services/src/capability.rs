//! Unified `CapabilityService`, versioned 6-object `ModelRegistry`,
//! `PresentationSelectionProfile`, `EpistemicClaimProfile`, and canonical-JSON
//! Negative-Space & Composition-Stress ontology conformance corpora.

pub use fart_domain::ontology::LawContextRef;
use fart_domain::ontology::{
    EpistemicClaimClass, FallbackPolicy, MeasurementInteraction, PrecisionClass,
};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

/// Versioned schema for the unified native capability report.
pub const CAPABILITY_REPORT_SCHEMA: &str = "fart.capability-service-report/v1";
/// Versioned schema for the native model registry.
pub const MODEL_REGISTRY_SCHEMA: &str = "fart.model-registry/v1";

/// Separate epistemic claim metadata (never collapsed to one confidence scalar).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EpistemicClaimProfile {
    /// Fundamental claim category.
    pub claim_class: EpistemicClaimClass,
    /// Empirical support status (`none`, `literature-relative`, `calibrated`).
    pub empirical_support: &'static str,
    /// Implementation assurance class.
    pub assurance: &'static str,
    /// Verification level (`code-verified`, `solution-verified`, `axiom-conformance`).
    pub verification_evidence: &'static str,
    /// Source revision or equation citation.
    pub source_revision: &'static str,
    /// Explicit nonclaims.
    pub nonclaims: &'static [&'static str],
}

/// Model definition entry separating equation identity from implementation and runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelDefinition {
    /// Stable model identifier.
    pub id: &'static str,
    /// Equation revision.
    pub version: &'static str,
    /// Governing law context reference.
    pub law_context: &'static str,
    /// Native implementation revision.
    pub implementation_revision: &'static str,
    /// Precision class.
    pub precision_class: PrecisionClass,
    /// Epistemic claim axes.
    pub epistemic: EpistemicClaimProfile,
    /// Declared input contract schema.
    pub input_schema: &'static str,
    /// Declared observable outputs.
    pub observables: &'static [&'static str],
    /// Whether an immutable fitted/trained artifact is attached (`None` for analytical models).
    pub artifact_digest: Option<&'static str>,
}

/// Explicit presentation selection outcome.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PresentationSelection {
    /// Requested BCP 47 locale tag.
    pub requested_locale: String,
    /// Selected locale tag, or `None` when `no-presentation`.
    pub selected_locale: Option<String>,
    /// Whether fallback occurred.
    pub fallback_used: bool,
    /// Status token (`exact`, `fallback`, `no-presentation`).
    pub status: &'static str,
}

/// Select a presentation locale strictly from the explicit request and declared
/// fallback chain—never from OS environment locale or catalog order.
pub fn select_presentation(
    requested: &str,
    available: &[&str],
    policy: FallbackPolicy,
    explicit_chain: &[&str],
) -> PresentationSelection {
    if available.contains(&requested) {
        return PresentationSelection {
            requested_locale: requested.to_owned(),
            selected_locale: Some(requested.to_owned()),
            fallback_used: false,
            status: "exact",
        };
    }
    if policy == FallbackPolicy::ExplicitChain {
        for &candidate in explicit_chain {
            if available.contains(&candidate) {
                return PresentationSelection {
                    requested_locale: requested.to_owned(),
                    selected_locale: Some(candidate.to_owned()),
                    fallback_used: true,
                    status: "fallback",
                };
            }
        }
    }
    PresentationSelection {
        requested_locale: requested.to_owned(),
        selected_locale: None,
        fallback_used: false,
        status: "no-presentation",
    }
}

/// Built-in versioned model registry (no single universal model score).
pub fn built_in_models() -> Vec<ModelDefinition> {
    vec![
        ModelDefinition {
            id: "continuum.rigid-calorically-perfect-ideal-mixture",
            version: "v0alpha1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-reservoir/v0alpha1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "none",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "ideal-gas-thermodynamics-v1",
                nonclaims: &["no-wall-heat-transfer", "no-empirical-validation"],
            },
            input_schema: "fart.reservoir-prediction-request/v0alpha1",
            observables: &[
                "mass_out_kg",
                "pressure_pa",
                "temperature_k",
                "enthalpy_out_j",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "continuum.quasi-steady-isentropic-converging-restriction",
            version: "v0alpha1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-restriction/v0alpha1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "literature-relative",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "nasa-isentropic-mass-flow-v1",
                nonclaims: &["no-viscous-boundary-layer", "no-supersonic-plume"],
            },
            input_schema: "fart.restriction-prediction-request/v0alpha1",
            observables: &["mass_flow_kg_per_s", "throat_mach", "thrust_n", "recoil_n"],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "continuum.quasi-steady-coupled-blowdown",
            version: "v0alpha1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-blowdown/v0alpha1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "literature-relative",
                assurance: "executable-candidate",
                verification_evidence: "solution-verified",
                source_revision: "dutton-coverdill-1997-analytical",
                nonclaims: &["no-exterior-plume", "no-physical-acoustics"],
            },
            input_schema: "fart.walk-case/v0alpha1",
            observables: &[
                "elapsed_s",
                "mass_out_kg",
                "impulse_n_s",
                "formation_number",
                "peak_exit_mach",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "gas.flatus-mixture",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-mixture/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "literature-relative",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "nasa-cea-rp1311-tomlin-suarez-v1",
                nonclaims: &[
                    "teaching-default-not-individual-calibration",
                    "trace-odorants-excluded-from-bulk-eos",
                ],
            },
            input_schema: "gas.flatus-mixture/v1",
            observables: &[
                "molar_mass_g_mol",
                "gamma",
                "sound_speed_m_s",
                "isothermal_clock_factor_s_m",
                "condensation_flagged",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "valve.two-mass-fsi",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-valve-fsi/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "literature-relative",
                assurance: "executable-candidate",
                verification_evidence: "solution-verified",
                source_revision: "fletcher-1993-ishizaka-flanagan-titze-v1",
                nonclaims: &[
                    "lumped-1d-quasisteady-gap-no-duct-resonance",
                    "fictional-mechanical-defaults-not-anatomy",
                ],
            },
            input_schema: "valve.two-mass-fsi-config/v1",
            observables: &[
                "onset_pressure_pa",
                "onset_frequency_hz",
                "stability_verdict",
                "limit_cycle_amplitude_m",
                "energy_balance_residual_j",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "interface.wet-mucus",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-wet-interface/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "literature-relative",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "reynolds-squeeze-pilch-erdman-dro001-002-v1",
                nonclaims: &[
                    "uncalibrated-mucosal-rheology-spread",
                    "droplet-count-refused-below-3-grid-cells",
                ],
            },
            input_schema: "interface.wet-film-params/v1",
            observables: &[
                "capillary_bridge_force_n",
                "squeeze_dissipation_j",
                "adhesion_hysteresis_j",
                "breakup_probability",
                "droplet_count_estimate",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "uq.sobol-saltelli-jansen",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-sensitivity/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "none",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "saltelli-2010-joe-kuo-kucherenko-song-v1",
                nonclaims: &[
                    "independent-marginals-only-uncalibrated-priors",
                    "identifiability-collapse-cd-times-area",
                ],
            },
            input_schema: "uq.sobol-request/v1",
            observables: &[
                "first_order_s",
                "total_order_st",
                "bootstrap_ci_95",
                "dgsm_nu",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "mission.escape-earth-by-nozzle",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-missions/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "none",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "de-laval-tsiolkovsky-ascent-v1",
                nonclaims: &[
                    "idealized-cold-gas-and-point-mass-ascent",
                    "not-flight-certified-launch-guidance",
                ],
            },
            input_schema: "mission.escape-earth-config/v1",
            observables: &[
                "ideal_exhaust_speed_m_s",
                "ideal_log10_mass_ratio",
                "staged_payload_ratio",
                "ascent_gravity_loss_m_s",
                "ascent_drag_loss_m_s",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "acoustics.array-planetary",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-acoustics-lab/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "literature-relative",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "maurice-2022-das-csm-sofa-hrir-v1",
                nonclaims: &[
                    "modeled-uncalibrated-array-and-spl",
                    "free-field-synthetic-hrtf-not-individual-ear-scan",
                ],
            },
            input_schema: "acoustics.array-spl-request/v1",
            observables: &[
                "das_peak_xy_m",
                "csm_peak_xy_m",
                "spl_db",
                "mars_phase_speed_m_s",
                "expected_itd_s",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "rarefied.gas-dynamics",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-rarefied/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "published-clausing-and-knudsen",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "maxwell-slip-clausing-1932-tpmc-v1",
                nonclaims: &[
                    "transitional-knudsen-refused-requires-dsmc",
                    "cryo-he-two-fluid-context-only-zero-solver-claim",
                ],
            },
            input_schema: "rarefied.pack-request/v1",
            observables: &[
                "maxwell_slip_multiplier",
                "clausing_transmission_prob",
                "initial_mass_flux_kg_s",
                "tau_effusion_s",
                "tpmc_transmission_prob",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "physics.strong-gravity",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-strong-gravity/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "general-relativity-parker-1958",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "schwarzschild-parker-isothermal-v1",
                nonclaims: &[
                    "horizon-interior-and-quantum-gravity-refused",
                    "tidal-disruption-refuses-continuum-assumption",
                ],
            },
            input_schema: "strong-gravity.request/v1",
            observables: &[
                "schwarzschild_radius_m",
                "redshift_alpha",
                "tidal_acceleration_m_s2",
                "critical_sonic_radius_m",
            ],
            artifact_digest: None,
        },
        ModelDefinition {
            id: "forensic.audio-inference",
            version: "v1",
            law_context: "earth.continuum.si@v0alpha1",
            implementation_revision: "rust-forensic/v1",
            precision_class: PrecisionClass::Verified,
            epistemic: EpistemicClaimProfile {
                claim_class: EpistemicClaimClass::EstablishedPhysics,
                empirical_support: "synthetic-roundtrip-only",
                assurance: "executable-candidate",
                verification_evidence: "code-verified",
                source_revision: "yin-parseval-abc-ppc-v1",
                nonclaims: &[
                    "uncalibrated-gain-leaves-distance-and-pressure-confounded",
                    "cd-times-area-and-k-over-mu-unidentifiable",
                ],
            },
            input_schema: "forensic.wav-inference/v1",
            observables: &[
                "median_f0_hz",
                "overpressure_pa",
                "conductance_cd_a_m2",
                "stiffness_scale",
                "normalized_feature_residual",
            ],
            artifact_digest: None,
        },
    ]
}

/// Render the built-in model registry as JSON.
pub fn model_registry_json() -> Value {
    let items: Vec<Value> = built_in_models()
        .into_iter()
        .map(|m| {
            json!({
                "id": m.id,
                "version": m.version,
                "law_context": m.law_context,
                "implementation_revision": m.implementation_revision,
                "precision_class": m.precision_class.as_str(),
                "certifying": m.precision_class.certifying(),
                "input_schema": m.input_schema,
                "observables": m.observables,
                "artifact_digest": m.artifact_digest,
                "epistemic": {
                    "claim_class": m.epistemic.claim_class.as_str(),
                    "empirical_support": m.epistemic.empirical_support,
                    "assurance": m.epistemic.assurance,
                    "verification_evidence": m.epistemic.verification_evidence,
                    "source_revision": m.epistemic.source_revision,
                    "nonclaims": m.epistemic.nonclaims
                }
            })
        })
        .collect();
    json!({
        "schema": MODEL_REGISTRY_SCHEMA,
        "universal_score": null,
        "models": items
    })
}

/// Look up one model by ID in the built-in registry.
pub fn inspect_model_json(id: &str) -> Option<Value> {
    built_in_models().into_iter().find(|m| m.id == id).map(|m| {
        json!({
            "schema": MODEL_REGISTRY_SCHEMA,
            "id": m.id,
            "version": m.version,
            "law_context": m.law_context,
            "implementation_revision": m.implementation_revision,
            "precision_class": m.precision_class.as_str(),
            "input_schema": m.input_schema,
            "observables": m.observables,
            "epistemic": {
                "claim_class": m.epistemic.claim_class.as_str(),
                "empirical_support": m.epistemic.empirical_support,
                "verification_evidence": m.epistemic.verification_evidence,
                "nonclaims": m.epistemic.nonclaims
            }
        })
    })
}

/// Compose a typed capability report for one exact law context reference
/// without inventing Earth defaults for non-Earth or opaque contexts.
pub fn inspect_capabilities(law_ref: &LawContextRef) -> Value {
    let canonical = law_ref.canonical_ref();
    let capabilities = match canonical.as_str() {
        "earth.continuum.si@v0alpha1" => json!([
            {"id": "catalog.inspect", "status": "available", "owner": "catalog-registration"},
            {"id": "thermodynamics.finite-reservoir", "status": "available", "owner": "rust-reservoir/v0alpha1"},
            {"id": "flow.subsonic", "status": "available", "owner": "rust-restriction/v0alpha1"},
            {"id": "flow.choking-boundary", "status": "available", "owner": "rust-restriction/v0alpha1"},
            {"id": "blowdown.coupled-accurate", "status": "available", "owner": "rust-blowdown/v0alpha1"},
            {"id": "metrology.reference-pfft", "status": "available", "owner": "ref:rp1:v1"}
        ]),
        "conformance.relation.atemporal@v0alpha1" => json!([
            {"id": "catalog.inspect", "status": "available", "owner": "catalog-registration"}
        ]),
        "conformance.opaque.minimal@v0alpha1" => json!([
            {"id": "catalog.inspect", "status": "available", "owner": "catalog-registration"}
        ]),
        _ => json!([]),
    };
    let registered = !capabilities.as_array().is_some_and(Vec::is_empty);
    json!({
        "schema": CAPABILITY_REPORT_SCHEMA,
        "law_context": {
            "id": law_ref.id(),
            "version": law_ref.version()
        },
        "registered": registered,
        "earth_defaults_injected": false,
        "capabilities": capabilities
    })
}

/// One canonical-JSON ontology conformance fixture record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OntologyFixtureDigest {
    /// Fixture identifier from the Negative-Space or Composition-Stress corpus.
    pub id: &'static str,
    /// Corpus category (`negative-space` or `composition-stress`).
    pub corpus: &'static str,
    /// Canonical RFC 8785 SHA-256 digest after round-trip.
    pub canonical_sha256: String,
    /// Whether this fixture mutates case identity via measurement interaction.
    pub measurement_mutates_identity: bool,
}

/// Round-trip the 12-row Negative-Space Matrix and 8-row Composition-Stress
/// Corpus through RFC 8785 canonical JSON and verify deterministic digests.
pub fn verify_ontology_corpus() -> Result<Vec<OntologyFixtureDigest>, String> {
    let fixtures: Vec<(&'static str, &'static str, MeasurementInteraction, Value)> = vec![
        (
            "ns.minimal-opaque",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r1","law_context_set":["conformance.opaque.minimal@v0alpha1"],"scope":"s0","provenance":"p0"}}),
        ),
        (
            "ns.atemporal-relation",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r2","law_context_set":["conformance.relation.atemporal@v0alpha1"],"scope":"s0","provenance":"p0"},"ordering":null}),
        ),
        (
            "ns.partial-order",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r3","law_context_set":["conformance.partial-order@v0alpha1"],"scope":"s0","provenance":"p0"},"order_kind":"dag"}),
        ),
        (
            "ns.cyclic-structure",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r4","law_context_set":["conformance.cyclic@v0alpha1"],"scope":"s0","provenance":"p0"},"order_kind":"cyclic"}),
        ),
        (
            "ns.nonsymbolic-observer",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r5","law_context_set":["conformance.distributed@v0alpha1"],"scope":"s0","provenance":"p0"},"observer":{"linguistic":false,"distributed":true}}),
        ),
        (
            "ns.no-emitter-exterior",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r6","law_context_set":["conformance.source-free@v0alpha1"],"scope":"s0","provenance":"p0"},"emitter":null,"exterior":null}),
        ),
        (
            "ns.non-gaseous-transfer",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r7","law_context_set":["conformance.non-gaseous@v0alpha1"],"scope":"s0","provenance":"p0"},"carrier":"charge-packet"}),
        ),
        (
            "ns.discrete-graph",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r8","law_context_set":["conformance.graph@v0alpha1"],"scope":"s0","provenance":"p0"},"nodes":4,"edges":[[0,1],[1,2],[2,3]]}),
        ),
        (
            "ns.no-bridge-refusal",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r9","law_context_set":["law.a@v1","law.b@v1"],"scope":"s0","provenance":"p0"},"bridge":null,"disposition":"refused_no_bridge"}),
        ),
        (
            "ns.explicit-bridge",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r10","law_context_set":["law.a@v1","law.b@v1"],"scope":"s0","provenance":"p0"},"bridge":"bridge.ab@v1"}),
        ),
        (
            "ns.no-shared-observable",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r11","law_context_set":["law.a@v1","law.b@v1"],"scope":"s0","provenance":"p0"},"comparison":"no_shared_observable"}),
        ),
        (
            "ns.lossy-spatial-projection",
            "negative-space",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"r12","law_context_set":["conformance.nonspatial@v0alpha1"],"scope":"s0","provenance":"p0"},"projection":{"lossy":true,"preserved":["topology"]}}),
        ),
        (
            "cs.rich-empirical",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c1","law_context_set":["earth.continuum.si@v0alpha1"],"scope":"s0","provenance":"p0"},"empirical_class":"literature-relative"}),
        ),
        (
            "cs.rich-formal",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c2","law_context_set":["conformance.formal-axiom@v0alpha1"],"scope":"s0","provenance":"p0"},"claim_class":"fictional_axiom"}),
        ),
        (
            "cs.narrow-hybrid-bridge",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c3","law_context_set":["earth.continuum.si@v0alpha1","conformance.graph@v0alpha1"],"scope":"s0","provenance":"p0"},"bridge":"bridge.narrow@v1"}),
        ),
        (
            "cs.lossy-translation",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c4","law_context_set":["earth.continuum.si@v0alpha1"],"scope":"s0","provenance":"p0"},"translation_loss":["channel","ontology","locale"]}),
        ),
        (
            "cs.distributed-observer",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c5","law_context_set":["conformance.distributed@v0alpha1"],"scope":"s0","provenance":"p0"},"observer_nodes":7}),
        ),
        (
            "cs.measurement-back-action",
            "composition-stress",
            MeasurementInteraction::StateAlteringMeasurement,
            json!({"kernel":{"record_id":"c6","law_context_set":["conformance.quantum-toy@v0alpha1"],"scope":"s0","provenance":"p0"},"interaction":"state_altering_measurement"}),
        ),
        (
            "cs.partial-order-multiplayer",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c7","law_context_set":["conformance.partial-order@v0alpha1"],"scope":"s0","provenance":"p0"},"seats":["operator","spectator"]}),
        ),
        (
            "cs.nonhuman-signal",
            "composition-stress",
            MeasurementInteraction::ReadOnlyView,
            json!({"kernel":{"record_id":"c8","law_context_set":["conformance.signal@v0alpha1"],"scope":"s0","provenance":"p0"},"channel":"continuous-chemical-gradient"}),
        ),
    ];
    let mut results = Vec::with_capacity(fixtures.len());
    for (id, corpus, interaction, value) in fixtures {
        let canonical = to_canonical_json(&value).map_err(|e| e.to_string())?;
        let reparsed: Value = serde_json::from_str(&canonical).map_err(|e| e.to_string())?;
        let roundtrip = to_canonical_json(&reparsed).map_err(|e| e.to_string())?;
        if canonical != roundtrip {
            return Err(format!("canonical round-trip diverged for {id}"));
        }
        let mut hasher = Sha256::new();
        hasher.update(canonical.as_bytes());
        let digest = hasher
            .finalize()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        results.push(OntologyFixtureDigest {
            id,
            corpus,
            canonical_sha256: digest,
            measurement_mutates_identity: interaction.mutates_case_identity(),
        });
    }
    Ok(results)
}
