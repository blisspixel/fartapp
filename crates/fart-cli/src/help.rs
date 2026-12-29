use std::ffi::OsString;

pub(super) const ROOT: &str = concat!(
    "F.A.R.T. Lab native Rust CLI (v",
    env!("CARGO_PKG_VERSION"),
    ")\n\n\
Usage:\n\
  fart <command> [options]\n\
  fart <intensity>\n\
  fart help [command]\n",
    "
Core physics & metrology:
  reservoir    Predict an explicit analytical SI endpoint.
  restriction  Predict flow or integrate a prescribed area history.
  walk         Simulate or refine coupled reservoir-restriction blowdown.
  reference    Inspect the biology-neutral Reference Pfft (ref:rp1:v1).
  field        Run verified 1D/axisymmetric/3D/MPI FV & quadrature certs.
  surrogate    Query the bounded ML surrogate (17-field card + OOD gate).
  model        List, inspect, or compare versioned models in the registry.
  capability   Inspect law-context capabilities without Earth defaults.
  law          List or inspect built-in candidate law contexts & axes.
  scenario     Validate a bounded scenario-probe document without realization.
  assurance    Inspect declared engineering invariants from the registry.
  expand       Run multiphase, chemistry, extreme-regime, G5 & Apocalypse.

Play, worlds, sound & artifacts:
  dock         Investigate the missing docking signal.
  bench        Solve a custom puff with traces, spectrum and recoil.
  calc         Exact rational units, GUM propagation, roots, intervals & fit.
  universe     Multiverse fundamental constants (c, k_B, h, G, N_A) & soundboard.
  propulsion   De Laval nozzles, normal shocks, real-gas Z & Hohmann transfers.
  mission      Flagship Escape-Earth & What-If orbital/energy/containment series.
  acoustics    Virtual phased mic arrays (ACO-001), SPL maps, Mars CO2 & HRTF.
  forensic     Forensic Audio Lab parameter & uncertainty inference from WAV.
  batch        Deterministic parallel physics batch solver & study replayer.
  profile      World/character profiles, 3-depth view, mystery, duet & equations.
  data         Offline field time-series, planetary channels, scale & worker bench.
  vent         Compare controlled changes to tank volume and opening.
  quick        Run ordinary ref:rp1:v1 acoustics, procedural audio, & presets.
  quickplay    Run a synthetic walk preset (1-5) with deterministic account.
  broadcast    Generate seeded .fartshow episodes across 7 locale packs.
  chill        Stream calm, scoreless offline Lab worlds.
  freestyle    Sweep parameters or run Everyday & Wind Tunnel challenges.
  ensemble     Plan or run 7-class ensembles and the Forecast Desk.
  translate    Run semantic Pi-group checks & Pareto Interpretation Council.
  symphony     Synthesize pressure-standard.v1 ident and Symphony scores.
  radio        Tune 100% offline deterministic procedural radio stations.
  artifact     Generate 2D Plumeprints and 3D watertight Fartflakes.
  card         Export privacy-linted Witness/Ledger/Boundary/Postcard SVGs.
  report       Generate reproducible Markdown, LaTeX, and Cividis SVG reports.

Sessions, archives, agents & surfaces:
  play         Run, replay, or reconstruct a bounded local experiment.
  evidence     Capture, inspect, verify, replay, or reconstruct .fartevidence.
  archive      Capture, inspect, verify, replay, migrate, or export .fart.
  ask          Compile prose into a dry-run proposal and receipt.
  catalog      List every command grouped by workspace & user task.
  worker       Run the persistent bounded JSON-lines local Rust worker.
  mcp          Expose the MCP 2026-07-28 stdio JSON-RPC adapter.
  a2a          Inspect the A2A 1.0 Agent Card, tasks, & spectator view.
  tui          Launch the 2.0 htop-style Terminal Lab (fart-tui).
  enclosure    Inspect or automate the 3.0 Native Enclosure (fart-gdext).
  doctor       Run offline Lab self-diagnosis & Explorer/Lab/Research views.
  config       Show config or generate shell completions & ROFF manpage.
  completion   Print shell completions (bash, zsh, fish, powershell).
  update       Run offline TUF anti-rollback update verification.
  version      Print the release tag and commit.
  help         Show command help without reading inputs.

Start here:
  fart 3
  fart catalog
  fart quick --preset reference
  fart tui --scene rp1 --width 100 --height 24
  fart doctor
  fart help <command>

The permanent toy accepts an integer from 1 to 5.
No empirical biological validation is claimed.
"
);

pub(super) const RESERVOIR: &str = "\
Reservoir predict

Usage:
  fart reservoir predict <request.json|-> [--format text|json]

Predict one rigid ideal-mixture reservoir endpoint from explicit SI inputs.
Use - for stdin. Text is the default; JSON retains full numeric precision.

Example:
  fart reservoir predict testdata/reservoir/synthetic-mixture-adiabatic.json

Limits:
  65,536 input bytes. Duplicate, unknown, and null JSON members are refused.
  Model, units, components, closure, and withdrawal fraction are explicit.
  No elapsed time, case commitment, certificate, or empirical validation.

Exit status:
  0  Prediction completed.
  1  Usage, input, model, or output failure.
     A refused JSON request still emits its structured report.
";

pub(super) const RESTRICTION: &str = "\
Restriction

Usage:
  fart restriction predict <request.json|-> [--format text|json]
  fart restriction history <request.json|-> [--format text|json]

Commands:
  predict  Evaluate a quasi-steady isentropic converging restriction.
  history  Integrate prescribed area samples at a frozen stagnation state.

Use - for stdin. Inputs use explicit SI quantities and model references.
Both operations describe a narrow ideal-gas model without empirical validation.
";

pub(super) const RESTRICTION_PREDICT: &str = "\
Restriction predict

Usage:
  fart restriction predict <request.json|-> [--format text|json]

Predict subsonic, choked, or closed flow from explicit SI stagnation, back
pressure, discharge coefficient, and prescribed or compliant area inputs.
Use - for stdin. Text is the default; JSON retains full numeric precision.

Example:
  fart restriction predict testdata/restriction/gamma15-choked.json

Limits:
  65,536 input bytes. Duplicate, unknown, and null JSON members are refused.
  No reservoir depletion, elapsed time, empirical calibration, or certificate.

Exit status:
  0  Prediction completed, including supported no-flow states.
  1  Usage, input, model, or output failure; JSON retains structured refusals.
";

pub(super) const RESTRICTION_HISTORY: &str = "\
Restriction history

Usage:
  fart restriction history <request.json|-> [--format text|json]

Integrate 1 to 256 prescribed area samples with strictly increasing times.
Stagnation, back pressure, and discharge coefficient stay explicitly fixed.
Use - for stdin. Text is the default; JSON retains all samples and claims.

Example:
  fart restriction history testdata/restriction/gamma15-choked-history.json

Limits:
  65,536 input bytes. Duplicate, unknown, and null JSON members are refused.
  Totals use trapezoidal integration of the supplied sample values.
  A single sample has zero elapsed duration and zero integrated totals.
  No coupled blowdown, hidden time steps, empirical validation, or certificate.

Exit status:
  0  Prescribed history completed.
  1  Usage, input, model, or output failure; JSON retains structured refusals.
";

pub(super) const PLAY: &str = "\
Local reservoir play

Usage:
  fart play run <commands.jsonl|-> [--format text|jsonl|transcript]
  fart play replay <transcript.json|-> [--format text|json]
  fart play reconstruct <transcript.json|-> [--format text|json]

Commands:
  run          Start, predict, observe, and explicitly finish one local session.
  replay       Verify and project retained evidence without running the solver.
  reconstruct  Recompute every retained attempt and compare exact values.

Help:
  fart help play run
  fart help play replay
  fart help play reconstruct
";

pub(super) const PLAY_RUN: &str = "\
Play run

Usage:
  fart play run <commands.jsonl|-> [--format text|jsonl|transcript]

Read one strict JSON command per LF-terminated line; CRLF is also accepted.
Use - for stdin. The final line may end at EOF. Blank lines are invalid commands.

Formats:
  text        Readable replies and an explicit end-of-input summary (default).
  jsonl       One reply per command, then one summary with retained transcript.
  transcript  Only the exact retained transcript at EOF, for play replay.

Example:
  fart play run testdata/play/reservoir-session.jsonl
  fart play run testdata/play/reservoir-session.jsonl --format transcript

Limits:
  64 KiB per command, 1 MiB total input, 128 commands, 16 MiB total output.
  Start declares at most 16 prediction attempts. Reads and exact retries
  cost no attempts. Every prediction uses the original authored baseline.

Exit status:
  0  Input delivered with no rejected commands and an explicit finish.
  1  Rejected command, incomplete session, usage, transport, or output failure.
     A costed model refusal is retained evidence, not a transport rejection.
     EOF never invents a finish. An unfinished transcript can still be retained.
";

pub(super) const PLAY_REPLAY: &str = "\
Play replay

Usage:
  fart play replay <transcript.json|-> [--format text|json]

Verify the retained structure and digest chain, then project its account.
This does not rerun predictions, restore live authority, or prove authorship.
Use - for stdin. Input is limited to 8 MiB; text is the default.

Example:
  fart play replay artifacts/session.json

Create that input by redirecting play run --format transcript to a file.
A replay accepts a transcript object, not the mixed reply/summary JSONL stream.

Exit status:
  0  Retained integrity verified, including honestly unfinished sessions.
  1  Usage, input, integrity, or output failure.
";

pub(super) const PLAY_RECONSTRUCT: &str = "\
Play reconstruct

Usage:
  fart play reconstruct <transcript.json|-> [--format text|json]

Verify the entire retained chain, freshly admit its baseline, and recompute
every costed prediction attempt, including model refusals. The exact canonical
comparison covers all reports and receipts using the current implementation.
Use - for stdin. Input is limited to 8 MiB; output to 16 MiB. Text is the default.

Example:
  fart play reconstruct artifacts/session.json --format json

Create that input by redirecting play run --format transcript to a file.
JSON retains the original summary and all fresh evidence for investigation.
The original is never modified; this does not restore a live session.
Agreement is not empirical validation, authentication, or a promise of
identical floating-point results across platforms or implementations.

Exit status:
  0  Exact current-implementation match, including unfinished sessions.
  1  Mismatch, refused admission, usage, input, integrity, or output failure.
";

pub(super) const WALK: &str = "\
Coupled blowdown (native Rust)

Usage:
  fart walk simulate <case.json|-> [--format text|json|jsonl|csv]
  fart walk refine <case.json|-> [--relative-tolerance <n>]
                   [--absolute-time-tolerance <n>] [--max-evaluations <n>]
                   [--format text|json|jsonl|csv]

Simulates or adaptively refines coupled reservoir-restriction blowdown with
fixed-time inversion and complete dry-flow similarity groups.
";

pub(super) const REFERENCE: &str = "\
Reference Pfft (ref:rp1:v1)

Usage:
  fart reference inspect [--format text|json]

Inspects the biology-neutral ref:rp1:v1 definition event and exact SI
defining-constant coordinate chain.
";

pub(super) const ASK: &str = "\
Offline natural-language proposal compiler

Usage:
  fart ask --dry-run <prompt...>

Produces a typed proposal, assumptions, ambiguities, source-span mappings, and
a SHA-256 interpretation receipt without mutating a session or running a solver.
";

pub(super) const MODEL: &str = "\
Versioned model registry & NASA-STD-7009B credibility self-assessment

Usage:
  fart model list
  fart model inspect <model-id>
  fart model compare <model-a> <model-b>
  fart model credibility [--model <id>] [--format json|csv|text]
";

pub(super) const CAPABILITY: &str = "\
Unified capability service

Usage:
  fart capability inspect <id@version>
";

pub(super) const ARCHIVE: &str = "\
Certified .fart case archive (fart.archive/v1)

Usage:
  fart archive capture <case.json|-> --output <out.fart>
                       [--policy witness-only|full-reconstruction] [--force]
  fart archive inspect <file.fart|->
  fart archive verify <file.fart|->
  fart archive replay <file.fart|->
  fart archive migrate <legacy.fartevidence|-> --output <out.fart>
  fart archive export <in.fart|-> --output <privacy-safe.fart>
";

pub(super) const QUICK: &str = "\
Quick Reference Pfft and procedural acoustics (ref:rp1:v1)

Usage:
  fart quick [--preset reference|big-butt|small-butt|squeaker|whoopee|
                       trombone|bubble-tuba|rocket-pfft|stealth-poot|1..5]
             [--mode physical|diagnostic] [--sample-rate hz]
             [--gas flatus-mixture|flatus-dry|suarez|dry-air|air|...] [--rh 0..1]
             [--film-um UM] [--film-viscosity PA_S]
             [--fletcher outward|inward|sideways] [--collapsible] [--legacy-sine]
             [--distance m] [--room anechoic|tiled-bathroom|concert-hall|
                                    quiet-library|outdoor-field|mars-canyon]
             [--flyby m_s] [--azimuth-deg -90..90] [--stereo]
             [--wav out.wav] [--force] [--no-joke] [--vacuum] [--format text|json]

Runs an ordinary pfft over ref:rp1:v1 with transparent comic preset patches,
independent physics checks, coupled two-way FSI two-mass valve acoustics
(with opt-in --legacy-sine, humid flatus mixture, and thin-film mucus options),
optional 3D room reverb / Doppler / binaural stereo, and read-only humor cues.
No ITU-T H.872 ear exposure claim.
";

pub(super) const BROADCAST: &str = "\
Seeded world broadcast and .fartshow archives

Usage:
  fart broadcast [--seed <hex|u64>] [--enactment <n>]
                 [--locale en|fr|ar|ja|ko|pseudo-bidi|pseudo-expand]
                 [--output <ep.fartshow>] [--force] [--format text|json]
";

pub(super) const CHILL: &str = "\
Scoreless offline Chill Lab stream

Usage:
  fart chill [--seed <hex|u64>] [--count 1..32] [--locale code]
             [--format text|json]
";

pub(super) const FREESTYLE: &str = "\
Freestyle parameter sweeps and challenges

Usage:
  fart freestyle [--sweep overpressure|area|cd |
                  --challenge everyday|wind-tunnel]
                 [--steps 2..16] [--format text|json]
";

pub(super) const ENSEMBLE: &str = "\
Typed 7-class ensembles and Forecast Desk

Usage:
  fart ensemble <plan|run|inspect> [--class <class>] [--members 2..32]
                [--seed <hex|u64>] [--disjoint] [--format text|json]

Classes: initial-condition, parameter, stochastic-closure, numerical,
         structural, learned, multi-model.
";

pub(super) const TRANSLATE: &str = "\
Semantic Pi-group verifier and Pareto interpretation council

Usage:
  fart translate [--mode strict|pareto|council]
";

pub(super) const SYMPHONY: &str = "\
Sound ident (pressure-standard.v1) and Symphony scores

Usage:
  fart symphony ident [--sample-rate hz] [--wav out.wav] [--force]
                      [--format text|json]
  fart symphony score [--mode evidence|concert|split] [--piece etude|canon|fugue]
                      [--tuning hz] [--sample-rate hz] [--wav out.wav]
                      [--force] [--format text|json]
";

pub(super) const RADIO: &str = "\
Offline deterministic procedural radio stations (zero external APIs)

Usage:
  fart radio list
  fart radio tune [--station drift|night-side|local-medium] [--seed <u64|hex>]
";

pub(super) const MCP: &str = "\
MCP 2026-07-28 stdio JSON-RPC adapter

Usage:
  fart mcp describe
  fart mcp stdio
";

pub(super) const A2A: &str = "\
A2A 1.0 Agent Card, tasks, and read-only spectator adapter

Usage:
  fart a2a card
  fart a2a task [--method tasks/send|tasks/sendSubscribe|tasks/cancel|spectator]
                [--challenge G0|G1|G2|G3|G4|c-sharp-correspondence]
                [--overpressure pa]
";

pub(super) const ARTIFACT: &str = "\
Plumeprint 2D and clean-room 3D manifold Fartflake artifacts

Usage:
  fart artifact plumeprint [--preset name] [--format text|json|svg]
                           [--output path] [--force]
  fart artifact grow [--preset name] [--flat] [--format json|svg|stl|glb]
                     [--output path] [--force]
  fart artifact verify [--preset name] [--flat] [--format json|svg|stl|glb]
  fart artifact compare [--preset a] [--other b]
";

pub(super) const CARD: &str = "\
Privacy-linted local export cards (Witness, Ledger, Boundary, Postcard)

Usage:
  fart card <witness|ledger|boundary|postcard> [--preset name]
            [--format text|json|svg] [--output path] [--force]
";

pub(super) const FIELD: &str = "\
Verified conservative finite-volume field solver and quadrature certificates

Usage:
  fart field benchmark [--name sod-shock-tube|uniform-advection|acoustic-wave|
                        manufactured-solution|axisymmetric-puff]
                       [--flux hllc|rusanov]
  fart field certify [--rho 15] [--points 7]
  fart field abi
  fart field 3d [--dims nx,ny,nz] [--steps 4]
  fart field mpi [--nx 16] [--ranks 4] [--steps 6]  (in-process domain decomposition)
  fart field schlieren [--case sod-shock-tube|uniform] [--cells 120] [--flux hllc|rusanov]
                       [--colormap NAME] [--png PATH] [--force] [--ascii]
  fart field replay [--frames 24] [--legacy-sine]
";

pub(super) const SURROGATE: &str = "\
Bounded optional scientific ML surrogate (17-field card + 4-state OOD gate)

Usage:
  fart surrogate card
  fart surrogate predict [--pi 0.95] [--gamma 1.4]
";

pub(super) const DOCTOR: &str = "\
Offline Lab self-diagnosis, depth views, and Rust repository policy checks (#92)

Usage:
  fart doctor
  fart doctor --view explorer|lab|research
  fart doctor --repo-check [--root PATH] [--format text|json]
  fart doctor --rust-coverage <PROFILE.json> [--root PATH] [--aggregate 90] [--package 80]
";

pub(super) const CONFIG: &str = "\
Configuration provenance, shell completions, and ROFF manpage

Usage:
  fart config <show|bash|zsh|fish|powershell|manpage>
";

pub(super) const UPDATE: &str = "\
TUF-structured offline Ed25519 update check and anti-rollback verifier

Usage:
  fart update check
  fart update policy
  fart update verify [--meta <tuf.json|json>] [--pubkey <64-hex>]
  fart update verify --meta <file> --artifact <archive> [--pubkey <64-hex>]
  fart update sign --meta <file> --output <signed.json> --key-env <ENV_VAR> [--force]

Checks Ed25519 signatures against compiled-in pinned release public keys (or
an explicit --pubkey override), role SHA-256 links, monotonic release sequence,
expiry ticks, and archive SHA-256 digest. Unsigned or unpinned-key bundles are
refused (`cryptographic_signatures_verified` is true only on verified runs).
";

pub(super) const TUI: &str = "\
2.0 Terminal Lab htop-style live instrument (fart-tui)

Usage:
  fart tui --dock
  fart tui --live [--ascii] [--screen-reader] [--units si|imperial]
  fart tui --workspaces [--width 20..240] [--ascii] [--screen-reader]
  fart tui [--scene rp1|no-occurrence|chill] [--width 20..240]
           [--height 8..120] [--ascii] [--screen-reader] [--no-joke]
           [--units si|imperial]
";

pub(super) const ENCLOSURE: &str = "\
3.0 Native Reference Enclosure bridge (Godot 4 + fart-gdext)

Usage:
  fart enclosure <inspect|automate> [--automate]
                 [--mode reference|tiled-chamber|no-occurrence|chill|
                  broadcast|freestyle|campaign]
";

pub(super) const EXPAND: &str = "\
Post-3.0 expansion packs (multiphase, rarefied, strong-gravity, extreme regimes, G5, Apocalypse)

Usage:
  fart expand bubble [--radius-mm 2.0]
  fart expand chemistry [--odor-ppm 0.05] [--hazard-ppm 0.0]
  fart expand pack rarefied [--kn 0.03] [--length-over-radius 1.0] [--tpmc]
                            [--seed 42] [--preset mems-micro-orifice|mems-squeeze-film-reed|cryo-he-lhc-beamline]
  fart expand pack strong-gravity [--mass-solar 4.3e6] [--r-over-rs 10.0] [--source-length-m 0.1]
                                  [--local-freq-hz 200.0] [--local-duration-s 0.5]
  fart expand pack stellar --parker [--mass-solar 1.0] [--temp-k 1.5e6] [--mu 0.6]
  fart expand pack <orbital|planetary|plasma-mhd|stellar|relativistic|
                    alternate-dimensional|cosmological> [--scale 1.0]
  fart expand consortium
  fart expand apocalypse <laboratory|planetary|stellar> [--energy-j 1.0]
";

pub(super) const FORENSIC: &str = "\
Forensic Audio Lab (#109): YIN f0 contour, spectral metrics, ABC inference & PPC

Usage:
  fart forensic <FILE.wav> [--format text|json|sr] [--no-joke]
                           [--seed U64] [--candidates 8..96]
                           [--csv PATH] [--json-out PATH] [--force]
";

pub(super) const BATCH: &str = "\
Deterministic parallel batch physics solver (#117)

Usage:
  fart batch [--count N] [--sampler sobol|philox]
             [--observable t99_s|t90_s|elapsed_s|impulse_ns|log_t99_s]
             [--mode physics|full] [--seed U64] [--threads 1..32]
             [--block-size N] [--tolerance REL] [--cache PATH]
             [--output PATH] [--force]
";

pub(super) const CATALOG: &str = "\
Read-only task catalog grouped by the five user workspaces (#110)

Usage:
  fart catalog [--workspace play|bench|analyze|library|settings]
               [--format text|json|sr]

Lists all 52 commands, user presets, and desktop screen equivalents cleanly
without altering physics or reading user state.
";

pub(super) const VERSION: &str = "\
Print the F.A.R.T. Lab native Rust CLI version and build commit

Usage:
  fart version
  fart --version
  fart -V
";

pub(super) fn topic(args: &[OsString]) -> Option<&'static str> {
    let words: Vec<_> = args.iter().map(|arg| arg.to_str()).collect();
    match words.as_slice() {
        [] => Some(ROOT),
        [Some("reservoir")] | [Some("reservoir"), Some("predict")] => Some(RESERVOIR),
        [Some("restriction")] => Some(RESTRICTION),
        [Some("restriction"), Some("predict")] => Some(RESTRICTION_PREDICT),
        [Some("restriction"), Some("history")] => Some(RESTRICTION_HISTORY),
        [Some("walk")] | [Some("walk"), Some("simulate")] | [Some("walk"), Some("refine")] => {
            Some(WALK)
        }
        [Some("reference")] | [Some("reference"), Some("inspect")] => Some(REFERENCE),
        [Some("ask")] => Some(ASK),
        [Some("model")]
        | [Some("model"), Some("list")]
        | [Some("model"), Some("inspect")]
        | [Some("model"), Some("compare")]
        | [Some("model"), Some("credibility")] => Some(MODEL),
        [Some("capability")] | [Some("capability"), Some("inspect")] => Some(CAPABILITY),
        [Some("archive")] | [Some("archive"), _] => Some(ARCHIVE),
        [Some("dock")] => Some(DOCK),
        [Some("bench")] | [Some("bench"), _] => Some(BENCH),
        [Some("profile")] | [Some("profile"), _] => Some(PROFILE),
        [Some("data")] | [Some("data"), _] => Some(DATA),
        [Some("calc")] | [Some("calc"), _] => Some(CALC),
        [Some("universe")] | [Some("universe"), _] => Some(UNIVERSE),
        [Some("propulsion")] | [Some("propulsion"), _] => Some(PROPULSION),
        [Some("mission")] | [Some("mission"), _] => Some(MISSION),
        [Some("acoustics")] | [Some("acoustics"), _] => Some(ACOUSTICS),
        [Some("forensic")] => Some(FORENSIC),
        [Some("batch")] => Some(BATCH),
        [Some("catalog")] => Some(CATALOG),
        [Some("report")] | [Some("report"), _] => Some(REPORT),
        [Some("worker")] => Some(WORKER),
        [Some("law")] | [Some("law"), _] => Some(LAW),
        [Some("scenario")] | [Some("scenario"), _] => Some(SCENARIO),
        [Some("evidence")] | [Some("evidence"), _] => Some(EVIDENCE),
        [Some("assurance")] | [Some("assurance"), _] => Some(ASSURANCE),
        [Some("quickplay")] => Some(QUICKPLAY),
        [Some("completion")] => Some(COMPLETION),
        [Some("vent")] => Some(VENT),
        [Some("quick")] => Some(QUICK),
        [Some("broadcast")] => Some(BROADCAST),
        [Some("chill")] => Some(CHILL),
        [Some("freestyle")] => Some(FREESTYLE),
        [Some("ensemble")] | [Some("ensemble"), _] => Some(ENSEMBLE),
        [Some("translate")] => Some(TRANSLATE),
        [Some("symphony")] | [Some("symphony"), _] => Some(SYMPHONY),
        [Some("radio")] | [Some("radio"), _] => Some(RADIO),
        [Some("mcp")] | [Some("mcp"), _] => Some(MCP),
        [Some("a2a")] | [Some("a2a"), _] => Some(A2A),
        [Some("artifact")] | [Some("artifact"), _] => Some(ARTIFACT),
        [Some("card")] | [Some("card"), _] => Some(CARD),
        [Some("field")] | [Some("field"), _] => Some(FIELD),
        [Some("surrogate")] | [Some("surrogate"), _] => Some(SURROGATE),
        [Some("doctor")] => Some(DOCTOR),
        [Some("config")] | [Some("config"), _] => Some(CONFIG),
        [Some("update")] | [Some("update"), _] => Some(UPDATE),
        [Some("tui")] => Some(TUI),
        [Some("enclosure")] | [Some("enclosure"), _] => Some(ENCLOSURE),
        [Some("expand")] | [Some("expand"), _] => Some(EXPAND),
        [Some("play")] => Some(PLAY),
        [Some("play"), Some("run")] => Some(PLAY_RUN),
        [Some("play"), Some("replay")] => Some(PLAY_REPLAY),
        [Some("play"), Some("reconstruct")] => Some(PLAY_RECONSTRUCT),
        [Some("version")] => Some(VERSION),
        [Some("help")] => Some(ROOT),
        _ => None,
    }
}

pub(super) const VENT: &str = "Usage: fart vent [--ratio 0.5..2] [--json]\nCompare a volume multiplier against its reciprocal opening multiplier.\nDefault time ratio 2. Use 1 as a null control.\n";
pub(super) const DOCK: &str = "Usage: fart dock [--jsonl|--spectator]\nSelect a displayed choice and press Enter. q exits. JSONL uses challenger scope.\nSpectators receive a read-only opening observation.\n";
pub(super) const BENCH: &str = "\
Usage:
  fart bench VOLUME_ML AREA_MM2 CD PRESSURE_PA [--wav PATH] [--force]
  fart bench design [ML MM2 GAUGE_PA MASS_MG STIFFNESS_N_M DAMPING HEIGHT_M]
                    [--gas NAME] [--rh 0..1] [--film-um UM] [--film-viscosity PA_S]
                    [--fletcher outward|inward|sideways] [--legacy-sine] [--wav PATH] [--force]
  fart bench sensitivity [--observable clock-log|clock|onset|spl|flatus-sound-speed]
                         [--samples N] [--seed U64] [--format json|csv]
  fart bench topography [--nx N] [--nt N] [--colormap NAME] [--png PATH] [--force] [--ascii]
  fart bench solve VOL AREA CD PRESSURE T99 [--uncertainty DT]
  fart bench bellows V0_ML VF_ML SQUEEZE_S AREA_MM2 CD GAUGE_PA [options]
  fart bench spectrum VOLUME_ML AREA_MM2 CD PRESSURE_PA | --wav PATH
  fart bench fit [JSON_PATH]                  (four-clock Cholesky/QR/SVD + GUM fit)
  fart bench worksheet [JSON_PATH]            (declarative fart.worksheet/v1 DAG)
  fart bench missions                         (desktop answer key, includes spoilers)
  fart bench stats COLUMN < data.csv          (flat UTF-8 CSV, 1 GiB, 64 KiB/line)

Bellows options:
  --closure isothermal|adiabatic    --trajectory rigid|linear|cosine
  --compliance MM2_PER_KPA          --max-area MM2
  --max-duration S                  --steps 100..50000    --verify

Examples:
  fart bench 100 1 0.8 930 --wav puff.wav
  fart bench design 200 2 930 150 144 0.025 8849 --wav summit.wav
  fart bench solve 150mL auto 0.8 930Pa 79ms --uncertainty 0.5ms
  fart bench bellows 200 100 0.08 1.0 0.8 930 --closure isothermal --trajectory cosine --verify
  fart bench spectrum 100 1 0.8 930
  fart bench worksheet < notebook.json
  fart bench stats gauge_pa < vent.csv

Units for solve: mL/L/m3, mm2/cm2/m2, dimensionless Cd, gauge Pa/kPa, t99 ms/s.
Bench bounds:  50..200 mL, 0.5..2 mm2, Cd 0.6..0.9, 350..4200 Pa.
Design bounds: 50..400 mL, 0.5..2 mm2, 350..2400 Pa, 50..350 mg, 30..150 N/m, 0.015..0.2, 0..9000 m.
Returns JSON.
";

pub(super) const PROFILE: &str = "\
Wave 5 profiles, three-depth workbench, mystery/duet handoff, and equations

Usage:
  fart profile worlds
  fart profile characters
  fart profile eval <world-id|JSON_PATH> [VOLUME_ML AREA_MM2 CD OVERPRESSURE_PA]
  fart profile save <world|character> <id> --output <PATH> [--force]
  fart profile depth <explorer|lab|research> V A CD PA [--pin V2 A2 CD2 PA2] [--sample IDX] [--prediction primary|pinned|tie]
  fart profile mystery V1 A1 CD1 PA1 V2 A2 CD2 PA2 [--sensor clock|flow|both]
  fart profile duet V1 A1 CD1 PA1 V2 A2 CD2 PA2 [--pattern A-B-B-A] [--spacing S] [--observerless]
  fart profile equations [QUERY]

Worlds: earth-sea-level, everest-8849m, mars-jezero, titan-surface, venus-55km, moon-vacuum, iss-cabin.
Characters (fictional starting points): mika, tomas, priya, kofi.
Returns deterministic JSON without mutating original runs.
";

pub(super) const MISSION: &str = "\
Flagship Escape-Earth (#103) and What-If mission series (#104)

Usage:
  fart mission list [--format text|json|sr]
  fart mission escape-earth [--variant cold-gas|vacuum-air|h2-rich|heated-gas|
                             methalox|ntr-h2|lunar|silt-moonlet]
                            [--origin earth|moon|mars|silt-moonlet]
                            [--target orbit|escape] [--gas NAME]
                            [--temp K] [--pressure PA] [--ambient PA]
                            [--area-ratio R] [--stages 1..6] [--eps 0.08]
                            [--dt 0.5] [--payload KG] [--predict KG]
                            [--format json|text|sr] [--no-joke]
  fart mission run <containment|15kt|planet-binding>
                   [--body earth|moon|silt-moonlet|laboratory]
                   [--pressure PA] [--predict VAL]
                   [--format json|text|sr] [--no-joke]
";

pub(super) const ACOUSTICS: &str = "\
Acoustic measurement lab (#106): mic arrays, beamforming, SPL maps & SOFA HRTF

Usage:
  fart acoustics array [--freq HZ] [--dipole-x N] [--x M] [--y M]
                       [--colormap NAME] [--png PATH] [--force] [--ascii]
  fart acoustics map [--world ID] [--band-hz HZ] [--grid N]
                     [--colormap NAME] [--png PATH] [--force] [--ascii]
  fart acoustics planetary [--world earth-standard|everest-summit|mars-jezero|
                            titan-cryo|moon-vacuum] [--freq HZ] [--distance M]
  fart acoustics hrtf [--sofa FILE.json] [--builtin] [--azimuth DEG] [--elevation DEG]
";

pub(super) const DATA: &str = "\
Wave 6-7 offline field time-series, planetary channel analysis, and streaming scale

Usage:
  fart data harmonic <CSV_PATH> --time COL --value COL --period P [options]
  fart data channels <CSV_PATH> [--bin-width HR] [--expected N] [--min-coverage F]
  fart data puzzle <CSV_PATH> --time COL --value COL --period P --cutoff T [options]
  fart data scale [--rows N] [--partitions P] [--workers W] [--tiles T] [--no-faults] [--no-serial-check]
  fart data worker-bench [--iterations N] [--compare-gdext]
  fart data equations [QUERY]

Harmonic options:
  --harmonics 1..6       --drift                --sigma COL         --quality COL
  --time-unit UNIT       --value-unit UNIT      --holdout T         --gap-threshold DT
  --checkpoint PATH      --chunk-rows N         --interrupt-after K

Examples:
  fart data harmonic testdata/field/synthetic-mars-meda-pressure.csv --time time_sol --value pressure_pa --sigma sigma_pa --quality quality_flag --period 1.0 --harmonics 2 --drift --holdout 2.0
  fart data channels testdata/field/synthetic-lunar-diviner-channels.csv --bin-width 6 --expected 10 --min-coverage 0.5
  fart data scale --rows 100000 --partitions 8 --workers 4
  fart data worker-bench --iterations 10 --compare-gdext
Returns JSON. Never mutates source files.
";

pub(super) const CALC: &str = "\
Wave 8 scientific calculator: exact rational units, GUM propagation, multi-branch roots, and nonlinear trace fitting

Usage:
  fart calc units
  fart calc convert <VALUE> <FROM_UNIT> <TO_UNIT> [--sigma S] [--ambient-pa P] [--ambient-sigma S]
  fart calc propagate [JSON_PATH|-]
  fart calc roots <AREA_RATIO> [--gamma 1.4]
  fart calc interval --target-ms MS [--half-width-ms DT] [--unknown volume_ml|area_mm2|cd|overpressure_pa] [--min LO --max HI]
  fart calc fit <CSV_PATH|-> [--observable gauge_pressure_pa|mass_flow_kg_s] [--free area,pressure] [--guess V,A,CD,PA] [--holdout-after S]

Examples:
  fart calc convert 1 atm Pa
  fart calc convert 930 Pa_g Pa --ambient-pa 101325
  fart calc roots 2.0 --gamma 1.4
  fart calc interval --target-ms 79 --half-width-ms 1.0 --unknown area_mm2
Returns deterministic JSON. Refuses gauge/absolute or temperature-interval mixing without explicit reference frames.
";

pub(super) const WORKER: &str = "\
Persistent bounded JSON-lines local Rust worker for headless clients and Godot desktop

Usage:
  fart worker

Protocol (one JSON object per line on stdin, one response per line on stdout):
  {\"schema\":\"fart.worker-request/v1\",\"seq\":1,\"op\":\"ping\"}
  {\"schema\":\"fart.worker-request/v1\",\"seq\":2,\"op\":\"eval_bench\",\"volume_ml\":125,\"area_mm2\":1.2,\"cd\":0.78,\"overpressure_pa\":1100}
  {\"schema\":\"fart.worker-request/v1\",\"seq\":3,\"op\":\"eval_world\",\"world_id\":\"mars-jezero\"}
  {\"schema\":\"fart.worker-request/v1\",\"seq\":4,\"op\":\"enclosure_frame\",\"mode\":\"no-occurrence\"}
  {\"schema\":\"fart.worker-request/v1\",\"seq\":5,\"op\":\"calc_mach_area\",\"area_ratio\":2.0,\"gamma\":1.4}
  {\"schema\":\"fart.worker-request/v1\",\"seq\":6,\"op\":\"cancel\",\"target_seq\":7}
  {\"schema\":\"fart.worker-request/v1\",\"seq\":7,\"op\":\"shutdown\"}
";

pub(super) const LAW: &str = "\
F.A.R.T. Lab candidate law catalog

Usage:
  fart law list [--format text|json]
  fart law inspect <law-context-id[@version]> [--format text|json]
";

pub(super) const SCENARIO: &str = "\
F.A.R.T. Lab experimental scenario-document probe

Usage:
  fart scenario validate <scenario.json|-> [--format text|json]
";

pub(super) const EVIDENCE: &str = "\
Retain and inspect a walk evidence carrier (.fartevidence)

Usage:
  fart evidence capture <case.json|-> --output <record.fartevidence> [--format text|json]
  fart evidence <inspect|verify|replay|reconstruct> <record.fartevidence|-> [--format text|json]
";

pub(super) const ASSURANCE: &str = "\
Inspect declared engineering invariants and their evidence references

Usage:
  fart assurance list [--format text|json]
  fart assurance inspect <invariant-id> [--format text|json]
";

pub(super) const QUICKPLAY: &str = "\
Run one synthetic walk preset and print a short account

Usage:
  fart quickplay [1-5] [--seed <integer>] [--format text|json]
";

pub(super) const COMPLETION: &str = "\
Print a shell completion script for fart

Usage:
  fart completion <bash|zsh|fish|powershell>
";

pub(super) const UNIVERSE: &str = "\
Multiverse fundamental constants lab (Earth CODATA SI default) and physics soundboard

Usage:
  fart universe list
  fart universe eval [preset] [--c M_S] [--kb J_K] [--h J_S] [--g M3_KG_S2] [--na PER_MOL]
                              [--ambient-pa PA] [--ambient-k K] [--molar-mass KG_MOL]
                              [--gamma G] [--gravity M_S2] [--diameter M]
                              [--volume-ml ML] [--area-mm2 MM2] [--cd CD] [--overpressure-pa PA]
  fart universe compare <universe-a> <universe-b>
  fart universe soundboard
  fart universe voices
  fart universe gases

Defaults to earth-standard (exact CODATA 2018/2022 SI). Computes Planck scales,
Knudsen rarefaction regime, thermal de Broglie quantum degeneracy, Chapman-Enskog
viscosity, Reynolds/Froude/Strouhal/Mach numbers, relativistic beta = v/c & c/sqrt(3)
causality bounds, and adaptive continuum blowdown when valid.
";

pub(super) const PROPULSION: &str = "\
Aerospace De Laval nozzle, Rankine-Hugoniot normal shock, multi-stage ascent, Lambert porkchop, and real-gas Z

Usage:
  fart propulsion list
  fart propulsion nozzle [scenario] [--gas ID] [--chamber-pa PA] [--chamber-k K]
                                    [--ambient-pa PA] [--throat-m2 M2] [--area-ratio R]
                                    [--molar-mass KG_MOL] [--gamma G]
  fart propulsion sweep [scenario] [--steps 3..=25]
  fart propulsion mission [body] --dry-kg M --prop-kg M --isp S [--thrust-n N]
                                 [--start-alt-m M] [--target-alt-m M]
  fart propulsion launch [vehicle] [--pitch-kick-deg DEG] [--target-alt-m M]
  fart propulsion transfer [from to] [--tof-days D] [--transfer-angle-deg DEG]
  fart propulsion realgas <gas-id> --temp-k K --pressure-pa PA
                                   [--eos redlich-kwong|peng-robinson]
                                   [--coupled] [--exit-pa PA]

Defaults to earth-bench-de-laval (nozzle), earth (mission), earth-leo-two-stage (launch),
and earth -> mars (transfer). Returns canonical JSON with residuals and simulation-only scope notices.
";

pub(super) const REPORT: &str = "\
Reproducible scientific lab report generator (Markdown, LaTeX booktabs, and Cividis vector SVG)

Usage:
  fart report bench [V_mL,A_mm2,Cd,Pa] [--format md|tex|svg] [--output PATH] [--force]
  fart report nozzle [scenario-id]     [--format md|tex|svg] [--output PATH] [--force]
  fart report launch [vehicle-id]      [--format md|tex|svg] [--output PATH] [--force]
  fart report transfer [from-to]       [--format md|tex|svg] [--output PATH] [--force]

Examples:
  fart report nozzle shock-inside-bell --format svg --output nozzle.svg
  fart report transfer earth-mars --format tex
  fart report launch earth-leo-two-stage --format md
";
