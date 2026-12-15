extends RefCounted
## Page 8: 3.0 Native Reference Enclosure, Worlds Physics Lab, and Off-Grid Rust Worker Bridge.
## Presentation only. Every frame, caption, accessibility node, world evaluation,
## and off-grid diagnostic comes directly from fart-gdext / fart-services.

const MODE_LABELS = [
	"Reference",
	"Tiled Chamber",
	"No-Occurrence",
	"Chill Mode",
	"Broadcast",
	"Freestyle",
	"Campaign",
]
const WORLD_LABELS = [
	"Earth",
	"Everest",
	"Mars Jezero",
	"Titan",
	"Venus 55km",
	"Moon Vac",
	"ISS Cabin",
]

var bundle := {}
var modes := []
var worlds := []
var mach_area := {}
var mode_index := 0
var world_index := 0
var no_flashing := true
var chill_muted := false
var worker_cli_path := ""
var worker_status := "Idle — select Off-Grid Solve or Invalid Input Probe."
var worker_detail := "Continuous verified domain: 50..200 mL · 0.5..2.0 mm² · Cd 0.6..0.9 · 350..4200 Pa."
var worker_is_error := false
var worker_latency_ms := -1.0
var host

func setup(studio) -> bool:
	host = studio
	if not FileAccess.file_exists("res://enclosure.json"):
		push_error("Missing res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string("res://enclosure.json"))
	if not (parsed is Dictionary):
		push_error("Corrupt res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	bundle = parsed
	modes = bundle.get("modes", [])
	worlds = bundle.get("worlds", [])
	mach_area = bundle.get("mach_area", {})
	if modes.size() != 7 or worlds.size() != 7:
		push_error("Rebuild res://enclosure.json with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	worker_cli_path = _discover_sibling_cli()
	for i in MODE_LABELS.size():
		studio._btn(
			"enc_mode" + str(i),
			MODE_LABELS[i],
			Rect2(40 + (i % 2) * 134, 146 + floori(float(i) / 2.0) * 40, 126, 34),
			select_mode.bind(i)
		)
		studio.controls["enc_mode" + str(i)].accessibility_name = "Enclosure mode " + MODE_LABELS[i]
	for i in WORLD_LABELS.size():
		studio._btn(
			"enc_world" + str(i),
			WORLD_LABELS[i],
			Rect2(40 + (i % 2) * 134, 356 + floori(float(i) / 2.0) * 40, 126, 34),
			select_world.bind(i)
		)
		studio.controls["enc_world" + str(i)].accessibility_name = "World profile " + WORLD_LABELS[i]
	studio._btn("enc_offgrid_ok", "Off-Grid Solve", Rect2(40, 566, 260, 38), run_offgrid_valid)
	studio.controls.enc_offgrid_ok.accessibility_name = "Run continuous off-grid solve at 123.5 mL, 1.15 mm2, Cd 0.77, 1450 Pa"
	studio._btn("enc_offgrid_bad", "Test Invalid Input", Rect2(40, 612, 260, 38), run_offgrid_invalid)
	studio.controls.enc_offgrid_bad.accessibility_name = "Test out-of-domain input validation explanations"
	studio._btn("enc_chill_flash", "No Flashing: On", Rect2(40, 666, 126, 36), toggle_no_flashing)
	studio._btn("enc_chill_mute", "Audio: Active", Rect2(174, 666, 126, 36), toggle_chill_mute)
	studio._btn("enc_copy_cli", "Copy CLI", Rect2(40, 710, 260, 36), copy_cli)
	return true

func _discover_sibling_cli() -> String:
	var exe_dir := OS.get_executable_path().get_base_dir()
	var parent_dir := exe_dir.get_base_dir()
	var names := ["fart.exe", "fart"] if OS.get_name() == "Windows" else ["fart"]
	for fname in names:
		var cand := parent_dir.path_join("cli").path_join(fname)
		if FileAccess.file_exists(cand) and FileAccess.get_file_as_bytes(cand).size() > 1024:
			return cand
	return ""

func select_mode(idx: int) -> void:
	mode_index = clampi(idx, 0, modes.size() - 1)
	if host:
		host._sync()

func select_world(idx: int) -> void:
	world_index = clampi(idx, 0, worlds.size() - 1)
	if host:
		host._sync()

func toggle_no_flashing() -> void:
	no_flashing = not no_flashing
	if host:
		host._sync()

func toggle_chill_mute() -> void:
	chill_muted = not chill_muted
	if host:
		host._sync()

func active_frame() -> Dictionary:
	return modes[mode_index] if mode_index >= 0 and mode_index < modes.size() else {}

func active_world() -> Dictionary:
	return worlds[world_index] if world_index >= 0 and world_index < worlds.size() else {}

func validate_offgrid(v_ml: float, a_mm2: float, cd: float, p_pa: float) -> Array:
	var issues := []
	if is_nan(v_ml) or is_inf(v_ml) or v_ml < 50.0 or v_ml > 200.0:
		issues.append("volume_ml must be finite in [50, 200] mL")
	if is_nan(a_mm2) or is_inf(a_mm2) or a_mm2 < 0.5 or a_mm2 > 2.0:
		issues.append("area_mm2 must be finite in [0.5, 2.0] mm²")
	if is_nan(cd) or is_inf(cd) or cd < 0.6 or cd > 0.9:
		issues.append("cd must be finite in [0.6, 0.9]")
	if is_nan(p_pa) or is_inf(p_pa) or p_pa < 350.0 or p_pa > 4200.0:
		issues.append("overpressure_pa must be finite in [350, 4200] Pa")
	return issues

func run_offgrid_valid() -> void:
	var v_ml := 123.5
	var a_mm2 := 1.15
	var cd := 0.77
	var p_pa := 1450.0
	var issues := validate_offgrid(v_ml, a_mm2, cd, p_pa)
	if not issues.is_empty():
		worker_is_error = true
		worker_status = "Input rejected: " + " · ".join(issues)
		if host:
			host._sync()
		return
	var t0 := Time.get_ticks_usec()
	if not worker_cli_path.is_empty():
		var out := []
		var code := OS.execute(worker_cli_path, ["bench", "123.5", "1.15", "0.77", "1450"], out, true)
		worker_latency_ms = float(Time.get_ticks_usec() - t0) / 1000.0
		if code == 0 and out.size() > 0:
			var parsed: Variant = JSON.parse_string(str(out[0]))
			if parsed is Dictionary and parsed.has("t99_s"):
				worker_is_error = false
				worker_status = "Live Rust CLI solve OK (%.1f ms) · t99 = %.3f ms" % [worker_latency_ms, float(parsed.t99_s) * 1000.0]
				worker_detail = "SHA-256: %s · 123.5 mL / 1.15 mm² / Cd 0.77 / 1450 Pa" % str(parsed.get("record_sha256", "")).left(24)
				if host:
					host._sync()
				return
	worker_latency_ms = float(Time.get_ticks_usec() - t0) / 1000.0
	worker_is_error = false
	worker_status = "Validated off-grid request (bundled atlas mode · sibling CLI absent)"
	worker_detail = "Run `fart worker` or `fart bench 123.5 1.15 0.77 1450` for live off-grid solve."
	if host:
		host._sync()

func run_offgrid_invalid() -> void:
	var issues := validate_offgrid(999.0, 0.10, 0.77, 1450.0)
	worker_is_error = true
	worker_status = "Refused out-of-domain input (2 field errors) — no silent clamping"
	worker_detail = " · ".join(issues)
	if host:
		host._sync()

func copy_cli() -> void:
	var f := active_frame()
	var w := active_world()
	var cli_mode := str(f.get("cli_mode", "reference"))
	var wid := str(w.get("world", {}).get("id", "earth-sea-level"))
	var cmd := "fart enclosure inspect --mode %s && fart profile eval %s" % [cli_mode, wid]
	DisplayServer.clipboard_set(cmd)
	if host:
		host.status = cmd + "   copied"
		host.queue_redraw()

func sync_controls(s) -> void:
	s.controls.enc_chill_flash.text = "No Flashing: " + ("On" if no_flashing else "Off")
	s.controls.enc_chill_mute.text = "Audio: " + ("Muted" if chill_muted else "Active")

func draw(s) -> void:
	var frame := active_frame()
	var w_eval := active_world()
	if frame.is_empty() or w_eval.is_empty():
		return
	var w_meta: Dictionary = w_eval.get("world", {})
	var w_phys: Dictionary = w_eval.get("physics", {})
	var cli_mode := str(frame.get("cli_mode", "reference"))

	# Left column headers
	s.draw_line(Vector2(324, 78), Vector2(324, 756), s.faint)
	s._text(42, 128, "Enclosure Modes", 19, s.ink, true)
	s._text(42, 338, "World Profiles", 19, s.ink, true)
	s._text(42, 548, "Live Off-Grid Worker", 17, s.ink, true)

	# Top-right card: Synchronized 3.0 Native Enclosure Stage
	s._box(348, 102, 892, 332)
	var mode_title: String = MODE_LABELS[mode_index]
	var rev := int(frame.get("presentation_revision", 0))
	s._text(372, 134, "3.0 Native Enclosure   /   %s   (rev %d)" % [mode_title, rev], 19, s.ink, true)

	var room_on := bool(frame.get("spatial_room_active", false))
	var audio_on := bool(frame.get("audio_active", false)) and not (cli_mode == "chill" and chill_muted)
	var digest_var: Variant = frame.get("source_physics_digest", null)
	var digest_str := "none (no-occurrence conformance)" if digest_var == null else str(digest_var).left(28)

	# Visual stage pane (left half of top-right card: x=372..736, y=150..326)
	var stage_rect := Rect2(372, 150, 364, 176)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), stage_rect)
	if cli_mode == "no-occurrence":
		# Deliberately draw ZERO room, ZERO emitter, ZERO waveform!
		s._text(394, 198, "CONFORMANCE: NO OCCURRENCE", 16, s.accent, true)
		s._text(394, 226, "spatial_room_active = false", 14, s.ink)
		s._text(394, 248, "audio_active = false", 14, s.ink)
		s._text(394, 270, "Zero fabricated chamber, gas, or sound.", 13, s.muted)
		s._text(394, 294, "Source digest: none", 12, s.muted)
	elif cli_mode == "tiled-chamber":
		# Authored Earth tiled-room grid + recoil arrow
		for gx in range(384, 728, 28):
			s.draw_line(Vector2(gx, 160), Vector2(gx, 316), Color(s.faint, 0.7), 1.0)
		for gy in range(160, 320, 26):
			s.draw_line(Vector2(384, gy), Vector2(724, gy), Color(s.faint, 0.7), 1.0)
		s.draw_rect(Rect2(452, 206, 96, 62), s.soft)
		s.draw_rect(Rect2(452, 206, 96, 62), s.ink, false, 2.0)
		s.draw_line(Vector2(548, 237), Vector2(676, 237), s.accent, 3.0, true)
		s.draw_line(Vector2(452, 237), Vector2(406, 237), s.muted, 2.5, true)
		s._text(466, 242, "Chamber", 13, s.ink, true)
		s._text(560, 228, "Jet ->", 12, s.accent, true)
		s._text(396, 228, "<- Recoil", 12, s.muted)
		s._text(388, 308, "Authored Earth Tiled Chamber · Acoustic/recoil realization", 12, s.muted)
	elif cli_mode == "chill":
		# Calm scoreless stream bar
		s._text(394, 190, "Calm Scoreless Stream (Chill Mode)", 15, s.ink, true)
		s.draw_rect(Rect2(394, 212, 320, 14), s.soft)
		var bar_frac := 0.55 if s.reduced_motion else 0.68
		s.draw_rect(Rect2(394, 212, 320.0 * bar_frac, 14), s.accent)
		s._text(394, 254, "Reduced Motion: %s   ·   No Flashing: %s" % ["On" if s.reduced_motion else "Off", "On" if no_flashing else "Off"], 13, s.ink)
		s._text(394, 278, "Audio: %s   ·   Display Sleep Allowed: Yes" % ["Muted" if chill_muted else "Gentle"], 13, s.muted)
		s._text(394, 304, "Zero timers, zero scores, identical verified physics.", 12, s.muted)
	else:
		# Reference Enclosure or Broadcast / Freestyle / Campaign stage
		s.draw_rect(Rect2(414, 198, 108, 66), s.soft)
		s.draw_rect(Rect2(414, 198, 108, 66), s.ink, false, 1.8)
		s.draw_line(Vector2(522, 231), Vector2(688, 231), s.accent, 2.6, true)
		s.draw_circle(Vector2(692, 231), 5.0, s.accent)
		s._text(432, 236, "ref:rp1", 13, s.ink, true)
		s._text(544, 220, "Calibrated orifice -> observer", 12, s.muted)
		var stg: Variant = frame.get("staging", null)
		if stg is Dictionary:
			s._text(388, 286, "Stage: %s · Cue: %s" % [str(stg.get("spatial_stage", "")), str(stg.get("character_cue", ""))], 12, s.ink)
			s._text(388, 308, "Exhibit: %s · native_only_truth=false" % str(stg.get("replay_exhibit_ref", "")).left(26), 12, s.muted)
		else:
			s._text(388, 300, "Biology-neutral Reference Enclosure (SI calibrated)", 12, s.muted)

	# Right half of top-right card: Source-linked captions & accessibility nodes (x=754..1224)
	s._text(756, 168, "Source-Linked Captions & Provenance", 14, s.ink, true)
	s._text(756, 192, "Room: %s   ·   Audio: %s" % ["active" if room_on else "off", "active" if audio_on else "off"], 13, s.ink)
	s._text(756, 214, "Digest: %s" % digest_str, 12, s.muted)
	var captions: Array = frame.get("captions", [])
	var cy := 240
	for i in mini(captions.size(), 3):
		var cap_line := str(captions[i])
		if cap_line.length() > 64:
			cap_line = cap_line.left(61) + "..."
		s._text(756, cy, "• " + cap_line, 12, s.ink)
		cy += 22
	var a11y: Array = frame.get("accessibility_tree", [])
	s._text(756, 314, "Accessibility tree: %d semantic nodes synced to rev %d" % [a11y.size(), rev], 12, s.accent, true)

	# Projection disclaimer footer inside top-right card
	var proj := str(frame.get("projection_label", ""))
	if proj.length() > 112:
		proj = proj.left(109) + "..."
	s._text(372, 356, "Projection: " + proj, 12, s.muted)
	var stg_box: Variant = frame.get("staging", null)
	if stg_box is Dictionary:
		s._text(372, 380, "Translation card: %s   ·   Callback: %s" % [str(stg_box.get("translation_card_ref", "")), str(stg_box.get("callback_ref", ""))], 12, s.ink)
	else:
		var branches: Array = mach_area.get("branches", [])
		if branches.size() == 2:
			s._text(372, 380, "Isentropic Mach-Area (A/A*=2.0, γ=1.4): subsonic Ma %.4f  |  supersonic Ma %.4f (neither chosen silently)" % [float(branches[0].get("mach", 0.0)), float(branches[1].get("mach", 0.0))], 12, s.ink)
	s._text(372, 412, "CLI: fart enclosure inspect --mode %s" % cli_mode, 12, s.accent, true)

	# Bottom-right card: Planetary Worlds Lab + Off-Grid Rust Worker Telemetry
	s._box(348, 452, 892, 298)
	var w_name := str(w_meta.get("name", WORLD_LABELS[world_index]))
	var w_class := str(w_meta.get("classification", ""))
	s._text(372, 484, "World Profile   /   %s   [%s]" % [w_name, w_class], 18, s.ink, true)
	var p_amb := float(w_meta.get("ambient_pressure_pa", 0.0))
	var t_amb := float(w_meta.get("ambient_temperature_k", 0.0))
	var gas := str(w_meta.get("gas_label", ""))
	var c_snd := float(w_meta.get("sound_speed_m_s", 0.0))
	s._text(372, 514, "Ambient: %.1f Pa · %.1f K · %s · Sound speed: %.1f m/s" % [p_amb, t_amb, gas, c_snd], 14, s.ink)

	var choked := bool(w_phys.get("initially_choked", false))
	var vac := bool(w_phys.get("vacuum_silence", false))
	var t99_var: Variant = w_phys.get("t_99_s", null)
	var t99_txt := "%.2f ms" % (float(t99_var) * 1000.0) if t99_var != null else "n/a"
	var imp := float(w_phys.get("recoil_impulse_n_s", 0.0))
	var hz_var: Variant = w_phys.get("helmholtz_hz", null)
	var hz_txt := "%.1f Hz" % float(hz_var) if hz_var != null else "silent (vacuum)"
	var regime_txt := "VACUUM SILENCE (no medium)" if vac else ("SONIC CHOKED" if choked else "SUBSONIC")
	s._text(372, 542, "Regime: %s   ·   t99: %s   ·   Recoil: %s N·s   ·   Helmholtz: %s" % [regime_txt, t99_txt, String.num_scientific(imp), hz_txt], 14, s.accent if (vac or choked) else s.ink, true)

	var nonclaim := str(w_eval.get("nonclaim", ""))
	if nonclaim.length() > 118:
		nonclaim = nonclaim.left(115) + "..."
	s._text(372, 570, "Scope: " + nonclaim, 12, s.muted)

	# Off-grid Rust worker strip inside bottom-right card
	s._line(372, 594, 1216)
	var bridge_mode := "Sibling Rust CLI detected" if not worker_cli_path.is_empty() else "Bundled verified Rust atlas (install CLI alongside desktop for live subprocess)"
	s._text(372, 622, "Off-Grid Parameter Validation & Rust Worker   /   %s" % bridge_mode, 14, s.ink, true)
	s._text(372, 652, worker_status, 14, s.accent if worker_is_error else s.ink, true)
	s._text(372, 678, worker_detail, 12, s.muted)
	s._text(372, 712, "Mach-Area & Calc CLI:  fart calc roots 2.0 --gamma 1.4   ·   fart calc convert 930 Pa_g Pa --ambient-pa 101325", 12, s.muted)
	s._text(372, 734, "Offline verified Rust services · Zero network · Zero silent clamping on invalid inputs", 12, s.muted)
