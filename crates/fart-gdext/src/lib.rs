//! Thin native Godot 4 GDExtension bridge (`fart-gdext`) over `fart-services`
//! for the 3.0 Native Reference Enclosure.
//!
//! Zero browser runtimes, zero embedded webviews, zero HTML UI, zero Electron,
//! and zero graphical-only simulation logic: every spatial projection, audio
//! caption, accessibility node, and automation action cites the synchronized
//! `presentation_revision` and authoritative `physics_audio_digest`.

use fart_services::quick::{AcousticPreset, QuickRunRequest, run_quick};
use fart_services::worlds::{Seed256, run_chill_stream};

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
}

impl EnclosureMode {
    /// Parse a CLI or Godot scene mode name.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "reference" | "reference-enclosure" => Some(Self::ReferenceEnclosure),
            "tiled-chamber" => Some(Self::TiledChamber),
            "no-occurrence" => Some(Self::NoOccurrenceConformance),
            "chill" => Some(Self::NativeChill),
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
        }
    }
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
                        "[rev {rev}] {} elapsed {:.5}s, ITU-T H.872 compliant={}",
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
                            label: "ITU-T H.872 Safe Listening".into(),
                            value: format!("compliant={} peak={:.1} dBFS", rep.listening.compliant, rep.listening.true_peak_dbfs),
                        },
                    ],
                    automation_indicator_visible: self.automation_enabled,
                })
            }
        }
    }

    /// Format a compact JSON representation for headless inspection and Godot IPC.
    pub fn frame_to_json(frame: &EnclosureFrame) -> String {
        let digest = frame
            .source_physics_digest
            .as_deref()
            .map(|d| format!("\"{d}\""))
            .unwrap_or_else(|| "null".to_owned());
        format!(
            "{{\"schema\":\"fart.native-enclosure/v1\",\"runtime\":\"godot4-gdextension\",\"browser_shell\":false,\"mode\":\"{}\",\"presentation_revision\":{},\"source_physics_digest\":{},\"spatial_room_active\":{},\"audio_active\":{},\"automation_indicator_visible\":{},\"accessibility_nodes\":{},\"projection_label\":\"{}\"}}",
            frame.mode.as_str(),
            frame.presentation_revision,
            digest,
            frame.spatial_room_active,
            frame.audio_active,
            frame.automation_indicator_visible,
            frame.accessibility_tree.len(),
            frame.projection_label
        )
    }
}
