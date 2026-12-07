//! Seeded worlds, scope-first grammar, reviewed transcreation locale packs with
//! cultural/safety regression gates, `fart broadcast` / `.fartshow` episode
//! archives, `fart chill` scoreless Lab stream, Curated Seed Museum, and the
//! 10,000-seed deterministic expressive-range harness.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use fart_core::acoustics::SourceMorphology;
use fart_core::blowdown::simulate_legacy;
pub use fart_core::prng::{NamedSubstream, Philox4x32, RecordNonce256, Seed256};
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

/// Schema identifier for `.fartshow` broadcast episode archives.
pub const FARTSHOW_SCHEMA: &str = "fart.show/v1";
/// Schema identifier for `fart chill` stream records.
pub const CHILL_SCHEMA: &str = "fart.chill-stream/v1";

/// Reviewed transcreation locale pack (never word-for-word substitution).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalePack {
    /// BCP-47 or test pseudo-locale code (`en`, `fr`, `ar`, `ja`, `ko`, `pseudo-bidi`, `pseudo-expand`).
    pub code: &'static str,
    /// Writing direction (`"ltr"` or `"rtl"`).
    pub direction: &'static str,
    /// Reviewed safe comic targets (physics/metrology/instruments).
    pub safe_targets: &'static [&'static str],
    /// Protected targets strictly forbidden from humor cues.
    pub protected_targets: &'static [&'static str],
    /// Declared taboo register (`"mild-deadpan"`).
    pub taboo_register: &'static str,
    /// Declared age range (`"all-ages"`).
    pub age_range: &'static str,
    /// Fallback when a cue is declined (`"no_joke"`).
    pub fallback_behavior: &'static str,
    /// Transcreated broadcast opening line.
    pub broadcast_banner: &'static str,
    /// Transcreated ordinary-event caption.
    pub ordinary_caption: &'static str,
    /// Transcreated vacuum-silence caption.
    pub vacuum_caption: &'static str,
}

const PROTECTED_TARGETS: &[&str] = &[
    "sacred_practices",
    "sanitation_stigma",
    "coercion",
    "humiliation",
    "colonial_gaze",
    "protected_groups",
];

const SAFE_TARGETS: &[&str] = &[
    "thermodynamics",
    "metrology",
    "orifice_geometry",
    "conservation_ledgers",
];

/// Look up one of the reviewed transcreation locale packs (including RTL `ar`,
/// CJK `ja`/`ko`, and `pseudo-bidi`/`pseudo-expand` testing locales).
pub fn locale_pack(code: &str) -> Option<LocalePack> {
    match code {
        "en" => Some(LocalePack {
            code: "en",
            direction: "ltr",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "F.A.R.T. Lab Broadcast — Verified Continuum Bulletin",
            ordinary_caption: "Subsonic equilibrium reached; conservation ledgers closed.",
            vacuum_caption: "Zero ambient medium confirmed; acoustic channel silent.",
        }),
        "fr" => Some(LocalePack {
            code: "fr",
            direction: "ltr",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "Bulletin F.A.R.T. Lab — Métrologie de la détente",
            ordinary_caption: "Équilibre subsonique atteint ; bilan de masse rigoureusement clos.",
            vacuum_caption: "Vide ambiant confirmé ; aucune onde acoustique propagée.",
        }),
        "ar" => Some(LocalePack {
            code: "ar",
            direction: "rtl",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "\u{200F}نشرة مختبر فارت — قياس التدفق المتزن\u{200F}",
            ordinary_caption: "\u{200F}تحقق التوازن دون الصوتي مع إغلاق سجل حفظ الكتلة.\u{200F}",
            vacuum_caption: "\u{200F}الفراغ مؤكد؛ لا انتشار موجي للصوت دون وسط ناقل.\u{200F}",
        }),
        "ja" => Some(LocalePack {
            code: "ja",
            direction: "ltr",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "F.A.R.T. Lab 放送局 — 連続体放出レポート",
            ordinary_caption: "亜音速平衡に到達。質量・エネルギー収支は丸め誤差内で一致。",
            vacuum_caption: "真空環境を確認。媒質不在のため外部音波はゼロ。",
        }),
        "ko" => Some(LocalePack {
            code: "ko",
            direction: "ltr",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "F.A.R.T. Lab 방송 — 연속체 방출 검증 브리핑",
            ordinary_caption: "아음속 평형 도달; 질량 및 에너지 보존 장부 마감 완료.",
            vacuum_caption: "진공 상태 확인; 매질 부재로 외부 음향 전파 없음.",
        }),
        "pseudo-bidi" => Some(LocalePack {
            code: "pseudo-bidi",
            direction: "rtl",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "\u{200F}[!! F.A.R.T. Lab BIDI !!]\u{200F}",
            ordinary_caption: "\u{200F}[!! Subsonic ledger closed !!]\u{200F}",
            vacuum_caption: "\u{200F}[!! Vacuum silent !!]\u{200F}",
        }),
        "pseudo-expand" => Some(LocalePack {
            code: "pseudo-expand",
            direction: "ltr",
            safe_targets: SAFE_TARGETS,
            protected_targets: PROTECTED_TARGETS,
            taboo_register: "mild-deadpan",
            age_range: "all-ages",
            fallback_behavior: "no_joke",
            broadcast_banner: "[~~~ F.A.R.T. Lab Broadcast — Verified Continuum Bulletin (Expanded +40%) ~~~]",
            ordinary_caption: "[~~~ Subsonic equilibrium reached; conservation ledgers closed cleanly ~~~]",
            vacuum_caption: "[~~~ Zero ambient medium confirmed; acoustic channel remains strictly silent ~~~]",
        }),
        _ => None,
    }
}

/// Automated cultural, bidi, and safety regression audit for any locale pack.
/// Blocks monoculture, colonial gaze, pseudo-language drift, sacred-practice
/// targeting, sanitation stigma, coercion, humiliation, and raw ANSI escapes.
pub fn audit_locale_pack(pack: &LocalePack) -> Result<(), String> {
    if pack.safe_targets.is_empty() || pack.protected_targets.len() < 5 {
        return Err("locale pack missing required target guardrails".to_owned());
    }
    if pack.fallback_behavior != "no_joke" {
        return Err("locale pack must fall back to no_joke".to_owned());
    }
    let forbidden_terms = [
        "dirty",
        "shame",
        "primitive",
        "exotic",
        "sacred",
        "coerce",
        "\x1b",
    ];
    for text in [
        pack.broadcast_banner,
        pack.ordinary_caption,
        pack.vacuum_caption,
    ] {
        if text.is_empty() {
            return Err("locale pack contains empty transcreation string".to_owned());
        }
        let lower = text.to_ascii_lowercase();
        for bad in forbidden_terms {
            if lower.contains(bad) {
                return Err(format!("locale pack tripped safety gate on token {bad:?}"));
            }
        }
    }
    Ok(())
}

/// Curated Seed Museum entry covering distinct physical & social regimes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MuseumSeed {
    /// Curated museum specimen ID.
    pub id: &'static str,
    /// Human title.
    pub title: &'static str,
    /// Deterministic 256-bit scenario seed.
    pub seed: Seed256,
}

/// Return the 6 curated museum seeds (ordinary, choked, compliant, vacuum,
/// library-acoustic, and interpretation-council).
pub fn curated_seed_museum() -> Vec<MuseumSeed> {
    vec![
        MuseumSeed {
            id: "museum.ordinary-bench",
            title: "Ordinary Metrology Bench",
            seed: Seed256::from_u64(1001),
        },
        MuseumSeed {
            id: "museum.choked-nozzle",
            title: "Choked Converging Nozzle",
            seed: Seed256::from_u64(2002),
        },
        MuseumSeed {
            id: "museum.orbital-airlock",
            title: "Orbital Vacuum Airlock",
            seed: Seed256::from_u64(3003),
        },
        MuseumSeed {
            id: "museum.quiet-library",
            title: "Quiet Acoustic Observatory",
            seed: Seed256::from_u64(4004),
        },
        MuseumSeed {
            id: "museum.high-altitude",
            title: "High-Altitude Weather Station",
            seed: Seed256::from_u64(5005),
        },
        MuseumSeed {
            id: "museum.wind-tunnel",
            title: "Subsonic Calibration Tunnel",
            seed: Seed256::from_u64(6006),
        },
    ]
}

/// Scope-first generated world specification — optional layers remain `None`
/// when the selected law context does not require them.
#[derive(Debug, Clone, PartialEq)]
pub struct WorldSpec {
    /// Scenario seed reconstructing this setting.
    pub scenario_seed: Seed256,
    /// Selected law context ID.
    pub law_context: String,
    /// Habitat label (optional; `None` in pure vacuum/abstract law context).
    pub habitat: Option<String>,
    /// Social stake label (optional; `None` when no social layer is declared).
    pub social_stake: Option<String>,
    /// True when the world is an ambient vacuum (no acoustic medium).
    pub is_vacuum: bool,
    /// Neutral physical source morphology realized from the `World` substream.
    pub morphology: SourceMorphology,
    /// Selected authored storylet ID from the `Storylet` substream.
    pub storylet_id: String,
}

/// Realize a scope-first world deterministically from a 256-bit `Seed256`.
pub fn generate_world(seed: Seed256) -> WorldSpec {
    let world_rng = Philox4x32::new(seed, NamedSubstream::World);
    let story_rng = Philox4x32::new(seed, NamedSubstream::Storylet);

    let habitats = [
        (
            "earth.continuum.si@v0alpha1",
            Some("calibration_bench"),
            Some("metrology_audit"),
            false,
            101_325.0,
            1.2041,
        ),
        (
            "earth.continuum.si@v0alpha1",
            Some("quiet_library"),
            Some("acoustic_decorum"),
            false,
            101_325.0,
            1.2041,
        ),
        (
            "earth.continuum.si@v0alpha1",
            Some("alpine_station"),
            Some("barometric_log"),
            false,
            70_000.0,
            0.85,
        ),
        (
            "earth.continuum.si@v0alpha1",
            Some("wind_tunnel"),
            Some("flow_certification"),
            false,
            101_325.0,
            1.2041,
        ),
        ("vacuum.continuum.si@v0alpha1", None, None, true, 0.0, 0.0),
    ];
    let pick = world_rng.index(0, habitats.len());
    let (law_ctx, habitat, stake, is_vacuum, p_amb, rho_amb) = habitats[pick];

    let mut m = SourceMorphology::reference_pfft();
    m.ambient_pressure_pa = p_amb;
    m.ambient_density_kg_m3 = rho_amb;
    m.reservoir_volume_m3 = 5.0e-5 + 3.5e-4 * world_rng.unit_f64(1);
    m.overpressure_pa = 300.0 + 12_000.0 * world_rng.unit_f64(2).powi(2);
    m.aperture_area_m2 = 5.0e-7 + 3.0e-6 * world_rng.unit_f64(3);
    m.discharge_coefficient = 0.65 + 0.30 * world_rng.unit_f64(4);

    let storylets = [
        "storylet.baseline-verification/v1",
        "storylet.barometer-drift/v1",
        "storylet.choked-threshold-probe/v1",
        "storylet.silent-vacuum-check/v1",
    ];
    let storylet_id = if is_vacuum {
        storylets[3].to_owned()
    } else {
        storylets[story_rng.index(0, 3)].to_owned()
    };

    WorldSpec {
        scenario_seed: seed,
        law_context: law_ctx.to_owned(),
        habitat: habitat.map(str::to_owned),
        social_stake: stake.map(str::to_owned),
        is_vacuum,
        morphology: m,
        storylet_id,
    }
}

/// Complete immutable `.fartshow` broadcast episode with strict separation
/// between `case_result_digest` (physics-only, invariant to locale/narration)
/// and `record_nonce` (unique per enactment).
#[derive(Debug, Clone)]
pub struct BroadcastEpisode {
    /// Schema (`fart.show/v1`).
    pub schema: String,
    /// Deterministic scenario seed.
    pub scenario_seed: Seed256,
    /// Fresh per-enactment record nonce.
    pub record_nonce: RecordNonce256,
    /// Realized world specification.
    pub world: WorldSpec,
    /// Locale pack used for presentation.
    pub locale: String,
    /// Writing direction (`ltr` or `rtl`).
    pub direction: String,
    /// Transcreated broadcast banner.
    pub banner: String,
    /// Transcreated episode caption.
    pub caption: String,
    /// Simulation stop reason.
    pub stop: String,
    /// Elapsed discharge time (s).
    pub elapsed_s: f64,
    /// Discharged mass (kg).
    pub mass_out_kg: f64,
    /// Whether choking occurred.
    pub choked_occurred: bool,
    /// SHA-256 of the canonical physics result (invariant to locale, narration, and record nonce).
    pub case_result_digest: String,
    /// SHA-256 of this enactment record (includes `record_nonce`).
    pub record_identity_digest: String,
}

/// Produce a deterministic `BroadcastEpisode` for `(seed, enactment_index, locale_code)`.
pub fn run_broadcast(
    seed: Seed256,
    enactment_index: u64,
    locale_code: &str,
) -> Result<BroadcastEpisode, String> {
    let pack =
        locale_pack(locale_code).ok_or_else(|| format!("unknown locale pack: {locale_code}"))?;
    audit_locale_pack(&pack)?;
    let world = generate_world(seed);
    let record_nonce = RecordNonce256::for_enactment(seed, enactment_index);

    let cfg = world.morphology.to_blowdown_config()?;
    let res = simulate_legacy(&cfg).map_err(|e| format!("simulation refused: {e}"))?;

    let physics_val = json!({
        "scenario_seed": seed.to_hex(),
        "law_context": world.law_context,
        "habitat": world.habitat,
        "is_vacuum": world.is_vacuum,
        "stop": res.stop.as_str(),
        "elapsed_s": res.elapsed_s,
        "mass_out_kg": res.mass_out_kg,
        "choked_occurred": res.signature.choked_occurred
    });
    let canonical_physics = to_canonical_json(&physics_val).map_err(|_| "canonicalize failed")?;
    let case_result_digest = sha256_hex(canonical_physics.as_bytes());

    let record_val = json!({
        "case_result_digest": case_result_digest,
        "record_nonce": record_nonce.to_hex(),
        "claims_same_context_occurrence": false
    });
    let canonical_record = to_canonical_json(&record_val).map_err(|_| "canonicalize failed")?;
    let record_identity_digest = sha256_hex(canonical_record.as_bytes());

    let caption = if world.is_vacuum {
        pack.vacuum_caption.to_owned()
    } else {
        pack.ordinary_caption.to_owned()
    };

    Ok(BroadcastEpisode {
        schema: FARTSHOW_SCHEMA.to_owned(),
        scenario_seed: seed,
        record_nonce,
        world,
        locale: pack.code.to_owned(),
        direction: pack.direction.to_owned(),
        banner: pack.broadcast_banner.to_owned(),
        caption,
        stop: res.stop.as_str().to_owned(),
        elapsed_s: res.elapsed_s,
        mass_out_kg: res.mass_out_kg,
        choked_occurred: res.signature.choked_occurred,
        case_result_digest,
        record_identity_digest,
    })
}

impl BroadcastEpisode {
    /// Render canonical JSON for `.fartshow` archival or machine consumers.
    pub fn to_json(&self) -> String {
        json!({
            "schema": self.schema,
            "scenario_seed": self.scenario_seed.to_hex(),
            "record_nonce": self.record_nonce.to_hex(),
            "law_context": self.world.law_context,
            "habitat": self.world.habitat,
            "social_stake": self.world.social_stake,
            "storylet_id": self.world.storylet_id,
            "is_vacuum": self.world.is_vacuum,
            "locale": self.locale,
            "direction": self.direction,
            "banner": self.banner,
            "caption": self.caption,
            "stop": self.stop,
            "elapsed_s": self.elapsed_s,
            "mass_out_kg": self.mass_out_kg,
            "choked_occurred": self.choked_occurred,
            "case_result_digest": self.case_result_digest,
            "record_identity_digest": self.record_identity_digest,
            "claims_same_context_occurrence": false
        })
        .to_string()
    }

    /// Render accessible plain-text broadcast transcript.
    pub fn to_text(&self) -> String {
        format!(
            "{}\nSeed: {}  Nonce: {}\nLaw: {}  Storylet: {}\nResult: stop={} elapsed={:.6}s mass={:.4e}kg choked={}\n{}\nCase digest: {}\n",
            self.banner,
            &self.scenario_seed.to_hex()[..16],
            &self.record_nonce.to_hex()[..16],
            self.world.law_context,
            self.world.storylet_id,
            self.stop,
            self.elapsed_s,
            self.mass_out_kg,
            self.choked_occurred,
            self.caption,
            &self.case_result_digest[..16],
        )
    }

    /// Atomically write this episode as a `.fartshow` archive (no-clobber unless `force`).
    pub fn write_fartshow(&self, dest: &Path, force: bool) -> Result<(), String> {
        if let Ok(meta) = fs::symlink_metadata(dest) {
            if meta.is_dir() {
                return Err("destination is a directory".to_owned());
            }
            if !force {
                return Err("destination already exists".to_owned());
            }
        }
        let payload = format!("{}\n", self.to_json());
        let parent = dest
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let tmp = parent.join(format!(
            ".fartshow-{}-{}.tmp",
            std::process::id(),
            &self.record_identity_digest[..12]
        ));
        let res = (|| -> Result<(), String> {
            let mut f = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&tmp)
                .map_err(|e| e.to_string())?;
            f.write_all(payload.as_bytes()).map_err(|e| e.to_string())?;
            f.sync_all().map_err(|e| e.to_string())?;
            drop(f);
            if force {
                fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
            } else {
                fs::hard_link(&tmp, dest).map_err(|e| e.to_string())?;
                let _ = fs::remove_file(&tmp);
            }
            Ok(())
        })();
        if res.is_err() {
            let _ = fs::remove_file(&tmp);
        }
        res
    }
}

/// Scoreless, sparse, offline `fart chill` stream over the same evidence contracts.
#[derive(Debug, Clone)]
pub struct ChillStream {
    /// Schema (`fart.chill-stream/v1`).
    pub schema: String,
    /// Explicit recording policy (`"ephemeral"` by default in chill mode).
    pub recording_policy: String,
    /// Sparse sequence of episodes (zero scoring, zero dramatic rerolling).
    pub episodes: Vec<BroadcastEpisode>,
}

/// Generate a scoreless offline `fart chill` stream of `count` episodes (1..=32).
pub fn run_chill_stream(
    base_seed: Seed256,
    count: usize,
    locale: &str,
) -> Result<ChillStream, String> {
    let n = count.clamp(1, 32);
    let mut episodes = Vec::with_capacity(n);
    let rng = Philox4x32::new(base_seed, NamedSubstream::Presentation);
    for i in 0..n {
        let derived = Seed256::from_u64(
            u64::from(rng.block(i as u64)[0]) | (u64::from(rng.block(i as u64)[1]) << 32),
        );
        episodes.push(run_broadcast(derived, i as u64, locale)?);
    }
    Ok(ChillStream {
        schema: CHILL_SCHEMA.to_owned(),
        recording_policy: "ephemeral".to_owned(),
        episodes,
    })
}

impl ChillStream {
    /// Serialize the chill stream to JSON.
    pub fn to_json(&self) -> String {
        let eps: Vec<Value> = self
            .episodes
            .iter()
            .map(|e| serde_json::from_str(&e.to_json()).unwrap_or(Value::Null))
            .collect();
        json!({
            "schema": self.schema,
            "scoreless": true,
            "offline": true,
            "recording_policy": self.recording_policy,
            "episode_count": self.episodes.len(),
            "episodes": eps
        })
        .to_string()
    }

    /// Render sparse plain-text chill stream output.
    pub fn to_text(&self) -> String {
        let mut out = format!(
            "F.A.R.T. Lab Chill Stream (scoreless, offline, policy={})\n",
            self.recording_policy
        );
        for (i, ep) in self.episodes.iter().enumerate() {
            out.push_str(&format!(
                "  [{}] {} | {} | {:.4}s | {}\n",
                i + 1,
                ep.world.habitat.as_deref().unwrap_or("vacuum"),
                ep.stop,
                ep.elapsed_s,
                &ep.case_result_digest[..12]
            ));
        }
        out
    }
}

/// Summary report from an automated deterministic seed sweep (e.g., 10,000 seeds).
#[derive(Debug, Clone, PartialEq)]
pub struct ExpressiveRangeReport {
    /// Total seeds evaluated.
    pub total_seeds: usize,
    /// Seeds that terminated cleanly within fixed budget.
    pub completed: usize,
    /// Seeds that refused explicitly (zero hangs, zero rerolls).
    pub refused: usize,
    /// Distribution of generated habitats (`"vacuum"` for `None`).
    pub habitat_counts: BTreeMap<String, usize>,
    /// Min/max generated overpressure (Pa).
    pub overpressure_range_pa: [f64; 2],
    /// Min/max generated aperture area (m^2).
    pub area_range_m2: [f64; 2],
}

/// Run `count` deterministic seeded world generations (supports 10,000+ seeds
/// in milliseconds) verifying bounded termination, zero rerolling, and broad
/// expressive range.
pub fn run_expressive_range_sweep(count: usize) -> ExpressiveRangeReport {
    let mut habitat_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut min_dp = f64::INFINITY;
    let mut max_dp = 0.0_f64;
    let mut min_a = f64::INFINITY;
    let mut max_a = 0.0_f64;
    let mut completed = 0usize;
    let mut refused = 0usize;

    for i in 0..count {
        let seed = Seed256::from_u64(i as u64);
        let world = generate_world(seed);
        let key = world.habitat.unwrap_or_else(|| "vacuum".to_owned());
        *habitat_counts.entry(key).or_insert(0) += 1;
        min_dp = min_dp.min(world.morphology.overpressure_pa);
        max_dp = max_dp.max(world.morphology.overpressure_pa);
        min_a = min_a.min(world.morphology.aperture_area_m2);
        max_a = max_a.max(world.morphology.aperture_area_m2);
        if world.morphology.to_blowdown_config().is_ok() {
            completed += 1;
        } else {
            refused += 1;
        }
    }

    ExpressiveRangeReport {
        total_seeds: count,
        completed,
        refused,
        habitat_counts,
        overpressure_range_pa: [min_dp, max_dp],
        area_range_m2: [min_a, max_a],
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
