//! NASA-STD-7009B Appendix E model credibility self-assessment tables (`#102`).
//!
//! DISCLAIMER: All ratings in this module are internal self-assessments structured
//! against a public methodology framework (NASA-STD-7009B, 2024). Per
//! `docs/VERIFICATION.md`, this module implies NO NASA, NIST, aerospace, medical,
//! or regulatory certification, approval, or endorsement.

use serde_json::{Value, json};
use std::collections::BTreeSet;

use crate::capability::built_in_models;

/// Versioned JSON schema for model credibility tables.
pub const CREDIBILITY_TABLE_SCHEMA: &str = "fart.model-credibility-table/v1";

/// Explicit non-endorsement notice printed in text, CSV, and JSON headers.
pub const NON_ENDORSEMENT_DISCLAIMER: &str = "Self-assessment structured against public NASA-STD-7009B Appendix E factors; does not claim or imply NASA, NIST, aerospace, medical, or regulatory approval or certification.";

/// The exact eight NASA-STD-7009B Appendix E credibility factor keys (4 development + 4 use).
pub const NASA_STD_7009B_FACTORS: [(&str, &str); 8] = [
    ("Data Pedigree", "development"),
    ("Verification", "development"),
    ("Validation", "development"),
    ("Development Technical Review", "development"),
    ("Use Assessment", "use"),
    ("Input Pedigree", "use"),
    ("Uncertainty Characterization", "use"),
    ("Results Robustness", "use"),
];

/// One row of a model's NASA-STD-7009B Appendix E credibility self-assessment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CredibilityFactorRow {
    /// One of the 8 NASA-STD-7009B Appendix E factor names.
    pub factor: &'static str,
    /// `"development"` or `"use"` side of Appendix E.
    pub side: &'static str,
    /// Concrete repository test/fixture/doc evidence pointer or `"none"`.
    pub evidence_pointer: &'static str,
    /// Honest qualitative self-assessment level (`"none"`, `"low"`, `"moderate"`, `"high"`, `"literature-relative"`, etc.).
    pub level_claimed: &'static str,
    /// Concrete verification, benchmark, or experimental work required to advance this factor.
    pub what_would_raise_it: &'static str,
}

/// Complete eight-factor self-assessment profile for one registered model.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModelCredibilityRecord {
    /// Registered `ModelDefinition::id`.
    pub model_id: &'static str,
    /// Equation/model version.
    pub version: &'static str,
    /// All 8 NASA-STD-7009B Appendix E rows in canonical factor order.
    pub rows: Vec<CredibilityFactorRow>,
}

/// Build an 8-row helper preserving exact Appendix E factor names and ordering.
#[allow(clippy::too_many_arguments)]
fn eight_rows(
    data_pedigree: (&'static str, &'static str, &'static str),
    verification: (&'static str, &'static str, &'static str),
    validation: (&'static str, &'static str, &'static str),
    dev_review: (&'static str, &'static str, &'static str),
    use_assess: (&'static str, &'static str, &'static str),
    input_pedigree: (&'static str, &'static str, &'static str),
    uncertainty: (&'static str, &'static str, &'static str),
    robustness: (&'static str, &'static str, &'static str),
) -> Vec<CredibilityFactorRow> {
    let entries = [
        data_pedigree,
        verification,
        validation,
        dev_review,
        use_assess,
        input_pedigree,
        uncertainty,
        robustness,
    ];
    NASA_STD_7009B_FACTORS
        .iter()
        .zip(entries)
        .map(|(&(factor, side), (ev, lvl, raise))| CredibilityFactorRow {
            factor,
            side,
            evidence_pointer: ev,
            level_claimed: lvl,
            what_would_raise_it: raise,
        })
        .collect()
}

/// Return complete 8-factor NASA-STD-7009B self-assessment records for every registered model.
pub fn built_in_credibility_records() -> Vec<ModelCredibilityRecord> {
    vec![
        ModelCredibilityRecord {
            model_id: "continuum.rigid-calorically-perfect-ideal-mixture",
            version: "v0alpha1",
            rows: eight_rows(
                (
                    "docs/METROLOGY.md; BIPM SI Brochure 9th ed",
                    "nominal-reference",
                    "Empirical equation-of-state gas table for humid multi-component discharges at elevated pressure",
                ),
                (
                    "crates/fart-core/tests/reservoir.rs; RES-001/RES-002; Go/Rust parity",
                    "high-code-verified",
                    "Add independent real-gas REFPROP cross-check beyond ideal/PR scope",
                ),
                (
                    "none (no empirical experimental trace comparison)",
                    "none",
                    "Compare predicted pressure decay against instrumented rigid-tank test rig",
                ),
                (
                    "docs/research/MODEL_REVIEW.md; Go oracle internal/model",
                    "moderate-internal",
                    "Independent external domain review of wall heat-transfer omission envelopes",
                ),
                (
                    "docs/SIMULATION.md; docs/VERIFICATION.md",
                    "moderate-documented",
                    "Explicit user-facing non-adiabatic thermal relaxation bound check",
                ),
                (
                    "crates/fart-domain explicit SI unit & positive-finite validators",
                    "moderate-bounded",
                    "Measurement gauge-calibration sigma attachment on pressure inputs",
                ),
                (
                    "crates/fart-core/src/sensitivity.rs (`clock-log` & `clock` Sobol/DGSM)",
                    "high-global-sobol",
                    "Add correlated (V, P0) laboratory input priors",
                ),
                (
                    "crates/fart-core/tests/reservoir.rs subnormal/overflow boundary tests",
                    "high-numerical",
                    "Real-gas enthalpy departure regression at cryogenic saturation",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "continuum.quasi-steady-isentropic-converging-restriction",
            version: "v0alpha1",
            rows: eight_rows(
                (
                    "docs/RESEARCH.md (NASA isentropic orifice relations, RP-1311)",
                    "literature-baseline",
                    "Measured orifice discharge coefficient Cd(Re, geometry) lookup tables",
                ),
                (
                    "crates/fart-core/tests/restriction.rs; NOZ-001/NOZ-002; Go parity",
                    "high-code-verified",
                    "Add viscous compressible Fanno boundary-layer benchmark comparison",
                ),
                (
                    "none (analytical subsonic/choked transition only)",
                    "none",
                    "Measure Cd*A collapse on calibrated non-biological converging bench nozzle",
                ),
                (
                    "docs/research/MODEL_REVIEW.md; internal/restriction Go oracle",
                    "moderate-internal",
                    "Independent review of low-Re discharge coefficient breakdown below Re=100",
                ),
                (
                    "docs/VERIFICATION.md NOZ-001/NOZ-002 applicability envelope",
                    "moderate-documented",
                    "Automated Strouhal quasi-steady validity warning when dA/dt is rapid",
                ),
                (
                    "crates/fart-domain finite positivity & choked boundary guards",
                    "moderate-bounded",
                    "Separately measure A and Cd (presently non-identifiable Cd*A product)",
                ),
                (
                    "crates/fart-core/src/identifiability.rs; Sobol sensitivity (`clock-log`)",
                    "high-global-sobol",
                    "Propagate Cd(Re) flow-dependent uncertainty across pulse tail",
                ),
                (
                    "crates/fart-core/tests/restriction.rs choked plateau & subnormal tests",
                    "high-numerical",
                    "Extend verification to non-ideal gamma(T) nozzle integration",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "continuum.quasi-steady-coupled-blowdown",
            version: "v0alpha1",
            rows: eight_rows(
                (
                    "docs/BLOWDOWN_REFERENCE.md; Dutton & Coverdill (1997)",
                    "literature-baseline",
                    "High-rate transient tank pressure + temperature transducer dataset",
                ),
                (
                    "crates/fart-core/tests/blowdown.rs; PHY-004/PHY-005; Hurwitz zeta clock check",
                    "high-solution-verified",
                    "Verify variable wall heat transfer h_w(t) thermal transition regime",
                ),
                (
                    "docs/research/VALIDATION_PLAN.md (none active; proposed rigid tank rig)",
                    "none",
                    "Run instrumented non-biological bench test per E <= 2*u_val",
                ),
                (
                    "docs/research/MODEL_REVIEW.md; internal/coupledblowdown Go oracle",
                    "moderate-internal",
                    "External peer audit of adiabatic-vs-isothermal crossover assumptions",
                ),
                (
                    "docs/BLOWDOWN_REFERENCE.md; `fart walk` & `fart bench` contracts",
                    "moderate-documented",
                    "Coupled interior thermal stratification warning for slow pulses",
                ),
                (
                    "crates/fart-core/src/diagnostics.rs; IDENTIFIABILITY Cd*A disclosure",
                    "moderate-bounded",
                    "Independent optical area measurement breaking Cd*A collinearity",
                ),
                (
                    "crates/fart-core/src/sensitivity.rs (`clock` Sobol/Jansen + bootstrap CI)",
                    "high-global-sobol",
                    "Include valve-area oscillation uncertainty directly inside blowdown UQ",
                ),
                (
                    "crates/fart-core/tests/wave5_physics.rs; adaptive relTol=1e-8 refinement",
                    "high-numerical",
                    "Multi-regime convergence across choked-to-subsonic transition kink",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "gas.flatus-mixture",
            version: "v1",
            rows: eight_rows(
                (
                    "Suarez et al. (1997) G1028; Tomlin et al. (1991) Gut 32:665; NASA RP-1311",
                    "published-literature",
                    "Multi-subject time-resolved composition vs per-passage teaching medians",
                ),
                (
                    "crates/fart-core/tests/wave14_mixture.rs (Cantera/CEA 0.1% table & pure limits)",
                    "high-code-verified",
                    "Check virial cross-second-coefficient mixture PR departures above 5 MPa",
                ),
                (
                    "crates/fart-core/tests/wave14_mixture.rs (nominal literature thermodynamic table)",
                    "qualitative-thermo-reference",
                    "Measure humid H2/CO2/N2 gas mixture sound speed in acoustic impedance tube",
                ),
                (
                    "Issue #100 math appendix + Sensors (2022) GC-TCD error model review",
                    "moderate-internal",
                    "External combustion/biogas thermodynamics review of condensation kinetics",
                ),
                (
                    "docs/MODELS.md & NON_CALIBRATED_COMPOSITION_SCOPE (teaching default only)",
                    "high-explicit-nonclaims",
                    "Block accidental clinical use via stronger schema-level disclaimers",
                ),
                (
                    "Sensors (2022) 22:838 GC-TCD sigma bounds; Buck (1981) saturation curve",
                    "moderate-uncertain-ranges",
                    "Experimental hygrometry verifying saturation assumption rho_w=phi*p_sat",
                ),
                (
                    "crates/fart-core/src/sensitivity.rs (`flatus-sound-speed` Sobol + Dirichlet sampler)",
                    "high-global-sobol",
                    "Correlate fermentation gas ratios (H2 vs CH4 methanogen balance) in priors",
                ),
                (
                    "crates/fart-core/tests/wave14_mixture.rs (293-6000 K & 5.5 MPa frost flag)",
                    "high-numerical",
                    "Couple non-equilibrium nucleation rate into Phase-B condensation branch",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "valve.two-mass-fsi",
            version: "v1",
            rows: eight_rows(
                (
                    "Fletcher (1993) JASA 93:2172; Ishizaka & Flanagan (1972); Titze (1988); Starling law",
                    "literature-theoretical",
                    "Non-biological silicone/elastomer collapsible reed bench characterization",
                ),
                (
                    "crates/fart-core/tests/wave14_valve_fsi.rs (FSI-001, FSI-002, MMS order ~4, Heun parity)",
                    "high-code-verified",
                    "Add contact-phase implicit midpoint MMS & 2-parameter continuation curve",
                ),
                (
                    "Chan, Titze & Titze (1997) 0.13-0.34 kPa target; Laudato et al. (2024) post-buckling trend",
                    "qualitative-trend-only",
                    "Quantitative bench onset pressure & limit-cycle SPL test with E <= 2*u_val",
                ),
                (
                    "docs/research/MODEL_REVIEW.md; docs/research/VALVE_DESIGN.md; #99 appendix",
                    "moderate-internal",
                    "Independent fluid-structure review of quasi-steady separation ratio s_sep=1.2",
                ),
                (
                    "FletcherClass exposed openly; human preset marked fictional starting point",
                    "moderate-documented",
                    "Include downstream acoustic duct impedance loading beyond ka << 1 limit",
                ),
                (
                    "Christensen et al. (2015) E=5.18 MPa scale only; uncalibrated stiffness/mass",
                    "low-uncalibrated-inputs",
                    "Measure bench elastomer dynamic modulus, damping zeta, and rest gap h0",
                ),
                (
                    "crates/fart-core/src/sensitivity.rs (`onset` & `spl` Sobol/Jansen indices)",
                    "high-global-sobol",
                    "Include structural nonlinearity eta and separation ratio in Sobol sweep",
                ),
                (
                    "crates/fart-core/tests/wave14_valve_fsi.rs (dt refinement & choked/contact ledgers <1e-9 J)",
                    "high-numerical",
                    "Verify stiff contact penalty stability across 10x higher k_h",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "interface.wet-mucus",
            version: "v1",
            rows: eight_rows(
                (
                    "Bhattacharya & Siegmund (2015); Pilch & Erdman (1987); NASA SP-194; Buck (1981)",
                    "published-literature",
                    "Experimental rheological characterization of synthetic/mucus thin films",
                ),
                (
                    "crates/fart-core/tests/wave14_wet_interface.rs (dry exactness, Reynolds/Capillary MMS, DRO-001/DRO-002)",
                    "high-code-verified",
                    "Verify non-Newtonian power-law squeeze film and dynamic contact angle hysteresis",
                ),
                (
                    "Murugappan et al. (2010) & Chan et al. (1997) monotonic viscosity onset trend",
                    "qualitative-trend-only",
                    "Instrumented wet-membrane slit test measuring delayed opening & droplet size",
                ),
                (
                    "Issue #101 appendix (Laplace bridge correction & DRO-002 3-cell refusal gate)",
                    "moderate-internal",
                    "External multiphase review of Stage B Pilch-Erdman transition probabilities",
                ),
                (
                    "Stage A mechanical film + Stage B probabilistic breakup (DRO-002 sub-3-cell refusal)",
                    "high-explicit-nonclaims",
                    "Couple Lagrangian droplet transport and evaporation directly into 3D plume",
                ),
                (
                    "h_f, mu_f, gamma_s, theta explicitly marked unverified/uncalibrated in wet_interface.rs",
                    "low-uncalibrated-inputs",
                    "Bench tensiometry and viscometry bounds for surrogate mucosal liquids",
                ),
                (
                    "Parameter sweep support via ValveFsiConfig & WetFilmParams ranges",
                    "moderate-parameter-sweeps",
                    "Add dedicated 4-parameter wet-film Sobol index preset in sensitivity.rs",
                ),
                (
                    "crates/fart-core/tests/wave14_wet_interface.rs & wet FSI ledger <1e-8 J",
                    "high-numerical",
                    "Verify implicit squeeze-film solver for ultra-thin (< 1 um) high-viscosity films",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "uq.sobol-saltelli-jansen",
            version: "v1",
            rows: eight_rows(
                (
                    "Saltelli et al. (2010) CPC; Joe & Kuo (2008) primitive polynomials; Kucherenko & Song (2016)",
                    "established-algorithm-reference",
                    "Extend Joe-Kuo table beyond 12 dimensions if >6 uncertain parameters added",
                ),
                (
                    "crates/fart-core/tests/wave14_sensitivity.rs (exact analytic ln-t indices & interactions)",
                    "high-code-verified",
                    "Add Ishigami and Sobol-g non-monotonic polynomial analytic test functions",
                ),
                (
                    "none (mathematical UQ estimator checked against closed-form models)",
                    "not-applicable-uq-method",
                    "Compare convergence rate against independent quasi-Monte Carlo R implementation",
                ),
                (
                    "docs/RESEARCH.md & #102 appendix review",
                    "moderate-internal",
                    "External statistician review of bootstrap CI coverage for heavy-tailed outputs",
                ),
                (
                    "Reports explicit Cd*A non-identifiability & seeded Philox4x32 provenance",
                    "high-documented",
                    "Add dependent-input Shapley effect decomposition when correlated priors launch",
                ),
                (
                    "Validated input marginal specs (Uniform/LogNormal) + positive N >= 16 checks",
                    "high-bounded",
                    "Support empirical sample-quantile empirical distributions from CSV files",
                ),
                (
                    "Self-reports 95% bootstrap confidence intervals & DGSM upper bounds",
                    "high-uncertainty-aware",
                    "Add automatic adaptive N doubling when max CI width > 0.05",
                ),
                (
                    "crates/fart-core/tests/wave14_sensitivity.rs bit-identical seeded reruns",
                    "high-numerical",
                    "Verify stability under very small variance outputs near flat plateaus",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "mission.escape-earth-by-nozzle",
            version: "v1",
            rows: eight_rows(
                (
                    "Nozzle & US76/Mars ascent solvers (propulsion.rs, ascent.rs); IAU mu/R constants",
                    "published-aerospace",
                    "Add real regenerative cooling & chamber wall thermal limits for heated-gas study",
                ),
                (
                    "crates/fart-core/tests/wave15_missions.rs (closed-form v_e, Tsiolkovsky, dt refinement)",
                    "high-code-verified",
                    "Add 3-DOF trajectory attitude stability check for variable wind shear",
                ),
                (
                    "Benchmark comparison vs published cold-gas/methalox Isp textbooks only",
                    "textbook-comparison-only",
                    "Compare ascent gravity loss against open-source reference launcher flight telemetry",
                ),
                (
                    "docs/missions/ESCAPE_EARTH.md; docs/missions/WHAT_IF.md",
                    "moderate-internal",
                    "External aerospace systems engineering review of structural mass ratio assumptions",
                ),
                (
                    "Refuses/honestly flags insufficient TWR and single-stage structural cutoffs",
                    "high-explicit-nonclaims",
                    "Include atmospheric backpressure thrust loss variation directly inside Tsiolkovsky stage budget",
                ),
                (
                    "70 kg payload, composition, T0, P0, eps, area_ratio emitted explicitly in every report",
                    "moderate-explicit-inputs",
                    "Attach Monte Carlo dispersed inlet temperature/pressure sensitivity",
                ),
                (
                    "Closed-form log10 mass ratio + dt timestep refinement loss deltas reported",
                    "moderate-convergence-checked",
                    "Add Sobol sensitivity across nozzle area ratio and structural ratio eps",
                ),
                (
                    "crates/fart-core/tests/wave15_missions.rs avoids f64 overflow even at 10^44 mass ratio",
                    "high-numerical",
                    "Verify 6-stage numerical optimization at borderline TWR ~ 1.05",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "acoustics.array-planetary",
            version: "v1",
            rows: eight_rows(
                (
                    "Maurice et al. (2022) Nature 605:653 (Mars CO2); ISO 9613-1; AES69 SOFA HRIR table",
                    "published-literature",
                    "Ingest open Apache/CC0 measured KEMAR/CIPIC JSON HRIR dataset once license-audited",
                ),
                (
                    "crates/fart-core/tests/wave15_acoustics_lab.rs (ACO-001 monopole/dipole, DAS/CSM peak, Mars jump, ITD)",
                    "high-code-verified",
                    "Add broadband deconvolved CLEAN-SC beamforming test for multi-source scenes",
                ),
                (
                    "Mars dual-speed step (~10 m/s across 240 Hz) checked against Perseverance findings",
                    "literature-relative",
                    "Cross-check full 1/3-octave planetary SPL map against open Mars humidity variations",
                ),
                (
                    "docs/ACOUSTICS_LAB.md & Wave 15 architecture review",
                    "moderate-internal",
                    "External aeroacoustics review of multi-reflection array ground impedance terms",
                ),
                (
                    "Keeps modeled SPL maps strictly labeled as uncalibrated and separate from BS.1770-5 audio",
                    "high-explicit-nonclaims",
                    "Support multi-frequency broadband array cross-spectral matrix aggregation",
                ),
                (
                    "Validated frequency, distance, azimuth/elevation, and SOFA table schema bounds",
                    "high-bounded",
                    "Validate custom irregular sparse microphone geometries for spatial aliasing metrics",
                ),
                (
                    "Reports Rayleigh diffraction resolution lambda*R/D alongside beamform localization error",
                    "moderate-resolution-bounded",
                    "Add synthetic mic phase/gain calibration jitter Monte Carlo uncertainty bars",
                ),
                (
                    "crates/fart-core/tests/wave15_acoustics_lab.rs bit-identical PNG, WAV, and beamforming metrics",
                    "high-numerical",
                    "Test near-grazing array steering below 100 Hz where D << lambda",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "rarefied.gas-dynamics",
            version: "v1",
            rows: eight_rows(
                (
                    "Maxwell 1st-order slip, Smoluchowski temperature jump, Clausing (1932) integral equation",
                    "published-rarefied-theory",
                    "Add 2nd-order Burnett/Beskok-Karniadakis slip correlation for curved microchannels",
                ),
                (
                    "crates/fart-core/tests/wave16_rarefied.rs (Kn->0 limit, closed-form effusion, TPMC vs Clausing)",
                    "high-code-verified",
                    "Extend TPMC verification to rectangular MEMS slits and conical nozzles",
                ),
                (
                    "Clausing transmission values cross-checked at L/R = 1, 5, 10 via independent seeded TPMC",
                    "literature-relative",
                    "Compare TPMC tube conductance against MolFlow+ reference ASCII STL export",
                ),
                (
                    "docs/RAREFIED_AND_GRAVITY.md & #107 engineering review",
                    "moderate-internal",
                    "External vacuum-systems engineering review of CERN UHV and MEMS presets",
                ),
                (
                    "Explicitly refuses transitional regime (0.1 <= Kn < 10) naming DSMC & marks He II context-only",
                    "high-explicit-nonclaims",
                    "Couple slip conductance directly into moving-boundary FSI micro-reed solver",
                ),
                (
                    "Knudsen regime, L/R, accommodation coefficients, and Philox seed emitted explicitly",
                    "high-bounded",
                    "Accept user gas species molar mass & mean free path from mixture module",
                ),
                (
                    "Reports binomial standard error sqrt(p*(1-p)/N) and Clausing z-score on TPMC checks",
                    "high-uncertainty-aware",
                    "Add automatic variance reduction control variate anchored on thin-orifice transmission",
                ),
                (
                    "crates/fart-core/tests/wave16_rarefied.rs deterministic Philox4x32 seeded TPMC repeatability",
                    "high-numerical",
                    "Verify 48-cell Clausing Gauss-Seidel tolerance against 192-cell Richardson extrapolation",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "physics.strong-gravity",
            version: "v1",
            rows: eight_rows(
                (
                    "Schwarzschild static-observer lapse, Newtonian tidal gradient, Parker (1958) isothermal solar wind",
                    "published-relativity-astrophysics",
                    "Extend weak/strong observer transform to slowly rotating Kerr frame-dragging metrics",
                ),
                (
                    "crates/fart-core/tests/wave16_strong_gravity.rs (alpha->1 limit, 1/M^2 tidal law, Parker residual < 1e-11)",
                    "high-code-verified",
                    "Add polytropic Parker wind equation check for gamma != 1 coronal flows",
                ),
                (
                    "Parker sonic critical radius compared against 1 M_sun / 1.5 MK solar corona analytical scale",
                    "analytical-correspondence",
                    "Cross-check mass-loss flux against heliophysics coronal wind catalogs",
                ),
                (
                    "docs/RAREFIED_AND_GRAVITY.md & #108 review",
                    "moderate-internal",
                    "External astrophysics peer check of tidal containment threshold defaults",
                ),
                (
                    "Refuses r <= r_s horizon/interior & tidal disruption; marks quantum gravity outside scope",
                    "high-explicit-nonclaims",
                    "Emit per-mode redshift spectrogram overlay alongside scalar audio SHA-256 transform",
                ),
                (
                    "Validates mass > 0, r/rs > 1, source_length > 0, and c/sqrt(3) relativistic sound bound",
                    "high-bounded",
                    "Add non-isothermal coronal temperature gradient bounds",
                ),
                (
                    "Reports Parker equation residual max_residual explicitly per sample point",
                    "high-numerical-residual",
                    "Propagate coronal temperature uncertainty into sonic radius bounds",
                ),
                (
                    "Safeguarded Newton-bisection prevents wrong-branch switching across x = r/rc = 1",
                    "high-numerical",
                    "Test extreme supermassive 1e11 M_sun and micro black hole scales for f64 underflow",
                ),
            ),
        },
        ModelCredibilityRecord {
            model_id: "forensic.audio-inference",
            version: "v1",
            rows: eight_rows(
                (
                    "de Cheveigne & Kawahara (2002) YIN f0, Parseval FFT, ABC likelihood over valve.two-mass-fsi/v1",
                    "published-dsp-and-inference",
                    "Extend inference forward bank to include room reverberation convolution priors",
                ),
                (
                    "crates/fart-core/tests/wave16_forensic.rs (YIN < 2% error, synthetic roundtrip & PPC)",
                    "high-code-verified",
                    "Add empirical coverage simulation over 1,000 synthetic recordings (deferred until #117 batch)",
                ),
                (
                    "Synthetic roundtrip validation only; zero empirical human recording calibration claimed",
                    "synthetic-only",
                    "Validate blindly on mechanical bench rubber-valve microphone recordings with SPL calibrator",
                ),
                (
                    "docs/FORENSIC_AUDIO.md & #109 review",
                    "moderate-internal",
                    "External forensic acoustics & Bayesian UQ statistician review",
                ),
                (
                    "Lists Cd*A, k/mu, gain/r, and gas*T confounds plus forward-model mismatch note",
                    "high-explicit-nonclaims",
                    "Compute explicit 1D profile-likelihood flatness ratios for every fitted parameter",
                ),
                (
                    "Caps input WAV at 16 MiB PCM16 mono 8..192 kHz & candidate budget in 8..96",
                    "high-bounded",
                    "Support bounded multi-event segmentation for continuous >4s recordings",
                ),
                (
                    "Reports [p05, p50, p95] posterior intervals & posterior predictive resynthesis residual",
                    "moderate-uq-bounded",
                    "Verify Bayesian interval empirical coverage across #117 large-N sweep",
                ),
                (
                    "crates/fart-cli/tests/wave16_cli.rs confirms bit-identical physics_sha256 under --no-joke",
                    "high-numerical",
                    "Audit YIN subharmonic confusion across breathy/turbulent synthetic noise SNR sweeps",
                ),
            ),
        },
    ]
}

/// CI-enforced invariant check: fails if any model registered in [`built_in_models()`]
/// lacks a complete 8-factor NASA-STD-7009B credibility record.
pub fn verify_credibility_coverage() -> Result<(), String> {
    let models = built_in_models();
    let records = built_in_credibility_records();
    let expected_factors: BTreeSet<&str> = NASA_STD_7009B_FACTORS.iter().map(|(f, _)| *f).collect();

    for m in &models {
        let Some(rec) = records.iter().find(|r| r.model_id == m.id) else {
            return Err(format!(
                "registered model '{}' is missing a NASA-STD-7009B credibility record",
                m.id
            ));
        };
        if rec.rows.len() != 8 {
            return Err(format!(
                "credibility record for '{}' has {} rows, expected 8",
                m.id,
                rec.rows.len()
            ));
        }
        let found: BTreeSet<&str> = rec.rows.iter().map(|r| r.factor).collect();
        if found != expected_factors {
            return Err(format!(
                "credibility record for '{}' does not cover all 8 Appendix E factors",
                m.id
            ));
        }
        for row in &rec.rows {
            if row.evidence_pointer.trim().is_empty()
                || row.level_claimed.trim().is_empty()
                || row.what_would_raise_it.trim().is_empty()
            {
                return Err(format!(
                    "credibility factor '{}' on '{}' has empty metadata",
                    row.factor, m.id
                ));
            }
        }
    }
    Ok(())
}

/// Render credibility records in machine-readable JSON, filtering optionally to `model_filter`.
pub fn credibility_table_json(model_filter: Option<&str>) -> Result<Value, String> {
    verify_credibility_coverage()?;
    let all = built_in_credibility_records();
    let filtered: Vec<&ModelCredibilityRecord> = match model_filter {
        Some(id) => {
            let norm = id.trim();
            let hits: Vec<&ModelCredibilityRecord> =
                all.iter().filter(|r| r.model_id == norm).collect();
            if hits.is_empty() {
                return Err(format!("unknown registered model '{norm}'"));
            }
            hits
        }
        None => all.iter().collect(),
    };
    let models_json: Vec<Value> = filtered
        .into_iter()
        .map(|rec| {
            let rows: Vec<Value> = rec
                .rows
                .iter()
                .map(|row| {
                    json!({
                        "factor": row.factor,
                        "side": row.side,
                        "evidence_pointer": row.evidence_pointer,
                        "level_claimed": row.level_claimed,
                        "what_would_raise_it": row.what_would_raise_it
                    })
                })
                .collect();
            json!({
                "model_id": rec.model_id,
                "version": rec.version,
                "factor_count": rec.rows.len(),
                "factors": rows
            })
        })
        .collect();

    Ok(json!({
        "schema": CREDIBILITY_TABLE_SCHEMA,
        "framework": "NASA-STD-7009B Appendix E (self-assessment)",
        "disclaimer": NON_ENDORSEMENT_DISCLAIMER,
        "model_count": models_json.len(),
        "models": models_json
    }))
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_owned()
    }
}

/// Render credibility records in RFC-4180 CSV format.
pub fn credibility_table_csv(model_filter: Option<&str>) -> Result<String, String> {
    let val = credibility_table_json(model_filter)?;
    let mut out = String::from(
        "# SELF-ASSESSMENT ONLY (NASA-STD-7009B Appendix E structure; no NASA/medical endorsement)\n\
         model_id,version,factor,side,level_claimed,evidence_pointer,what_would_raise_it\n",
    );
    if let Some(models) = val["models"].as_array() {
        for m in models {
            let id = m["model_id"].as_str().unwrap_or("");
            let ver = m["version"].as_str().unwrap_or("");
            if let Some(factors) = m["factors"].as_array() {
                for f in factors {
                    let row = [
                        csv_escape(id),
                        csv_escape(ver),
                        csv_escape(f["factor"].as_str().unwrap_or("")),
                        csv_escape(f["side"].as_str().unwrap_or("")),
                        csv_escape(f["level_claimed"].as_str().unwrap_or("")),
                        csv_escape(f["evidence_pointer"].as_str().unwrap_or("")),
                        csv_escape(f["what_would_raise_it"].as_str().unwrap_or("")),
                    ];
                    out.push_str(&row.join(","));
                    out.push('\n');
                }
            }
        }
    }
    Ok(out)
}

/// Render credibility table in readable terminal text.
pub fn credibility_table_text(model_filter: Option<&str>) -> Result<String, String> {
    let val = credibility_table_json(model_filter)?;
    let mut out = format!(
        "F.A.R.T. Lab Model Credibility Matrix (NASA-STD-7009B Appendix E)\n\
         Notice: {NON_ENDORSEMENT_DISCLAIMER}\n\n"
    );
    if let Some(models) = val["models"].as_array() {
        for m in models {
            let id = m["model_id"].as_str().unwrap_or("");
            let ver = m["version"].as_str().unwrap_or("");
            out.push_str(&format!("Model: {id} ({ver})\n"));
            if let Some(factors) = m["factors"].as_array() {
                for f in factors {
                    out.push_str(&format!(
                        "  - [{}] {:<30} | level: {:<26} | evidence: {}\n      raise: {}\n",
                        f["side"].as_str().unwrap_or(""),
                        f["factor"].as_str().unwrap_or(""),
                        f["level_claimed"].as_str().unwrap_or(""),
                        f["evidence_pointer"].as_str().unwrap_or(""),
                        f["what_would_raise_it"].as_str().unwrap_or(""),
                    ));
                }
            }
            out.push('\n');
        }
    }
    Ok(out)
}
