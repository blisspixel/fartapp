//! Thin native Godot 4 GDExtension bridge (`fart-gdext`) over `fart-services`
//! for the 3.0 Native Reference Enclosure.
//!
//! Zero browser runtimes, zero embedded webviews, zero HTML UI, zero Electron,
//! and zero graphical-only simulation logic: every spatial projection, audio
//! caption, accessibility node, and automation action cites the synchronized
//! `presentation_revision` and authoritative `physics_audio_digest`.

use fart_services::agent_play::{GeneralizedPlayService, PlayRole};
use fart_services::ensemble::run_freestyle;
use fart_services::quick::{AcousticPreset, QuickRunRequest, run_quick};
use fart_services::worlds::{Seed256, run_broadcast, run_chill_stream};

/// Native Reference Enclosure scene mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnclosureMode {
    /// Biology-neutral Reference Enclosure with calibrated laboratory instruments.
    ReferenceEnclosure,
    /// Optional authored Earth realization (Tiled Chamber) with props & recoil.
    TiledChamber,
    /// Deliberate v0.8 no-occurrence, non-acoustic conformance scene: refuses
    /// to fabricate room, emitter, geometry, sound, or haptics.
    NoOccurrenceConformance,
    /// Full native Chill Mode with independent motion/flashing/grossness/audio/sleep controls.
    NativeChill,
    /// Native Broadcast stage presenting seeded `.fartshow` episodes, characters, and translation cards.
    NativeBroadcast,
    /// Native Freestyle sweep and Wind Tunnel workbench in the enclosure.
    NativeFreestyle,
    /// Native Campaign stage presenting G0–G4 and `C-Sharp Correspondence` replay exhibits.
    NativeCampaign,
}

impl EnclosureMode {
    /// Parse a CLI or Godot scene mode name.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "reference" | "reference-enclosure" => Some(Self::ReferenceEnclosure),
            "tiled-chamber" => Some(Self::TiledChamber),
            "no-occurrence" => Some(Self::NoOccurrenceConformance),
            "chill" => Some(Self::NativeChill),
            "broadcast" | "native-broadcast" => Some(Self::NativeBroadcast),
            "freestyle" | "native-freestyle" => Some(Self::NativeFreestyle),
            "campaign" | "native-campaign" => Some(Self::NativeCampaign),
            _ => None,
        }
    }

    /// Wire-stable string name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReferenceEnclosure => "reference-enclosure",
            Self::TiledChamber => "tiled-chamber",
            Self::NoOccurrenceConformance => "no-occurrence-conformance",
            Self::NativeChill => "native-chill",
            Self::NativeBroadcast => "native-broadcast",
            Self::NativeFreestyle => "native-freestyle",
            Self::NativeCampaign => "native-campaign",
        }
    }
}

/// Optional spatial staging, character, translation card, callback, and replay
/// exhibit references — strictly read-only projections of `fart-services`
/// outputs (never native-only narrative truth).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagingDescriptor {
    /// Spatial staging zone (`"studio-desk"`, `"wind-tunnel-bench"`, `"correspondence-exhibit"`).
    pub spatial_stage: String,
    /// Character cue identifier bound to `fart-services` storylet / challenge metadata.
    pub character_cue: String,
    /// Translation card provenance reference (`locale` / `pi-group` projection).
    pub translation_card_ref: String,
    /// Callback identifier linking back to an authoritative prior record or digest.
    pub callback_ref: String,
    /// Replay exhibit reference citing the canonical archive/evaluation receipt.
    pub replay_exhibit_ref: String,
    /// Always `false`: native scene never introduces unbacked narrative truth.
    pub native_only_narrative_truth: bool,
}

/// Independent Chill & accessibility channel controls (never alter physics).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ComfortControls {
    /// Reduced motion flag.
    pub reduced_motion: bool,
    /// Suppress flashing / high-frequency visual modulation.
    pub no_flashing: bool,
    /// Suppress comic overlays (`no_joke`).
    pub no_joke: bool,
    /// Mute audio output.
    pub audio_muted: bool,
    /// Allow OS display sleep during long Chill sessions.
    pub allow_display_sleep: bool,
}

impl Default for ComfortControls {
    fn default() -> Self {
        Self {
            reduced_motion: false,
            no_flashing: true,
            no_joke: false,
            audio_muted: false,
            allow_display_sleep: true,
        }
    }
}

/// Platform accessibility semantic node exposed by the native scene tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessibilityNode {
    /// Stable node ID.
    pub id: String,
    /// Semantic role (`"region"`, `"meter"`, `"status"`, `"button"`).
    pub role: String,
    /// Screen-reader label.
    pub label: String,
    /// Current human-readable value.
    pub value: String,
}

/// Opt-in, visibly indicated native automation action (for accessibility-assisted
/// or pixels-only agents).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationAction {
    /// Trigger one calibrated discharge evaluation.
    TriggerDischarge,
    /// Advance to the next Chill observation.
    StepChill,
    /// Toggle reduced-motion comfort control.
    ToggleReducedMotion,
}

/// Synchronized native frame snapshot returned across the GDExtension boundary.
#[derive(Debug, Clone, PartialEq)]
pub struct EnclosureFrame {
    /// Active enclosure mode.
    pub mode: EnclosureMode,
    /// Monotonic synchronized presentation revision shared by visuals, captions, and accessibility tree.
    pub presentation_revision: u64,
    /// Authoritative physics/audio digest (`None` in `NoOccurrenceConformance`).
    pub source_physics_digest: Option<String>,
    /// True if a 3D spatial room mesh is permitted (false in `NoOccurrenceConformance`).
    pub spatial_room_active: bool,
    /// True if audio output is active (false in `NoOccurrenceConformance` or muted).
    pub audio_active: bool,
    /// Explicit projection disclaimer whenever rendering lower/higher/nonspatial data in 3D.
    pub projection_label: String,
    /// Synchronized captions.
    pub captions: Vec<String>,
    /// Real semantic accessibility tree bound to `presentation_revision`.
    pub accessibility_tree: Vec<AccessibilityNode>,
    /// True when the opt-in automation driver is visibly indicated as active.
    pub automation_indicator_visible: bool,
    /// Optional spatial staging, characters, translation cards, callbacks, and
    /// replay exhibit references (present for Broadcast, Freestyle, and Campaign).
    pub staging: Option<StagingDescriptor>,
}

/// Stateful thin GDExtension controller binding Godot 4 scenes directly to `fart-services`.
#[derive(Debug, Clone)]
pub struct NativeEnclosureBridge {
    mode: EnclosureMode,
    controls: ComfortControls,
    presentation_revision: u64,
    automation_enabled: bool,
}

impl NativeEnclosureBridge {
    /// Construct a new native bridge in the chosen `EnclosureMode`.
    pub fn new(mode: EnclosureMode, automation_enabled: bool) -> Self {
        Self {
            mode,
            controls: ComfortControls::default(),
            presentation_revision: 0,
            automation_enabled,
        }
    }

    /// Execute one opt-in automation action (refused if automation driver is disabled).
    pub fn apply_automation(
        &mut self,
        action: AutomationAction,
    ) -> Result<EnclosureFrame, &'static str> {
        if !self.automation_enabled {
            return Err("automation_driver_disabled");
        }
        match action {
            AutomationAction::ToggleReducedMotion => {
                self.controls.reduced_motion = !self.controls.reduced_motion;
            }
            AutomationAction::StepChill => {
                self.mode = EnclosureMode::NativeChill;
            }
            AutomationAction::TriggerDischarge => {}
        }
        self.render_frame().map_err(|_| "render_failed")
    }

    /// Render the current synchronized native frame directly from `fart-services`.
    pub fn render_frame(&mut self) -> Result<EnclosureFrame, String> {
        self.presentation_revision += 1;
        let rev = self.presentation_revision;
        match self.mode {
            EnclosureMode::NoOccurrenceConformance => Ok(EnclosureFrame {
                mode: self.mode,
                presentation_revision: rev,
                source_physics_digest: None,
                spatial_room_active: false,
                audio_active: false,
                projection_label: "non-occurrence conformance view: zero spatial room, emitter, sound, or haptics fabricated".to_owned(),
                captions: vec!["No occurrence declared; outer capability report only.".to_owned()],
                accessibility_tree: vec![AccessibilityNode {
                    id: "root.no_occurrence".into(),
                    role: "status".into(),
                    label: "No-Occurrence Conformance".into(),
                    value: format!("rev={rev}; zero fabricated spatial or acoustic panes"),
                }],
                automation_indicator_visible: self.automation_enabled,
                staging: None,
            }),
            EnclosureMode::NativeChill => {
                let stream = run_chill_stream(Seed256::from_u64(4004 + rev), 2, "en")?;
                let first = &stream.episodes[0];
                Ok(EnclosureFrame {
                    mode: self.mode,
                    presentation_revision: rev,
                    source_physics_digest: Some(first.case_result_digest.clone()),
                    spatial_room_active: true,
                    audio_active: !self.controls.audio_muted,
                    projection_label: "capability-selected Chill projection (scoreless, offline, independent comfort controls)".to_owned(),
                    captions: vec![format!("Chill rev {rev}: {} ({:.4}s)", first.world.habitat.as_deref().unwrap_or("vacuum"), first.elapsed_s)],
                    accessibility_tree: vec![AccessibilityNode {
                        id: "chill.status".into(),
                        role: "status".into(),
                        label: "Native Chill Stream".into(),
                        value: format!("rev={rev} reduced_motion={} sleep_ok={}", self.controls.reduced_motion, self.controls.allow_display_sleep),
                    }],
                    automation_indicator_visible: self.automation_enabled,
                    staging: None,
                })
            }
            EnclosureMode::NativeBroadcast => {
                let ep = run_broadcast(Seed256::from_u64(7007 + rev), rev, "en")?;
                Ok(EnclosureFrame {
                    mode: self.mode,
                    presentation_revision: rev,
                    source_physics_digest: Some(ep.case_result_digest.clone()),
                    spatial_room_active: true,
                    audio_active: !self.controls.audio_muted && !ep.world.is_vacuum,
                    projection_label: "Native Broadcast projection of authoritative fart.show/v1 episode (no native-only truth)".to_owned(),
                    captions: vec![format!("[rev {rev}] {} — {}", ep.banner, ep.caption)],
                    accessibility_tree: vec![
                        AccessibilityNode {
                            id: "broadcast.stage".into(),
                            role: "region".into(),
                            label: "Native Broadcast Studio".into(),
                            value: format!("storylet={} locale={}", ep.world.storylet_id, ep.locale),
                        },
                        AccessibilityNode {
                            id: "broadcast.translation_card".into(),
                            role: "status".into(),
                            label: "Translation Card".into(),
                            value: format!("law={} direction={}", ep.world.law_context, ep.direction),
                        },
                    ],
                    automation_indicator_visible: self.automation_enabled,
                    staging: Some(StagingDescriptor {
                        spatial_stage: "studio-desk".into(),
                        character_cue: format!("narrator:{}", ep.world.storylet_id),
                        translation_card_ref: format!("locale:{}:{}", ep.locale, ep.direction),
                        callback_ref: format!("record:{}", &ep.record_identity_digest[..12]),
                        replay_exhibit_ref: format!("fartshow:{}", &ep.case_result_digest[..12]),
                        native_only_narrative_truth: false,
                    }),
                })
            }
            EnclosureMode::NativeFreestyle => {
                let fs = run_freestyle("wind-tunnel", 2)?;
                let passed = fs.challenge_passed.unwrap_or(false);
                Ok(EnclosureFrame {
                    mode: self.mode,
                    presentation_revision: rev,
                    source_physics_digest: Some(format!("freestyle:{}:pts={}", fs.mode, fs.points.len())),
                    spatial_room_active: true,
                    audio_active: !self.controls.audio_muted,
                    projection_label: "Native Freestyle Wind Tunnel projection bound to fart.freestyle/v1 sweep".to_owned(),
                    captions: vec![format!("[rev {rev}] {} (passed={passed})", fs.note)],
                    accessibility_tree: vec![AccessibilityNode {
                        id: "freestyle.bench".into(),
                        role: "region".into(),
                        label: "Freestyle Wind Tunnel Workbench".into(),
                        value: format!("points={} passed={passed}", fs.points.len()),
                    }],
                    automation_indicator_visible: self.automation_enabled,
                    staging: Some(StagingDescriptor {
                        spatial_stage: "wind-tunnel-bench".into(),
                        character_cue: "bench-instrument:manometer".into(),
                        translation_card_ref: "pi-group:pressure-ratio-choking".into(),
                        callback_ref: "reference:ref:rp1:v1".into(),
                        replay_exhibit_ref: format!("freestyle:wind-tunnel:rev{rev}"),
                        native_only_narrative_truth: false,
                    }),
                })
            }
            EnclosureMode::NativeCampaign => {
                let mut svc = GeneralizedPlayService::new("native-campaign", "c-sharp-correspondence")?;
                let h = svc.issue_handle(PlayRole::Challenger, 10);
                svc.commit_overpressure(&h.token, "k1", 1_850.0)
                    .map_err(|e| e.to_owned())?;
                let eval = svc
                    .evaluate_challenge(&h.token, "t1")
                    .map_err(|e| e.to_owned())?;
                Ok(EnclosureFrame {
                    mode: self.mode,
                    presentation_revision: rev,
                    source_physics_digest: Some(eval.evaluation_signature.clone()),
                    spatial_room_active: true,
                    audio_active: !self.controls.audio_muted,
                    projection_label: "Native Campaign projection citing signed GeneralizedPlayService evaluation (no native-only truth)".to_owned(),
                    captions: vec![format!(
                        "[rev {rev}] C-Sharp Correspondence passed={} band={}",
                        eval.passed, eval.relative_error_band
                    )],
                    accessibility_tree: vec![AccessibilityNode {
                        id: "campaign.exhibit".into(),
                        role: "region".into(),
                        label: "C-Sharp Correspondence Replay Exhibit".into(),
                        value: format!("passed={} sig={}", eval.passed, &eval.evaluation_signature[..12]),
                    }],
                    automation_indicator_visible: self.automation_enabled,
                    staging: Some(StagingDescriptor {
                        spatial_stage: "correspondence-exhibit".into(),
                        character_cue: "archivist:c-sharp-correspondence".into(),
                        translation_card_ref: "pi-group:acoustic-harmonic-correspondence".into(),
                        callback_ref: "campaign:G0..G4".into(),
                        replay_exhibit_ref: format!("eval:{}", &eval.evaluation_signature[..12]),
                        native_only_narrative_truth: false,
                    }),
                })
            }
            EnclosureMode::ReferenceEnclosure | EnclosureMode::TiledChamber => {
                let preset = if self.mode == EnclosureMode::TiledChamber {
                    AcousticPreset::Intensity(4)
                } else {
                    AcousticPreset::ReferencePfft
                };
                let rep = run_quick(&QuickRunRequest {
                    preset,
                    no_joke: self.controls.no_joke,
                    sample_rate_hz: 16_000,
                    ..Default::default()
                })?;
                let proj = if self.mode == EnclosureMode::TiledChamber {
                    "optional authored Tiled Chamber realization (3D projection of verified 0D/1D blowdown scalars)"
                } else {
                    "biology-neutral Reference Enclosure (3D instrument projection of verified ref:rp1:v1 scalars)"
                };
                Ok(EnclosureFrame {
                    mode: self.mode,
                    presentation_revision: rev,
                    source_physics_digest: Some(rep.physics_audio_digest.clone()),
                    spatial_room_active: true,
                    audio_active: !self.controls.audio_muted && !rep.oscillator.vacuum_silence,
                    projection_label: proj.to_owned(),
                    captions: vec![format!(
                        "[rev {rev}] {} elapsed {:.5}s, digital caps ok={}",
                        rep.preset_patch.preset_id, rep.accurate_elapsed_s, rep.listening.compliant
                    )],
                    accessibility_tree: vec![
                        AccessibilityNode {
                            id: "meter.elapsed".into(),
                            role: "meter".into(),
                            label: "Accurate Discharge Duration".into(),
                            value: format!("{:.6} s", rep.accurate_elapsed_s),
                        },
                        AccessibilityNode {
                            id: "meter.safety".into(),
                            role: "status".into(),
                            label: "Local Digital Audio Caps".into(),
                            value: format!("within_caps={} peak={:.1} dBFS", rep.listening.compliant, rep.listening.true_peak_dbfs),
                        },
                    ],
                    automation_indicator_visible: self.automation_enabled,
                    staging: None,
                })
            }
        }
    }

    /// Format a compact, properly escaped RFC 8259 JSON representation for
    /// headless inspection and Godot IPC.
    pub fn frame_to_json(frame: &EnclosureFrame) -> String {
        let digest = frame
            .source_physics_digest
            .as_deref()
            .map(json_quote)
            .unwrap_or_else(|| "null".to_owned());
        let staging_json = match &frame.staging {
            Some(s) => format!(
                "{{\"spatial_stage\":{},\"character_cue\":{},\"translation_card_ref\":{},\"callback_ref\":{},\"replay_exhibit_ref\":{},\"native_only_narrative_truth\":{}}}",
                json_quote(&s.spatial_stage),
                json_quote(&s.character_cue),
                json_quote(&s.translation_card_ref),
                json_quote(&s.callback_ref),
                json_quote(&s.replay_exhibit_ref),
                s.native_only_narrative_truth
            ),
            None => "null".to_owned(),
        };
        let captions_json = format!(
            "[{}]",
            frame
                .captions
                .iter()
                .map(|c| json_quote(c))
                .collect::<Vec<_>>()
                .join(",")
        );
        let a11y_json = format!(
            "[{}]",
            frame
                .accessibility_tree
                .iter()
                .map(|n| format!(
                    "{{\"id\":{},\"role\":{},\"label\":{},\"value\":{}}}",
                    json_quote(&n.id),
                    json_quote(&n.role),
                    json_quote(&n.label),
                    json_quote(&n.value)
                ))
                .collect::<Vec<_>>()
                .join(",")
        );
        format!(
            "{{\"schema\":\"fart.native-enclosure/v1\",\"runtime\":\"godot4-gdextension\",\"browser_shell\":false,\"mode\":{},\"presentation_revision\":{},\"source_physics_digest\":{},\"spatial_room_active\":{},\"audio_active\":{},\"automation_indicator_visible\":{},\"accessibility_nodes\":{},\"captions\":{},\"accessibility_tree\":{},\"staging\":{},\"projection_label\":{}}}",
            json_quote(frame.mode.as_str()),
            frame.presentation_revision,
            digest,
            frame.spatial_room_active,
            frame.audio_active,
            frame.automation_indicator_visible,
            frame.accessibility_tree.len(),
            captions_json,
            a11y_json,
            staging_json,
            json_quote(&frame.projection_label)
        )
    }

    /// Evaluate a continuous off-grid bench point directly across the GDExtension
    /// boundary using the exact same `BenchRequest` solver as `fart worker`,
    /// enabling apples-to-apples GDExtension vs local worker latency comparison.
    pub fn eval_offgrid_bench_json(
        run_id: u64,
        volume_ml: f64,
        area_mm2: f64,
        cd: f64,
        overpressure_pa: f64,
    ) -> Result<String, String> {
        let issues =
            fart_services::worker::validate_bench_inputs(volume_ml, area_mm2, cd, overpressure_pa);
        if !issues.is_empty() {
            let joined = issues
                .into_iter()
                .map(|i| format!("{}: {}", i.field, i.reason))
                .collect::<Vec<_>>()
                .join("; ");
            return Err(format!("out_of_domain: {joined}"));
        }
        let req = fart_services::bench::BenchRequest {
            run_id,
            volume_ml,
            area_mm2,
            cd,
            overpressure_pa,
        };
        let cap = fart_services::bench::capture_cancellable(&req, None)?;
        Ok(cap.report)
    }

    /// Evaluate a curated or custom-constant universe directly through the GDExtension boundary.
    pub fn eval_universe_json(
        preset_id: &str,
        overrides: &fart_services::multiverse::UniverseOverrides,
        bench: [f64; 4],
    ) -> Result<String, String> {
        fart_services::multiverse::universe_eval_json(preset_id, overrides, bench)
    }

    /// Evaluate a De Laval converging-diverging nozzle directly through the GDExtension boundary.
    pub fn eval_nozzle_json(
        scenario_id: &str,
        overrides: &fart_services::propulsion::NozzleOverrides,
    ) -> Result<String, String> {
        fart_services::propulsion::propulsion_nozzle_json(scenario_id, overrides)
    }
}

fn json_quote(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
