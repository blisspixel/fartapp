//! Canonical five-workspace task catalog, optional user presets, and
//! display-only SI / Imperial unit conversion helpers (#110).
//!
//! Workspaces, presets, humor, and display units affect presentation only;
//! solvers, canonical digests, exports, and JSON schemas remain strictly SI.

use fart_core::quantities::convert_quantity;
use serde_json::{Value, json};
use std::fmt::Write as _;

/// Schema identifier for `fart catalog --format json`.
pub const CATALOG_SCHEMA: &str = "fart.catalog/v1";

/// Fixed five workspaces ordered consistently across CLI, TUI, and Desktop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WorkspaceId {
    /// Play and Missions: scenarios, exploration quests, flight, relay, and dock.
    Play,
    /// Lab and Bench: live blowdown bench, valve designer, constants, and nozzles.
    Bench,
    /// Analyze: inference, sensitivity, acoustics, field solvers, forensic WAV, and batching.
    Analyze,
    /// Library and Case Files: replays, archives, evidence, worksheets, cards, and reports.
    Library,
    /// Settings: doctor, config, completion, updates, accessibility, humor, depth, and units.
    Settings,
}

impl WorkspaceId {
    /// Fixed ordered list matching visual and F6 tab order across surfaces.
    pub const ALL: [Self; 5] = [
        Self::Play,
        Self::Bench,
        Self::Analyze,
        Self::Library,
        Self::Settings,
    ];

    /// Parse a case-insensitive CLI workspace filter token.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "play" | "play-and-missions" | "missions" => Some(Self::Play),
            "bench" | "lab" | "lab-and-bench" => Some(Self::Bench),
            "analyze" | "analysis" => Some(Self::Analyze),
            "library" | "cases" | "library-and-case-files" => Some(Self::Library),
            "settings" | "prefs" => Some(Self::Settings),
            _ => None,
        }
    }

    /// Stable machine identifier.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Play => "play",
            Self::Bench => "bench",
            Self::Analyze => "analyze",
            Self::Library => "library",
            Self::Settings => "settings",
        }
    }

    /// Full task-oriented workspace display title.
    pub const fn title(self) -> &'static str {
        match self {
            Self::Play => "Play and Missions",
            Self::Bench => "Lab and Bench",
            Self::Analyze => "Analyze",
            Self::Library => "Library and Case Files",
            Self::Settings => "Settings",
        }
    }

    /// Concise goal summary for the workspace.
    pub const fn summary(self) -> &'static str {
        match self {
            Self::Play => "Guided challenges, escape missions, orbital courier, and story modes.",
            Self::Bench => "Interactive blowdown bench, valve designer, nozzles, and constants.",
            Self::Analyze => {
                "Inference, sensitivity, field solvers, acoustics, forensic WAV, and batching."
            }
            Self::Library => {
                "Replays, certified archives, enclosure modes, worksheets, and reports."
            }
            Self::Settings => "Themes, depth, humor, display units, self-check, and shell tooling.",
        }
    }
}

/// One CLI command entry mapped into the five-workspace task taxonomy.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CatalogEntry {
    /// Root CLI subcommand name matching `internal/cli/parity.tsv`.
    pub command: &'static str,
    /// Owning workspace.
    pub workspace: WorkspaceId,
    /// Short task verb phrase.
    pub task: &'static str,
    /// Concise scientific/product description.
    pub purpose: &'static str,
    /// Copyable standalone CLI example.
    pub cli_example: &'static str,
    /// Corresponding desktop workspace/view location.
    pub desktop_location: &'static str,
}

/// Optional user-profile starting preset affecting ONLY presentation defaults.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UserPresetSpec {
    /// Machine preset token.
    pub id: &'static str,
    /// Human-readable label.
    pub label: &'static str,
    /// Starting workspace.
    pub workspace: WorkspaceId,
    /// Recommended desktop sub-view hint.
    pub view_hint: &'static str,
    /// Initial progressive-disclosure depth (`explorer`, `lab`, `research`).
    pub depth: &'static str,
    /// Explicit humor preference, or `None` to leave existing setting untouched.
    pub humor: Option<bool>,
    /// Initial display unit preference (`si` or `preserved`).
    pub units: &'static str,
    /// Always true: presets never override high contrast, large text, or reduced motion.
    pub preserves_accessibility: bool,
}

/// Display-only unit convention for CLI/TUI/Desktop labels (solvers/JSON/exports remain SI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DisplayUnits {
    /// Standard International units (mL, mm^2, Pa gauge, mg/s).
    #[default]
    Si,
    /// Explicitly labeled US customary display units (fl oz, in^2, psi gauge).
    Imperial,
}

impl DisplayUnits {
    /// Parse `"si"` or `"imperial"`.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "si" => Some(Self::Si),
            "imperial" | "us" => Some(Self::Imperial),
            _ => None,
        }
    }

    /// Stable machine token.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Si => "si",
            Self::Imperial => "imperial",
        }
    }
}

/// Convert display-only bench quantities from canonical SI `(volume_ml, area_mm2, pressure_pa_gauge)`
/// using `fart_core::quantities::convert_quantity` exact NIST rational definitions.
/// Never feed the returned values back into physics solvers or exported CSV/JSON files.
pub fn format_bench_inputs_for_display(
    volume_ml: f64,
    area_mm2: f64,
    cd: f64,
    overpressure_pa: f64,
    units: DisplayUnits,
) -> Result<(String, String, String, String), String> {
    match units {
        DisplayUnits::Si => Ok((
            format!("{volume_ml:.0} mL"),
            format!("{area_mm2:.2} mm2"),
            format!("{cd:.2} Cd"),
            format!("{overpressure_pa:.0} Pa (gauge)"),
        )),
        DisplayUnits::Imperial => {
            let vol_fl_oz =
                convert_quantity(volume_ml, None, None, "mL", "fl_oz", None, None)?.output_value;
            let area_in2 =
                convert_quantity(area_mm2, None, None, "mm2", "in2", None, None)?.output_value;
            let press_psi_g =
                convert_quantity(overpressure_pa, None, None, "Pa_g", "psi_g", None, None)?
                    .output_value;
            Ok((
                format!("{vol_fl_oz:.2} fl oz"),
                format!("{area_in2:.5} in2"),
                format!("{cd:.2} Cd"),
                format!("{press_psi_g:.3} psi (gauge)"),
            ))
        }
    }
}

const CATALOG_ENTRIES: &[CatalogEntry] = &[
    // --- Play and Missions ---
    CatalogEntry {
        command: "mission",
        workspace: WorkspaceId::Play,
        task: "Flagship & What-If orbital missions",
        purpose: "Run Escape-Earth stages, containment, 15kt, and planet-binding missions.",
        cli_example: "fart mission escape-earth",
        desktop_location: "Play and Missions -> Flight & Missions",
    },
    CatalogEntry {
        command: "dock",
        workspace: WorkspaceId::Play,
        task: "Pier 9 guided case",
        purpose: "Step through the optical docking signal mystery (CLI / spectator).",
        cli_example: "fart dock --spectator",
        desktop_location: "Play and Missions -> Pier 9",
    },
    CatalogEntry {
        command: "quickplay",
        workspace: WorkspaceId::Play,
        task: "Synthetic walk quickplay",
        purpose: "Run deterministic synthetic walk presets 1 through 5.",
        cli_example: "fart quickplay 3",
        desktop_location: "Play and Missions -> Missions",
    },
    CatalogEntry {
        command: "broadcast",
        workspace: WorkspaceId::Play,
        task: "Seeded story broadcasts",
        purpose: "Generate seeded .fartshow episodes across supported locales.",
        cli_example: "fart broadcast --seed 1001 --locale en --format json",
        desktop_location: "Library and Case Files -> Enclosure Modes",
    },
    CatalogEntry {
        command: "chill",
        workspace: WorkspaceId::Play,
        task: "Scoreless offline stream",
        purpose: "Stream calm scoreless world encounters with comfort flags.",
        cli_example: "fart chill --seed 4004 --count 3",
        desktop_location: "Library and Case Files -> Enclosure Modes",
    },
    CatalogEntry {
        command: "freestyle",
        workspace: WorkspaceId::Play,
        task: "Parameter sweeps & challenges",
        purpose: "Sweep overpressure, opening area, or Cd on Everyday/Wind-Tunnel tasks.",
        cli_example: "fart freestyle --challenge wind-tunnel --format json",
        desktop_location: "Play and Missions -> Missions",
    },
    CatalogEntry {
        command: "symphony",
        workspace: WorkspaceId::Play,
        task: "Procedural music scores & ident",
        purpose: "Synthesize pressure-standard.v1 idents and algorithmic Symphony scores.",
        cli_example: "fart symphony ident --format json",
        desktop_location: "Lab and Bench -> Sounds",
    },
    CatalogEntry {
        command: "radio",
        workspace: WorkspaceId::Play,
        task: "Offline procedural radio",
        purpose: "Tune deterministic offline procedural radio stations.",
        cli_example: "fart radio list",
        desktop_location: "Command Palette -> radio",
    },
    // --- Lab and Bench ---
    CatalogEntry {
        command: "bench",
        workspace: WorkspaceId::Bench,
        task: "Custom discharge bench & valve designer",
        purpose: "Solve custom inputs, two-mass valves, bellows, spectra, and worksheets.",
        cli_example: "fart bench 100 1 0.8 930",
        desktop_location: "Lab and Bench -> Discharge",
    },
    CatalogEntry {
        command: "quick",
        workspace: WorkspaceId::Bench,
        task: "Reference Pfft & procedural acoustics",
        purpose: "Run ref:rp1:v1 acoustics, two-way FSI valve audio, and planetary reverb.",
        cli_example: "fart quick --preset reference --format json",
        desktop_location: "Lab and Bench -> Sounds",
    },
    CatalogEntry {
        command: "universe",
        workspace: WorkspaceId::Bench,
        task: "Multiverse fundamental constants",
        purpose: "Evaluate custom c, k_B, h, G, N_A, soundboard presets, and world voices.",
        cli_example: "fart universe eval earth-standard",
        desktop_location: "Lab and Bench -> Constants",
    },
    CatalogEntry {
        command: "propulsion",
        workspace: WorkspaceId::Bench,
        task: "Nozzles, shocks, ascent & transfers",
        purpose: "Solve De Laval nozzles, normal shocks, real-gas EOS, ascent, and Lambert arcs.",
        cli_example: "fart propulsion nozzle earth-bench-de-laval",
        desktop_location: "Lab and Bench -> Nozzle",
    },
    CatalogEntry {
        command: "profile",
        workspace: WorkspaceId::Bench,
        task: "World & character profiles",
        purpose: "Evaluate world atmospheres, mystery/duet handoffs, and reference equations.",
        cli_example: "fart profile worlds",
        desktop_location: "Lab and Bench -> Constants",
    },
    CatalogEntry {
        command: "vent",
        workspace: WorkspaceId::Bench,
        task: "Reciprocal volume/area scaling",
        purpose: "Compare paired tank-volume and orifice-area changes at fixed release clock.",
        cli_example: "fart vent --ratio 2",
        desktop_location: "Lab and Bench -> Discharge",
    },
    CatalogEntry {
        command: "expand",
        workspace: WorkspaceId::Bench,
        task: "Multiphase, rarefied & gravity packs",
        purpose: "Run bubble, chemistry, rarefied slip/Clausing, strong-gravity, and cosmic packs.",
        cli_example: "fart expand pack rarefied --kn 0.03",
        desktop_location: "Lab and Bench -> Constants",
    },
    CatalogEntry {
        command: "walk",
        workspace: WorkspaceId::Bench,
        task: "Coupled blowdown integration",
        purpose: "Simulate or adaptively refine coupled reservoir-restriction blowdown.",
        cli_example: "fart walk simulate testdata/walk/ordinary-low-pressure.json",
        desktop_location: "Lab and Bench -> Discharge",
    },
    CatalogEntry {
        command: "reservoir",
        workspace: WorkspaceId::Bench,
        task: "Rigid mixture reservoir endpoint",
        purpose: "Predict an explicit analytical SI ideal-mixture thermodynamic endpoint.",
        cli_example: "fart reservoir predict testdata/reservoir/synthetic-mixture-adiabatic.json",
        desktop_location: "Command Palette -> reservoir",
    },
    CatalogEntry {
        command: "restriction",
        workspace: WorkspaceId::Bench,
        task: "Orifice flow & area history",
        purpose: "Predict subsonic/choked restriction flow or integrate prescribed area history.",
        cli_example: "fart restriction predict testdata/restriction/gamma15-choked.json",
        desktop_location: "Command Palette -> restriction",
    },
    CatalogEntry {
        command: "reference",
        workspace: WorkspaceId::Bench,
        task: "Reference Pfft (ref:rp1:v1) chain",
        purpose: "Inspect the biology-neutral ref:rp1:v1 definition and SI traceability chain.",
        cli_example: "fart reference inspect",
        desktop_location: "Lab and Bench -> Discharge",
    },
    CatalogEntry {
        command: "tui",
        workspace: WorkspaceId::Bench,
        task: "2.0 Terminal Lab instrument",
        purpose: "Launch htop-style Terminal Lab panes, live bench comparison, or dock view.",
        cli_example: "fart tui --scene rp1 --width 100 --height 24",
        desktop_location: "Command Palette -> tui",
    },
    // --- Analyze ---
    CatalogEntry {
        command: "calc",
        workspace: WorkspaceId::Analyze,
        task: "Exact rational units, GUM & LM fits",
        purpose: "Convert units safely, propagate correlated uncertainties, find roots, and fit traces.",
        cli_example: "fart calc roots 2.0 --gamma 1.4",
        desktop_location: "Analyze -> Inference & Roots",
    },
    CatalogEntry {
        command: "field",
        workspace: WorkspaceId::Analyze,
        task: "1D/3D FV solvers, Sod & Schlieren",
        purpose: "Run HLLC/Rusanov benchmarks, Gauss quadrature certificates, and Schlieren views.",
        cli_example: "fart field benchmark --name sod-shock-tube --flux hllc",
        desktop_location: "Analyze -> Schlieren & Fields",
    },
    CatalogEntry {
        command: "acoustics",
        workspace: WorkspaceId::Analyze,
        task: "Phased mic arrays, SPL & SOFA HRIR",
        purpose: "Compute ACO-001 beamforming, Mars/world SPL maps, and listener HRTFs.",
        cli_example: "fart acoustics array",
        desktop_location: "Analyze -> Acoustics Lab",
    },
    CatalogEntry {
        command: "forensic",
        workspace: WorkspaceId::Analyze,
        task: "Forensic WAV inference & PPC",
        purpose: "Infer flow parameters, 90% CIs, Bayes factor, and residuals from WAV audio.",
        cli_example: "fart forensic --help",
        desktop_location: "Analyze -> Forensic Audio",
    },
    CatalogEntry {
        command: "batch",
        workspace: WorkspaceId::Analyze,
        task: "Deterministic parallel batch studies",
        purpose: "Evaluate cached parallel physics batches with canonical digest ordering.",
        cli_example: "fart batch --count 64",
        desktop_location: "Analyze -> Batch Engine",
    },
    CatalogEntry {
        command: "data",
        workspace: WorkspaceId::Analyze,
        task: "Time-series, Mars/lunar channels & scale",
        purpose: "Fit uneven harmonic pressure logs, radiometer bins, and streaming worker benchmarks.",
        cli_example: "fart data scale --rows 10000 --partitions 4 --workers 2",
        desktop_location: "Analyze -> Inference",
    },
    CatalogEntry {
        command: "ensemble",
        workspace: WorkspaceId::Analyze,
        task: "7-class ensemble Forecast Desk",
        purpose: "Plan and execute multi-model and parameter-perturbed ensemble studies.",
        cli_example: "fart ensemble run --class parameter --members 4 --format json",
        desktop_location: "Analyze -> Forecast Desk",
    },
    CatalogEntry {
        command: "translate",
        workspace: WorkspaceId::Analyze,
        task: "Pi-group verifier & Pareto council",
        purpose: "Verify dimensionless similarity groups across domains without false equivalence.",
        cli_example: "fart translate --mode council",
        desktop_location: "Analyze -> Inference",
    },
    CatalogEntry {
        command: "surrogate",
        workspace: WorkspaceId::Analyze,
        task: "Bounded ML surrogate & OOD gate",
        purpose: "Inspect the 17-field surrogate model card and 4-state OOD applicability gate.",
        cli_example: "fart surrogate card",
        desktop_location: "Analyze -> Surrogate Card",
    },
    CatalogEntry {
        command: "model",
        workspace: WorkspaceId::Analyze,
        task: "Model registry & NASA-STD-7009B matrix",
        purpose: "List models, compare assumptions, and export the credibility matrix.",
        cli_example: "fart model list",
        desktop_location: "Analyze -> Credibility Matrix",
    },
    CatalogEntry {
        command: "capability",
        workspace: WorkspaceId::Analyze,
        task: "Law-context capability checks",
        purpose: "Inspect declared law-context capabilities without hidden Earth defaults.",
        cli_example: "fart capability inspect earth.continuum.si@v0alpha1",
        desktop_location: "Analyze -> Credibility Matrix",
    },
    CatalogEntry {
        command: "law",
        workspace: WorkspaceId::Analyze,
        task: "Candidate law-context catalog",
        purpose: "List or inspect built-in candidate law contexts and validity axes.",
        cli_example: "fart law list",
        desktop_location: "Analyze -> Law Catalog",
    },
    CatalogEntry {
        command: "scenario",
        workspace: WorkspaceId::Analyze,
        task: "Experimental scenario-probe validator",
        purpose: "Validate a scenario-probe JSON document without triggering realization.",
        cli_example: "fart scenario validate testdata/scenarios/earth-subsonic-probe.json",
        desktop_location: "Analyze -> Scenario Validator",
    },
    // --- Library and Case Files ---
    CatalogEntry {
        command: "catalog",
        workspace: WorkspaceId::Library,
        task: "Browse commands by workspace & task",
        purpose: "List all CLI commands grouped into the five user workspaces cleanly.",
        cli_example: "fart catalog --format text",
        desktop_location: "Command Palette (Ctrl+K / Cmd+K)",
    },
    CatalogEntry {
        command: "archive",
        workspace: WorkspaceId::Library,
        task: "Certified .fart case archives",
        purpose: "Capture, inspect, verify, replay, migrate, or strip PII from .fart archives.",
        cli_example: "fart archive inspect case.fart",
        desktop_location: "Library and Case Files -> Replays",
    },
    CatalogEntry {
        command: "evidence",
        workspace: WorkspaceId::Library,
        task: ".fartevidence verification",
        purpose: "Capture, inspect, verify, replay, or reconstruct walk evidence bundles.",
        cli_example: "fart evidence capture testdata/walk/ordinary-low-pressure.json --output artifacts/ordinary.fartevidence",
        desktop_location: "Library and Case Files -> Replays",
    },
    CatalogEntry {
        command: "play",
        workspace: WorkspaceId::Library,
        task: "Session transcript run & replay",
        purpose: "Execute, verify, or reconstruct budgeted local JSONL session transcripts.",
        cli_example: "fart play run testdata/play/reservoir-session.jsonl",
        desktop_location: "Library and Case Files -> Replays",
    },
    CatalogEntry {
        command: "report",
        workspace: WorkspaceId::Library,
        task: "Reproducible Markdown, LaTeX & SVG reports",
        purpose: "Generate deterministic bench, nozzle, launch, and transfer lab reports.",
        cli_example: "fart report nozzle shock-inside-bell --format md",
        desktop_location: "Library and Case Files -> Reports",
    },
    CatalogEntry {
        command: "artifact",
        workspace: WorkspaceId::Library,
        task: "2D Plumeprints & 3D Fartflakes",
        purpose: "Synthesize verifiable 2D SVG plumeprints and watertight 3D STL/GLB geometries.",
        cli_example: "fart artifact grow --preset reference --format json",
        desktop_location: "Library and Case Files -> Replays",
    },
    CatalogEntry {
        command: "card",
        workspace: WorkspaceId::Library,
        task: "Privacy-linted export SVGs",
        purpose: "Render Witness, Ledger, Boundary, and Postcard SVGs without sensitive leaks.",
        cli_example: "fart card witness --preset reference --format json",
        desktop_location: "Library and Case Files -> Reports",
    },
    CatalogEntry {
        command: "enclosure",
        workspace: WorkspaceId::Library,
        task: "Native desktop enclosure states",
        purpose: "Inspect synchronized native enclosure modes and no-occurrence conformance.",
        cli_example: "fart enclosure inspect --mode reference",
        desktop_location: "Library and Case Files -> Enclosure Modes",
    },
    CatalogEntry {
        command: "assurance",
        workspace: WorkspaceId::Library,
        task: "Engineering invariant registry",
        purpose: "Inspect declared verification invariants, tolerances, and counterexamples.",
        cli_example: "fart assurance list",
        desktop_location: "Library and Case Files -> Enclosure Modes",
    },
    // --- Settings ---
    CatalogEntry {
        command: "doctor",
        workspace: WorkspaceId::Settings,
        task: "Self-diagnosis, depth views & repo checks",
        purpose: "Run offline health checks, Explorer/Lab/Research previews, and repoquality gates.",
        cli_example: "fart doctor",
        desktop_location: "Settings -> Depth & Health",
    },
    CatalogEntry {
        command: "config",
        workspace: WorkspaceId::Settings,
        task: "Config provenance & shell integration",
        purpose: "Show config metadata or generate bash/zsh/fish/powershell completions & manpage.",
        cli_example: "fart config show",
        desktop_location: "Settings -> Tooling",
    },
    CatalogEntry {
        command: "completion",
        workspace: WorkspaceId::Settings,
        task: "Shell tab-completion script",
        purpose: "Print completion definitions matching the shared command catalog.",
        cli_example: "fart completion bash",
        desktop_location: "Settings -> Tooling",
    },
    CatalogEntry {
        command: "update",
        workspace: WorkspaceId::Settings,
        task: "Offline TUF Ed25519 anti-rollback verify",
        purpose: "Verify release bundle signatures and monotonic sequence numbers offline.",
        cli_example: "fart update check",
        desktop_location: "Settings -> Tooling",
    },
    CatalogEntry {
        command: "ask",
        workspace: WorkspaceId::Settings,
        task: "Natural-language dry-run compiler",
        purpose: "Compile prose into typed proposals and SHA-256 receipts without execution.",
        cli_example: "fart ask --dry-run inspect the Reference Pfft",
        desktop_location: "Command Palette (Ctrl+K / Cmd+K)",
    },
    CatalogEntry {
        command: "worker",
        workspace: WorkspaceId::Settings,
        task: "Persistent JSON-lines Rust engine",
        purpose: "Serve bounded cancellable JSON-line evaluations to desktop and scripts.",
        cli_example: "fart worker",
        desktop_location: "Settings -> Engine Bridge",
    },
    CatalogEntry {
        command: "mcp",
        workspace: WorkspaceId::Settings,
        task: "MCP 2026-07-28 stdio adapter",
        purpose: "Expose canonical Lab tools and resources over Model Context Protocol stdio.",
        cli_example: "fart mcp describe",
        desktop_location: "Settings -> Agent Adapters",
    },
    CatalogEntry {
        command: "a2a",
        workspace: WorkspaceId::Settings,
        task: "A2A 1.0 Agent Card & tasks",
        purpose: "Inspect the A2A agent card or invoke read-only spectator task methods.",
        cli_example: "fart a2a card",
        desktop_location: "Settings -> Agent Adapters",
    },
    CatalogEntry {
        command: "version",
        workspace: WorkspaceId::Settings,
        task: "Print CLI release version",
        purpose: "Report build version tag and source commit identifier.",
        cli_example: "fart version",
        desktop_location: "Settings -> Tooling",
    },
    CatalogEntry {
        command: "help",
        workspace: WorkspaceId::Settings,
        task: "Show command help topics",
        purpose: "Read command usage and bounds without opening input files.",
        cli_example: "fart help",
        desktop_location: "Command Palette / Shortcut List (?)",
    },
];

const USER_PRESETS: &[UserPresetSpec] = &[
    UserPresetSpec {
        id: "player",
        label: "Curious Player",
        workspace: WorkspaceId::Play,
        view_hint: "Missions & Flight",
        depth: "explorer",
        humor: Some(true),
        units: "si",
        preserves_accessibility: true,
    },
    UserPresetSpec {
        id: "student",
        label: "Student",
        workspace: WorkspaceId::Bench,
        view_hint: "Discharge Bench & Response Map",
        depth: "lab",
        humor: Some(true),
        units: "si",
        preserves_accessibility: true,
    },
    UserPresetSpec {
        id: "biologist",
        label: "Biologist / Clinician",
        workspace: WorkspaceId::Bench,
        view_hint: "Designer & Forensic Audio",
        depth: "research",
        humor: Some(false),
        units: "si",
        preserves_accessibility: true,
    },
    UserPresetSpec {
        id: "propulsion",
        label: "Propulsion Engineer",
        workspace: WorkspaceId::Bench,
        view_hint: "De Laval Nozzle & Live Solve",
        depth: "research",
        humor: Some(false),
        units: "si",
        preserves_accessibility: true,
    },
    UserPresetSpec {
        id: "educator",
        label: "Educator / Presenter",
        workspace: WorkspaceId::Play,
        view_hint: "Play and Missions",
        depth: "lab",
        humor: Some(false),
        units: "si",
        preserves_accessibility: true,
    },
    UserPresetSpec {
        id: "researcher",
        label: "Researcher",
        workspace: WorkspaceId::Analyze,
        view_hint: "Inference, Credibility & Sample Table",
        depth: "research",
        humor: Some(false),
        units: "si",
        preserves_accessibility: true,
    },
    UserPresetSpec {
        id: "accessible",
        label: "Accessible Default (preserves AT prefs)",
        workspace: WorkspaceId::Bench,
        view_hint: "Lab and Bench",
        depth: "lab",
        humor: None,
        units: "si",
        preserves_accessibility: true,
    },
];

/// Return all registered CLI catalog entries mapped into the 5 workspaces.
pub fn entries() -> &'static [CatalogEntry] {
    CATALOG_ENTRIES
}

/// Return all optional presentation presets (change workspace, depth, humor, units only).
pub fn user_presets() -> &'static [UserPresetSpec] {
    USER_PRESETS
}

/// Find a user preset case-insensitively by `id`.
pub fn find_user_preset(id: &str) -> Option<&'static UserPresetSpec> {
    let key = id.trim().to_ascii_lowercase();
    USER_PRESETS
        .iter()
        .find(|p| p.id == key || (key == "lab-pro" && p.id == "biologist"))
}

fn filtered_entries(filter: Option<WorkspaceId>) -> Vec<&'static CatalogEntry> {
    CATALOG_ENTRIES
        .iter()
        .filter(|e| filter.is_none_or(|w| e.workspace == w))
        .collect()
}

/// Render human-readable grouped command catalog text.
pub fn catalog_text(filter: Option<WorkspaceId>) -> String {
    let mut out = String::from(
        "F.A.R.T. Lab Command Catalog (by user workspace; presentation never alters physics)\n\n",
    );
    let workspaces: Vec<WorkspaceId> = match filter {
        Some(w) => vec![w],
        None => WorkspaceId::ALL.to_vec(),
    };
    for ws in workspaces {
        let _ = writeln!(out, "{} [{}]", ws.title(), ws.as_str());
        let _ = writeln!(out, "  {}", ws.summary());
        for entry in CATALOG_ENTRIES.iter().filter(|e| e.workspace == ws) {
            let _ = writeln!(
                out,
                "  {:<13} {:<36} {}  (Desktop: {})",
                entry.command, entry.task, entry.cli_example, entry.desktop_location
            );
        }
        out.push('\n');
    }
    if filter.is_none() {
        out.push_str("Optional User Presets (workspace, depth, humor, display units only):\n");
        for p in USER_PRESETS {
            let humor_txt = match p.humor {
                Some(true) => "on",
                Some(false) => "off",
                None => "unchanged",
            };
            let _ = writeln!(
                out,
                "  {:<11} workspace={:<8} depth={:<8} humor={:<9} units={} (preserves accessibility={})",
                p.id,
                p.workspace.as_str(),
                p.depth,
                humor_txt,
                p.units,
                p.preserves_accessibility
            );
        }
        out.push('\n');
    }
    out.push_str("Note: All 52 commands work from the start; progressive depth filters presentation density only.\n");
    out
}

/// Render linear append-only screen-reader text (zero ASCII boxes or cursor escapes).
pub fn catalog_screen_reader(filter: Option<WorkspaceId>) -> String {
    let mut out = String::from("Command Catalog Screen-Reader View\n");
    let workspaces: Vec<WorkspaceId> = match filter {
        Some(w) => vec![w],
        None => WorkspaceId::ALL.to_vec(),
    };
    for ws in workspaces {
        let _ = writeln!(
            out,
            "Workspace: {} ({}). {}",
            ws.title(),
            ws.as_str(),
            ws.summary()
        );
        for entry in CATALOG_ENTRIES.iter().filter(|e| e.workspace == ws) {
            let _ = writeln!(
                out,
                "Command {}. Task: {}. Purpose: {}. Example: {}. Desktop location: {}.",
                entry.command, entry.task, entry.purpose, entry.cli_example, entry.desktop_location
            );
        }
    }
    if filter.is_none() {
        for p in USER_PRESETS {
            let _ = writeln!(
                out,
                "Preset {} ({}): workspace {}, depth {}, display units {}, preserves accessibility settings.",
                p.id,
                p.label,
                p.workspace.as_str(),
                p.depth,
                p.units
            );
        }
    }
    out
}

/// Render machine-readable JSON (`fart.catalog/v1`) listing workspaces, commands, and presets.
pub fn catalog_json(filter: Option<WorkspaceId>) -> String {
    let workspaces: Vec<Value> = WorkspaceId::ALL
        .iter()
        .filter(|&&w| filter.is_none_or(|f| w == f))
        .map(|w| {
            json!({
                "id": w.as_str(),
                "title": w.title(),
                "summary": w.summary()
            })
        })
        .collect();
    let commands: Vec<Value> = filtered_entries(filter)
        .into_iter()
        .map(|e| {
            json!({
                "command": e.command,
                "workspace": e.workspace.as_str(),
                "workspace_title": e.workspace.title(),
                "task": e.task,
                "purpose": e.purpose,
                "cli_example": e.cli_example,
                "desktop_location": e.desktop_location
            })
        })
        .collect();
    let presets: Vec<Value> = USER_PRESETS
        .iter()
        .map(|p| {
            json!({
                "id": p.id,
                "label": p.label,
                "workspace": p.workspace.as_str(),
                "view_hint": p.view_hint,
                "depth": p.depth,
                "humor": p.humor,
                "units": p.units,
                "preserves_accessibility": p.preserves_accessibility
            })
        })
        .collect();
    json!({
        "schema": CATALOG_SCHEMA,
        "workspace_filter": filter.map(WorkspaceId::as_str),
        "workspace_count": workspaces.len(),
        "command_count": commands.len(),
        "workspaces": workspaces,
        "commands": commands,
        "presets": presets,
        "invariance_note": "Switching workspace, preset, depth, humor, or display units never alters solver results, digests, CSV samples, or JSON schemas."
    })
    .to_string()
}
