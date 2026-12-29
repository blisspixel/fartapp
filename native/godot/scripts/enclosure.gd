extends RefCounted
## Page 8: Multiverse Fundamental Constants Lab (Earth CODATA SI default),
## Playable real-physics soundboard (Humor changes the caption only,
## inside the Gear Settings panel), Native Reference Enclosure, and live
## off-atlas solves delegated directly via bounded argv to the sibling Rust core (`fart`).

const SUBTAB_LABELS = ["Constants", "Sounds", "Nozzle", "Enclosure"]
const ALLOWED_UNIVERSES = [
	"earth-standard",
	"mars-jezero",
	"moon-vacuum",
	"titan-cryo",
	"cern-lhc-beamline",
	"gamow-low-c",
	"heavy-gravity-super-earth",
	"hot-boltzmann-2x",
]
const ALLOWED_NOZZLES = [
	"earth-bench-de-laval",
	"shock-inside-bell",
	"sea-level-methalox-booster",
	"vacuum-methalox-upper",
	"iss-cold-gas-rcs",
	"mars-isru-co2-jet",
	"nuclear-thermal-h2",
	"cern-cryo-he-venturi",
]
const ALLOWED_VEHICLES = [
	"earth-leo-two-stage",
	"mars-ascent-vehicle",
	"lunar-ascent-stage",
	"silt-seed-hopper",
]
const ALLOWED_PLANETS = [
	"venus",
	"earth",
	"mars",
	"jupiter",
]
const NOZZLE_VIEW_LABELS = ["Cutaway", "Ascent", "Porkchop"]
const ALLOWED_SOUNDS = [
	"squeaker",
	"whoopee",
	"trombone",
	"bubble-tuba",
	"rocket-pfft",
	"stealth-poot",
]
const ALLOWED_VOICES = [
	"earth-sea-level",
	"everest-8849m",
	"mars-jezero",
	"titan-surface",
	"moon-vacuum",
]
const ALLOWED_GASES = [
	"air",
	"helium-he",
	"methane-ch4",
	"co2",
	"sf6",
]
const ALLOWED_UNIVERSE_FLAGS = [
	"--c",
	"--kb",
	"--h",
	"--g",
	"--na",
	"--ambient-pa",
	"--ambient-k",
	"--molar-mass",
	"--gamma",
	"--gravity",
	"--diameter",
	"--volume-ml",
	"--area-mm2",
	"--cd",
	"--overpressure-pa",
]
const MODE_LABELS = [
	"Reference",
	"Tiled Chamber",
	"No-Occurrence",
	"Chill Mode",
	"Broadcast",
	"Freestyle",
	"Campaign",
]
const ALLOWED_MODES = [
	"reference",
	"tiled-chamber",
	"no-occurrence",
	"chill",
	"broadcast",
	"freestyle",
	"campaign",
]

var bundle := {}
var modes := []
var worlds := []
var universes := []
var soundboard_presets := []
var voices := []
var gases := []
var nozzles := []
var nozzle_sweep_frames := []
var launches := []
var transfers := []
var orbital_missions := []
var escape_missions := []
var what_if_missions := []
var schlieren := []
var field_benchmarks := []
var acoustics_array := {}
var credibility := {}
var sensitivity := {}
var extremes := {}
var mach_area := {}
var sliders: Array[HSlider] = []

var subtab := 0 # 0 = Multiverse (Earth default), 1 = Sounds & Voices, 2 = De Laval Nozzle / Ascent / Porkchop, 3 = 3.0 Enclosure
var universe_index := 0 # 0 = earth-standard (CODATA SI default)
var sound_bank := 0 # 0 = 6 Fun Presets, 1 = 5 Planetary Voices
var sound_index := 0
var nozzle_view := 0 # 0 = De Laval Cutaway, 1 = Multi-Stage Ascent, 2 = Interplanetary Porkchop
var nozzle_index := 0
var nozzle_status := ""
var sweep_active := false
var sweep_index := 2
var live_p0_scale := 1.0
var live_nozzle_active := false
var live_nozzle_eval := {}
var live_nozzle_error := ""
var launch_index := 0
var transfer_index := 0
var mode_index := 0
var no_flashing := true
var chill_muted := false
var fun_anim_t := 0.0
var fun_anim_dur := 0.85
var fun_anim_active := false
var stage_layer_housing := true
var stage_layer_depth := true
var stage_layer_trace := true
var replay_mode := "idle"
var prev_sound_peaks: Array = []
var prev_sound_label := ""
var last_sound_key := ""

var worker_status := "Idle — select Valid Off-Grid Check or Test Invalid Input."
var worker_detail := "Verified continuous domain: 50..200 mL · 0.5..2.0 mm² · Cd 0.6..0.9 · 350..4200 Pa."
var worker_is_error := false
var live_offgrid_eval := {}
var host

func setup(studio) -> bool:
	host = studio
	if not FileAccess.file_exists("res://enclosure.json"):
		push_error("Missing res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	var fa := FileAccess.open("res://enclosure.json", FileAccess.READ)
	if fa == null or fa.get_length() > 24 * 1024 * 1024:
		if fa != null:
			fa.close()
		push_error("Unreadable or oversized res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	var raw_json: String = fa.get_as_text()
	fa.close()
	var parsed: Variant = JSON.parse_string(raw_json)
	if not (parsed is Dictionary):
		push_error("Corrupt res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	bundle = parsed
	var raw_modes: Variant = bundle.get("modes", null)
	var raw_worlds: Variant = bundle.get("worlds", null)
	var raw_mach: Variant = bundle.get("mach_area", null)
	var raw_univ: Variant = bundle.get("universes", null)
	var raw_sb: Variant = bundle.get("soundboard", null)
	var raw_voices_obj: Variant = bundle.get("voices", null)
	var raw_nozzles: Variant = bundle.get("nozzles", null)
	var raw_orb: Variant = bundle.get("orbital_missions", null)
	if not (raw_modes is Array) or not (raw_worlds is Array) or not (raw_mach is Dictionary):
		push_error("Invalid res://enclosure.json structure; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	if not (raw_univ is Array) or not (raw_sb is Dictionary) or not (raw_voices_obj is Dictionary) or not (raw_nozzles is Array):
		push_error("Missing multiverse/soundboard/voices/nozzles in res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	var raw_sb_presets: Variant = (raw_sb as Dictionary).get("presets", null)
	var raw_voice_list: Variant = (raw_voices_obj as Dictionary).get("voices", null)
	if not (raw_sb_presets is Array) or not (raw_voice_list is Array):
		push_error("Invalid soundboard/voices arrays in res://enclosure.json")
		studio.get_tree().quit(3)
		return false
	modes = raw_modes
	worlds = raw_worlds
	mach_area = raw_mach
	universes = raw_univ
	soundboard_presets = raw_sb_presets
	voices = raw_voice_list
	var raw_gases: Variant = bundle.get("gases", null)
	gases = raw_gases if raw_gases is Array else []
	nozzles = raw_nozzles
	var raw_sweep: Variant = bundle.get("nozzle_sweep", null)
	if raw_sweep is Dictionary:
		var raw_frames: Variant = (raw_sweep as Dictionary).get("frames", null)
		nozzle_sweep_frames = raw_frames if raw_frames is Array else []
	var raw_launches: Variant = bundle.get("launches", null)
	launches = raw_launches if raw_launches is Array else []
	var raw_transfers: Variant = bundle.get("transfers", null)
	transfers = raw_transfers if raw_transfers is Array else []
	orbital_missions = raw_orb if raw_orb is Array else []
	var raw_esc: Variant = bundle.get("escape_missions", null)
	escape_missions = raw_esc if raw_esc is Array else []
	var raw_wi: Variant = bundle.get("what_if_missions", null)
	what_if_missions = raw_wi if raw_wi is Array else []
	var raw_sch: Variant = bundle.get("schlieren", null)
	schlieren = raw_sch if raw_sch is Array else []
	var raw_fb: Variant = bundle.get("field_benchmarks", null)
	field_benchmarks = raw_fb if raw_fb is Array else []
	var raw_aa: Variant = bundle.get("acoustics_array", null)
	acoustics_array = raw_aa if raw_aa is Dictionary else {}
	var raw_cred: Variant = bundle.get("credibility", null)
	credibility = raw_cred if raw_cred is Dictionary else {}
	var raw_sens: Variant = bundle.get("sensitivity", null)
	sensitivity = raw_sens if raw_sens is Dictionary else {}
	var raw_ext: Variant = bundle.get("extremes", null)
	extremes = raw_ext if raw_ext is Dictionary else {}
	if modes.size() != 7 or worlds.size() != 7 or universes.size() < 8 or soundboard_presets.size() != 6 or voices.size() != 5 or gases.size() != 5 or nozzles.size() != 8:
		push_error("Rebuild res://enclosure.json with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false

	# Sub-tab switcher at top of Page 8 left column (4 tabs fitting comfortably left of x = 324 divider)
	for t in SUBTAB_LABELS.size():
		studio._btn(
			"enc_sub" + str(t),
			SUBTAB_LABELS[t],
			Rect2(32 + t * 71, 102, 68, 34),
			select_subtab.bind(t)
		)
		studio.controls["enc_sub" + str(t)].add_theme_font_size_override("font_size", 12)
		studio.controls["enc_sub" + str(t)].accessibility_name = "Switch Worlds section to " + SUBTAB_LABELS[t]

	# Sub-tab 0: 12 Universe & Fundamental Constant buttons (8 curated + 4 custom constant probes)
	for i in mini(universes.size(), 12):
		var u_entry: Variant = universes[i]
		var raw_lbl: String = str((u_entry as Dictionary).get("short_label", "Univ " + str(i))) if u_entry is Dictionary else ("Univ " + str(i))
		var lbl: String = _clip(raw_lbl, 22)
		studio._btn(
			"enc_univ" + str(i),
			lbl,
			Rect2(40 + (i % 2) * 134, 178 + floori(float(i) / 2.0) * 40, 126, 34),
			select_universe.bind(i)
		)
		studio.controls["enc_univ" + str(i)].accessibility_name = "Select universe " + _clip(raw_lbl, 48)
	studio._btn("enc_univ_reset", "Reset Earth SI", Rect2(40, 666, 126, 36), select_universe.bind(0))
	studio.controls.enc_univ_reset.accessibility_name = "Reset universe to Earth Sea Level CODATA SI default"
	studio._btn("enc_univ_copy", "Copy CLI", Rect2(174, 666, 126, 36), copy_cli)
	studio.controls.enc_univ_copy.accessibility_name = "Copy multiverse universe CLI command to clipboard"

	# Sub-tab 1: Bank switch (6 Fun Presets <-> 5 Planetary Voices) + 6 Sound buttons + Play + Audio + Copy CLI
	studio._btn("enc_snd_bank", "Switch: 5 World Voices", Rect2(40, 174, 260, 34), toggle_sound_bank)
	studio.controls.enc_snd_bank.add_theme_font_size_override("font_size", 13)
	studio.controls.enc_snd_bank.accessibility_name = "Switch between 6 Valve Soundboard Presets and 5 Planetary Acoustic Voices"
	for i in soundboard_presets.size():
		var p_entry: Variant = soundboard_presets[i]
		var raw_title: String = str((p_entry as Dictionary).get("fun_title", "Sound " + str(i))) if p_entry is Dictionary else ("Sound " + str(i))
		var title: String = _clip(raw_title, 24)
		studio._btn(
			"enc_snd" + str(i),
			title,
			Rect2(40, 218 + i * 44, 260, 38),
			play_soundboard.bind(i)
		)
		studio.controls["enc_snd" + str(i)].accessibility_name = "Play real-physics sound preset " + _clip(raw_title, 48)
	studio._btn("enc_snd_play", "Play Again", Rect2(40, 492, 152, 42), play_active_sound)
	studio.controls.enc_snd_play.accessibility_name = "Replay selected real-physics soundboard preset"
	studio._btn("enc_snd_audio", "Sound: Off", Rect2(200, 492, 100, 42), toggle_soundboard_audio)
	studio.controls.enc_snd_audio.add_theme_font_size_override("font_size", 13)
	studio.controls.enc_snd_audio.accessibility_name = "Toggle soundboard audio playback on or off"
	studio._btn("enc_snd_copy", "Copy CLI", Rect2(40, 544, 118, 36), copy_cli)
	studio.controls.enc_snd_copy.accessibility_name = "Copy acoustic soundboard CLI command to clipboard"
	studio._btn("enc_snd_stage", "Stage: Layered", Rect2(166, 544, 134, 36), toggle_soundboard_stage)
	studio.controls.enc_snd_stage.add_theme_font_size_override("font_size", 12)
	studio.controls.enc_snd_stage.accessibility_name = "Toggle layered acoustic instrument stage or plain schematic fallback"

	# Sub-tab 2: 3-Mode Propulsion Lab (De Laval Cutaway + Live P0/Pb Shock Slider | Multi-Stage Ascent | Porkchop)
	for mv in NOZZLE_VIEW_LABELS.size():
		studio._btn(
			"enc_noz_m" + str(mv),
			NOZZLE_VIEW_LABELS[mv],
			Rect2(40 + mv * 88, 150, 84, 30),
			select_nozzle_view.bind(mv)
		)
		studio.controls["enc_noz_m" + str(mv)].add_theme_font_size_override("font_size", 12)
		studio.controls["enc_noz_m" + str(mv)].accessibility_name = "Propulsion view " + NOZZLE_VIEW_LABELS[mv]
	for i in mini(nozzles.size(), 8):
		var n_entry: Variant = nozzles[i]
		var raw_nlbl: String = str((n_entry as Dictionary).get("short_label", "Nozzle " + str(i))) if n_entry is Dictionary else ("Nozzle " + str(i))
		var nlbl: String = _clip(raw_nlbl, 22)
		studio._btn(
			"enc_noz" + str(i),
			nlbl,
			Rect2(40 + (i % 2) * 134, 206 + floori(float(i) / 2.0) * 38, 126, 32),
			select_nozzle.bind(i)
		)
		studio.controls["enc_noz" + str(i)].add_theme_font_size_override("font_size", 12)
		studio.controls["enc_noz" + str(i)].accessibility_name = "Select De Laval nozzle " + _clip(raw_nlbl, 48)
	studio._btn("enc_noz_sweep", "Shock Sweep: Off", Rect2(40, 356, 260, 28), toggle_nozzle_sweep)
	studio.controls.enc_noz_sweep.add_theme_font_size_override("font_size", 12)
	studio.controls.enc_noz_sweep.accessibility_name = "Toggle interactive P0/Pb normal-shock pressure sweep"
	var sweep_slider := HSlider.new()
	sweep_slider.min_value = 0
	sweep_slider.max_value = maxi(nozzle_sweep_frames.size() - 1, 1)
	sweep_slider.step = 1
	sweep_slider.value = sweep_index
	sweep_slider.position = Vector2(40, 404)
	sweep_slider.size = Vector2(260, 22)
	sweep_slider.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	sweep_slider.accessibility_name = "Scrub nozzle chamber-to-ambient pressure ratio P0/Pb"
	sweep_slider.value_changed.connect(_on_sweep_slider)
	studio.add_child(sweep_slider)
	sliders.append(sweep_slider)
	var live_p0_slider := HSlider.new()
	live_p0_slider.min_value = 0.75
	live_p0_slider.max_value = 1.55
	live_p0_slider.step = 0.025
	live_p0_slider.value = 1.0
	live_p0_slider.position = Vector2(40, 452)
	live_p0_slider.size = Vector2(260, 22)
	live_p0_slider.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	live_p0_slider.accessibility_name = "Adjust off-atlas chamber pressure scale P0/P0_base for live Rust solver"
	live_p0_slider.value_changed.connect(_on_live_p0_slider)
	studio.add_child(live_p0_slider)
	sliders.append(live_p0_slider)
	studio._btn("enc_noz_live", "Live 1.125x P0", Rect2(40, 482, 174, 30), run_live_nozzle_default)
	studio.controls.enc_noz_live.add_theme_font_size_override("font_size", 12)
	studio.controls.enc_noz_live.accessibility_name = "Solve off-atlas nozzle pressure case through live Rust CLI"
	studio._btn("enc_noz_reset", "Atlas", Rect2(220, 482, 80, 30), reset_live_nozzle)
	studio.controls.enc_noz_reset.add_theme_font_size_override("font_size", 12)
	studio.controls.enc_noz_reset.accessibility_name = "Reset nozzle plate to prebaked atlas row"
	for li in mini(launches.size(), 4):
		var l_entry: Variant = launches[li]
		var raw_llbl: String = str((l_entry as Dictionary).get("short_label", "Vehicle " + str(li))) if l_entry is Dictionary else ("Vehicle " + str(li))
		studio._btn(
			"enc_noz_l" + str(li),
			_clip(raw_llbl, 24),
			Rect2(40, 206 + li * 42, 260, 36),
			select_launch.bind(li)
		)
		studio.controls["enc_noz_l" + str(li)].add_theme_font_size_override("font_size", 13)
		studio.controls["enc_noz_l" + str(li)].accessibility_name = "Select launch vehicle " + _clip(raw_llbl, 48)
	for ti in mini(transfers.size(), 2):
		var t_entry: Variant = transfers[ti]
		var raw_tlbl: String = str((t_entry as Dictionary).get("short_label", "Transfer " + str(ti))) if t_entry is Dictionary else ("Transfer " + str(ti))
		studio._btn(
			"enc_noz_t" + str(ti),
			_clip(raw_tlbl, 24),
			Rect2(40, 206 + ti * 44, 260, 38),
			select_transfer.bind(ti)
		)
		studio.controls["enc_noz_t" + str(ti)].add_theme_font_size_override("font_size", 13)
		studio.controls["enc_noz_t" + str(ti)].accessibility_name = "Select interplanetary transfer " + _clip(raw_tlbl, 48)
	studio._btn("enc_noz_copy", "Copy CLI", Rect2(40, 520, 260, 32), copy_cli)
	studio.controls.enc_noz_copy.accessibility_name = "Copy De Laval nozzle CLI command to clipboard"

	# Sub-tab 3: 7 3.0 Native Enclosure Modes + Off-Grid Validation + Chill comfort toggles
	for i in MODE_LABELS.size():
		studio._btn(
			"enc_mode" + str(i),
			MODE_LABELS[i],
			Rect2(40 + (i % 2) * 134, 178 + floori(float(i) / 2.0) * 40, 126, 34),
			select_mode.bind(i)
		)
		studio.controls["enc_mode" + str(i)].accessibility_name = "Enclosure mode " + MODE_LABELS[i]
	studio._btn("enc_offgrid_ok", "Valid Off-Grid Check", Rect2(40, 388, 260, 38), run_offgrid_valid)
	studio.controls.enc_offgrid_ok.accessibility_name = "Validate continuous off-grid request at 123.5 mL, 1.15 mm2, Cd 0.77, 1450 Pa"
	studio._btn("enc_offgrid_bad", "Test Invalid Input", Rect2(40, 434, 260, 38), run_offgrid_invalid)
	studio.controls.enc_offgrid_bad.accessibility_name = "Test out-of-domain input validation explanations"
	studio._btn("enc_chill_flash", "No Flashing: On", Rect2(40, 492, 126, 36), toggle_no_flashing)
	studio.controls.enc_chill_flash.accessibility_name = "Toggle Chill no-flashing safety mode"
	studio._btn("enc_chill_mute", "Audio: Active", Rect2(174, 492, 126, 36), toggle_chill_mute)
	studio.controls.enc_chill_mute.accessibility_name = "Mute or unmute enclosure audio output"
	studio._btn("enc_copy_cli", "Copy CLI", Rect2(40, 540, 260, 36), copy_cli)
	studio.controls.enc_copy_cli.accessibility_name = "Copy reference enclosure CLI command to clipboard"
	return true

func select_subtab(idx: int) -> void:
	subtab = clampi(idx, 0, SUBTAB_LABELS.size() - 1)
	fun_anim_active = false
	fun_anim_t = 0.0
	if host:
		host.speaker.stop()
		host.status = ""
		host._sync()

func select_universe(idx: int) -> void:
	universe_index = clampi(idx, 0, universes.size() - 1)
	if host:
		host._sync()

func select_mode(idx: int) -> void:
	mode_index = clampi(idx, 0, modes.size() - 1)
	if host:
		host._sync()

func select_nozzle(idx: int) -> void:
	nozzle_index = clampi(idx, 0, maxi(nozzles.size() - 1, 0))
	sweep_active = false
	live_nozzle_active = false
	live_nozzle_error = ""
	live_p0_scale = 1.0
	if sliders.size() > 1:
		sliders[1].set_value_no_signal(1.0)
	if host:
		host._sync()

func select_nozzle_view(idx: int) -> void:
	nozzle_view = clampi(idx, 0, NOZZLE_VIEW_LABELS.size() - 1)
	if host:
		host._sync()

func toggle_nozzle_sweep() -> void:
	if nozzle_sweep_frames.is_empty():
		return
	sweep_active = not sweep_active
	if sweep_active:
		live_nozzle_active = false
	if host:
		host._sync()

func _on_sweep_slider(val: float) -> void:
	if nozzle_sweep_frames.is_empty():
		return
	sweep_index = clampi(int(round(val)), 0, nozzle_sweep_frames.size() - 1)
	sweep_active = true
	live_nozzle_active = false
	if host:
		host._sync()

static func _is_valid_env_rust_bin(cand: String) -> bool:
	var c: String = cand.strip_edges()
	if c.is_empty():
		return false
	if c.begins_with("\\\\") or c.begins_with("//"):
		return false
	var exe_name: String = "fart.exe" if OS.get_name() == "Windows" else "fart"
	if OS.get_name() == "Windows":
		var norm_w: String = c.replace("/", "\\")
		var parts_w := norm_w.split("\\")
		if c.length() < 3 or c[1] != ":" or (c[2] != "\\" and c[2] != "/"):
			return false
		for seg in parts_w:
			if seg == "..":
				return false
	else:
		if not c.begins_with("/"):
			return false
		for seg in c.split("/"):
			if seg == "..":
				return false
	return c.get_file().to_lower() == exe_name.to_lower()

func _probe_rust_binary(cand: String) -> bool:
	if cand.is_empty() or not FileAccess.file_exists(cand) or DirAccess.dir_exists_absolute(cand):
		return false
	var out := []
	var rc: int = OS.execute(cand, PackedStringArray(["version"]), out, false)
	if rc != 0 or out.is_empty():
		return false
	return str(out[0]).strip_edges().begins_with("fart v")

func _find_rust_binary() -> String:
	var exe_name: String = "fart.exe" if OS.get_name() == "Windows" else "fart"
	var candidates: Array[String] = []
	var exe_dir: String = OS.get_executable_path().get_base_dir()
	if not exe_dir.is_empty():
		candidates.append(exe_dir.path_join(exe_name))
		candidates.append(exe_dir.path_join("../cli/" + exe_name))
		candidates.append(exe_dir.path_join("../../../../cli/" + exe_name))
	var env_bin: String = OS.get_environment("FART_BIN").strip_edges()
	if _is_valid_env_rust_bin(env_bin):
		candidates.append(env_bin)
	var home_dir: String = OS.get_environment("HOME").strip_edges()
	if not home_dir.is_empty():
		candidates.append(home_dir.path_join(".local/bin/" + exe_name))
	if OS.has_feature("editor"):
		var proj_dir: String = ProjectSettings.globalize_path("res://")
		if not proj_dir.is_empty():
			candidates.append(proj_dir.path_join("../../target/release/" + exe_name))
			candidates.append(proj_dir.path_join("../../target/debug/" + exe_name))
	for cand in candidates:
		if _probe_rust_binary(cand):
			return cand
	return ""

func _execute_rust_json(argv: PackedStringArray, expected_schema: String) -> Dictionary:
	var bin_path: String = _find_rust_binary()
	if bin_path.is_empty():
		return {"_error": "Live Rust binary (`fart`) not found beside app or via FART_BIN."}
	var output := []
	var rc: int = OS.execute(bin_path, argv, output, false)
	if rc != 0 or output.is_empty():
		return {"_error": "Live Rust solver returned exit code %d." % rc}
	var raw_text: String = str(output[0]).strip_edges()
	if raw_text.is_empty() or raw_text.length() > 2_097_152:
		return {"_error": "Live Rust solver returned empty or oversized JSON."}
	var parsed: Variant = JSON.parse_string(raw_text)
	if not (parsed is Dictionary):
		return {"_error": "Live Rust solver returned malformed JSON."}
	var doc: Dictionary = parsed
	if not expected_schema.is_empty() and str(doc.get("schema", "")) != expected_schema:
		return {"_error": "Unexpected solver schema: " + str(doc.get("schema", ""))}
	var sha: String = str(doc.get("record_sha256", ""))
	if sha.length() != 64:
		return {"_error": "Live Rust response missing 64-hex record_sha256."}
	return doc

func _on_live_p0_slider(val: float) -> void:
	live_p0_scale = clampf(val, 0.75, 1.55)
	if absf(live_p0_scale - 1.0) < 0.005:
		reset_live_nozzle()
		return
	run_live_nozzle_offatlas(live_p0_scale)

func run_live_nozzle_default() -> void:
	run_live_nozzle_offatlas(1.125 if absf(live_p0_scale - 1.0) < 0.005 else live_p0_scale)

func reset_live_nozzle() -> void:
	live_nozzle_active = false
	live_nozzle_eval = {}
	live_nozzle_error = ""
	live_p0_scale = 1.0
	if sliders.size() > 1:
		sliders[1].set_value_no_signal(1.0)
	if host:
		host.status = "Returned to prebaked atlas nozzle row."
		host._sync()

func run_live_nozzle_offatlas(p0_scale: float = 1.125) -> bool:
	var idx: int = clampi(nozzle_index, 0, maxi(nozzles.size() - 1, 0))
	if idx >= nozzles.size() or not (nozzles[idx] is Dictionary):
		return false
	var base: Dictionary = nozzles[idx]
	var sp: Dictionary = base.get("spec", {}) if base.get("spec", null) is Dictionary else {}
	var nid: String = _safe_token(str(sp.get("id", "earth-bench-de-laval")), ALLOWED_NOZZLES, "earth-bench-de-laval")
	var base_p0: float = maxf(_num(sp, "chamber_pressure_pa", 120000.0), 1000.0)
	var scale: float = clampf(p0_scale, 0.75, 1.55)
	if absf(scale - 1.0) < 0.005:
		scale = 1.125
	var target_p0: float = base_p0 * scale
	var res: Dictionary = _execute_rust_json(
		PackedStringArray(["propulsion", "nozzle", nid, "--chamber-pa", "%.3f" % target_p0]),
		"fart.propulsion-nozzle/v1"
	)
	if res.has("_error"):
		live_nozzle_active = false
		live_nozzle_error = str(res._error)
		if host:
			host.status = live_nozzle_error
			host._sync()
		return false
	live_p0_scale = scale
	if sliders.size() > 1:
		sliders[1].set_value_no_signal(scale)
	sweep_active = false
	live_nozzle_eval = res
	live_nozzle_active = true
	live_nozzle_error = ""
	if host:
		var sha: String = str(res.get("record_sha256", ""))
		host.status = "Solved off-atlas via live Rust core (%s · SHA %s)." % [nid, sha.left(12)]
		if host.has_method("_announce"):
			host._announce("Live off-atlas nozzle solved for %s" % nid)
		host._sync()
	return true

func nozzle_scope_line() -> String:
	return "Scope: quasi-1D ideal-gas + adiabatic shock + Redlich-Kwong audit + 2-body Keplerian transfer (simulation only)."

func select_launch(idx: int) -> void:
	launch_index = clampi(idx, 0, maxi(launches.size() - 1, 0))
	if host:
		host._sync()

func select_transfer(idx: int) -> void:
	transfer_index = clampi(idx, 0, maxi(transfers.size() - 1, 0))
	if host:
		host._sync()

func slider_visible() -> bool:
	return subtab == 2 and nozzle_view == 0 and not nozzle_sweep_frames.is_empty()

func toggle_sound_bank() -> void:
	sound_bank = (sound_bank + 1) % 3
	sound_index = 0
	fun_anim_active = false
	fun_anim_t = 0.0
	if host:
		host.speaker.stop()
		match sound_bank:
			0:
				host.status = "Switched to 6 Two-Mass Valve Soundboard Presets."
			1:
				host.status = "Switched to 5 Planetary Voices (Earth, Everest, Mars, Titan, Moon Vacuum)."
			_:
				host.status = "Switched to 5 Real-Gas Voices (Air, Helium-4, CH4, CO2, SF6)."
		if host.has_method("_announce"):
			host._announce(host.status)
		host._sync()

func toggle_no_flashing() -> void:
	no_flashing = not no_flashing
	if host:
		host._sync()

func toggle_chill_mute() -> void:
	chill_muted = not chill_muted
	if chill_muted and host:
		host.speaker.stop()
	if host:
		host._sync()

func toggle_soundboard_audio() -> void:
	if not host:
		return
	if chill_muted:
		chill_muted = false
		if not host.sound:
			host._audio()
		else:
			host.status = "Audio active — click any sound preset to listen."
			host._sync()
		return
	host._audio()

func active_frame() -> Dictionary:
	if mode_index >= 0 and mode_index < modes.size() and modes[mode_index] is Dictionary:
		return modes[mode_index]
	return {}

func active_universe() -> Dictionary:
	if universe_index >= 0 and universe_index < universes.size() and universes[universe_index] is Dictionary:
		return universes[universe_index]
	return {}

func active_sound_list() -> Array:
	match sound_bank:
		1:
			return voices
		2:
			return gases
		_:
			return soundboard_presets

func active_sound() -> Dictionary:
	var lst: Array = active_sound_list()
	if sound_index >= 0 and sound_index < lst.size() and lst[sound_index] is Dictionary:
		return lst[sound_index]
	return {}

func active_nozzle() -> Dictionary:
	if live_nozzle_active and not live_nozzle_eval.is_empty():
		return live_nozzle_eval
	if sweep_active and sweep_index >= 0 and sweep_index < nozzle_sweep_frames.size() and nozzle_sweep_frames[sweep_index] is Dictionary:
		return nozzle_sweep_frames[sweep_index]
	if nozzle_index >= 0 and nozzle_index < nozzles.size() and nozzles[nozzle_index] is Dictionary:
		return nozzles[nozzle_index]
	return {}

func active_launch() -> Dictionary:
	if launch_index >= 0 and launch_index < launches.size() and launches[launch_index] is Dictionary:
		return launches[launch_index]
	return {}

func active_transfer() -> Dictionary:
	if transfer_index >= 0 and transfer_index < transfers.size() and transfers[transfer_index] is Dictionary:
		return transfers[transfer_index]
	return {}

func effective_stage_layers(s) -> Dictionary:
	var hc: bool = bool(s != null and int(s.scheme) == 3)
	var housing: bool = stage_layer_housing and not hc
	var depth: bool = stage_layer_depth and not hc
	var trace: bool = stage_layer_trace and not hc
	return {
		"housing": housing,
		"depth": depth,
		"trace": trace,
		"layered": housing or depth or trace,
		"plain_fallback": hc or not (housing or depth or trace),
		"high_contrast": hc,
	}

func set_stage_layers(housing: bool, depth: bool, trace: bool) -> void:
	stage_layer_housing = housing
	stage_layer_depth = depth
	stage_layer_trace = trace
	if host:
		host._sync()

func toggle_stage_layer(layer_name: String) -> bool:
	match layer_name:
		"housing":
			stage_layer_housing = not stage_layer_housing
		"depth":
			stage_layer_depth = not stage_layer_depth
		"trace":
			stage_layer_trace = not stage_layer_trace
		_:
			return false
	if host:
		host._sync()
	return true

func toggle_soundboard_stage() -> void:
	var any_on: bool = stage_layer_housing or stage_layer_depth or stage_layer_trace
	set_stage_layers(not any_on, not any_on, not any_on)
	if host:
		var lbl := "Stage: Layered instrument view" if not any_on else "Stage: Plain schematic fallback"
		host.status = lbl + " (identical audio, physics, and SHA-256 digest)."
		if host.has_method("_announce"):
			host._announce(lbl)
		host._sync()

func replay_clock_mode() -> String:
	return replay_mode

func replay_clock_state(s) -> Dictionary:
	var p: Dictionary = active_sound()
	var is_vac: bool = bool(p.get("vacuum_silence", false))
	var dur_s: float = maxf(fun_anim_dur, 0.08)
	var dur_ms: float = dur_s * 1000.0
	if is_vac:
		return {
			"mode": "silent-vacuum",
			"progress": -1.0,
			"elapsed_ms": 0.0,
			"duration_ms": dur_ms,
			"animate_rings": false,
			"label": "SILENT: NO ACOUSTIC MEDIUM (-144.0 dBFS)",
		}
	var audio_ready: bool = bool(s != null and s.sound) and not chill_muted
	if s != null and bool(s.reduced_motion):
		var a_lbl := "AUDIO ACTIVE" if audio_ready else "AUDIO MUTED"
		return {
			"mode": "static-reduced-motion",
			"progress": -1.0,
			"elapsed_ms": 0.0,
			"duration_ms": dur_ms,
			"animate_rings": false,
			"label": "STATIC VIEW (REDUCED MOTION) - " + a_lbl,
		}
	if replay_mode == "audio-est" and audio_ready and fun_anim_active:
		var pos_s: float = fun_anim_t
		if s != null and s.speaker != null and s.speaker.playing:
			pos_s = maxf(s.speaker.get_playback_position(), 0.0)
		var prog: float = clampf(pos_s / dur_s, 0.0, 1.0)
		return {
			"mode": "audio-est",
			"progress": prog,
			"elapsed_ms": clampf(pos_s * 1000.0, 0.0, dur_ms),
			"duration_ms": dur_ms,
			"animate_rings": true,
			"label": "EST. AUDIO CLOCK: %.0f / %.0f ms" % [clampf(pos_s * 1000.0, 0.0, dur_ms), dur_ms],
		}
	if replay_mode == "viewer-preview" and fun_anim_active:
		var prog_v: float = clampf(fun_anim_t / dur_s, 0.0, 1.0)
		var el_ms: float = clampf(fun_anim_t * 1000.0, 0.0, dur_ms)
		return {
			"mode": "viewer-preview",
			"progress": prog_v,
			"elapsed_ms": el_ms,
			"duration_ms": dur_ms,
			"animate_rings": true,
			"label": "VIEWER PREVIEW (MUTED): %.0f / %.0f ms" % [el_ms, dur_ms],
		}
	var ready_lbl := "READY - AUDIO ON" if audio_ready else "READY - AUDIO MUTED (PREVIEW ONLY)"
	return {
		"mode": "idle",
		"progress": -1.0,
		"elapsed_ms": 0.0,
		"duration_ms": dur_ms,
		"animate_rings": false,
		"label": ready_lbl,
	}

func soundboard_parity_snapshot() -> Dictionary:
	var p: Dictionary = active_sound()
	var raw_peaks: Variant = p.get("waveform_peaks", [])
	var peaks_arr: Array = raw_peaks if raw_peaks is Array else []
	return {
		"id": str(p.get("id", "")),
		"wav_sha256": str(p.get("wav_sha256", "")),
		"record_sha256": str(p.get("record_sha256", "")),
		"fundamental_hz": _num(p, "fundamental_hz", 0.0),
		"intersample_true_peak_dbfs": _num(p, "intersample_true_peak_dbfs", -144.0),
		"vacuum_silence": bool(p.get("vacuum_silence", false)),
		"peak_count": peaks_arr.size(),
		"fun_caption": str(p.get("fun_caption", "")),
		"science_caption": str(p.get("science_caption", "")),
	}

func play_soundboard(idx: int) -> void:
	var lst: Array = active_sound_list()
	if lst.is_empty():
		return
	var prev_p: Dictionary = active_sound()
	var next_idx: int = clampi(idx, 0, lst.size() - 1)
	var next_key := "%d:%d" % [sound_bank, next_idx]
	if next_key != last_sound_key and not prev_p.is_empty() and not bool(prev_p.get("vacuum_silence", false)):
		var prev_raw: Variant = prev_p.get("waveform_peaks", [])
		if prev_raw is Array and not (prev_raw as Array).is_empty():
			prev_sound_peaks = (prev_raw as Array).duplicate()
			prev_sound_label = str(prev_p.get("fun_title", prev_p.get("id", ""))) if (host and host.humor) else str(prev_p.get("science_title", prev_p.get("id", "")))
	sound_index = next_idx
	last_sound_key = next_key
	if host and host.has_method("_announce") and sound_index < lst.size() and lst[sound_index] is Dictionary:
		var p: Dictionary = lst[sound_index]
		var lbl := str(p.get("fun_title", "Sound")) if host.humor else str(p.get("science_title", "Preset"))
		host._announce("Selected sound preset: " + lbl)
	play_active_sound()

func play_active_sound() -> void:
	var preset: Dictionary = active_sound()
	if preset.is_empty() or not host:
		return
	fun_anim_t = 0.0
	var sr_f: float = clampf(_num(preset, "sample_rate_hz", 48000.0), 8000.0, 96000.0)
	var samp_f: float = _num(preset, "samples", 0.0)
	fun_anim_dur = clampf(samp_f / sr_f, 0.08, 4.0) if samp_f > 0.0 else 0.85
	var is_vac: bool = bool(preset.get("vacuum_silence", false))
	var audio_ready: bool = bool(host.sound) and not chill_muted
	var is_reduced: bool = bool(host.reduced_motion)
	if is_vac:
		host.speaker.stop()
		fun_anim_active = false
		replay_mode = "silent-vacuum"
		prev_sound_peaks = []
		prev_sound_label = ""
		host.status = "Lunar Vacuum: exact digital silence (-144.0 dBFS, zero acoustic medium)."
	elif not audio_ready:
		host.speaker.stop()
		if is_reduced:
			fun_anim_active = false
			replay_mode = "static-reduced-motion"
			host.status = "Audio muted (reduced motion static comparison; click Sound: Off or press M to listen)."
		else:
			fun_anim_active = true
			replay_mode = "viewer-preview"
			host.status = "Viewer preview (audio muted) - click Sound: Off or press M to hear the synthesized sound."
	else:
		var raw_b64_v: Variant = preset.get("pcm_base64", null)
		var raw_b64: String = raw_b64_v if raw_b64_v is String else ""
		var loaded_audio := false
		if raw_b64.length() > 0 and raw_b64.length() <= 2_097_152:
			var pcm: PackedByteArray = Marshalls.base64_to_raw(raw_b64)
			if pcm.size() >= 2 and (pcm.size() % 2) == 0:
				var clip := AudioStreamWAV.new()
				clip.format = AudioStreamWAV.FORMAT_16_BITS
				clip.mix_rate = int(sr_f)
				clip.data = pcm
				if samp_f <= 0.0:
					fun_anim_dur = clampf(float(pcm.size() / 2) / sr_f, 0.08, 4.0)
				host.speaker.stop()
				host.speaker.stream = clip
				host.speaker.play()
				loaded_audio = true
				var allow: Array = ALLOWED_GASES if sound_bank == 2 else (ALLOWED_VOICES if sound_bank == 1 else ALLOWED_SOUNDS)
				var safe_id: String = _safe_token(str(preset.get("id", allow[0])), allow, allow[0])
				host.status = "Playing %.1f kHz real-physics synthesis (%s)." % [sr_f / 1000.0, safe_id]
		if is_reduced:
			fun_anim_active = false
			replay_mode = "static-reduced-motion"
		elif loaded_audio:
			fun_anim_active = true
			replay_mode = "audio-est"
		else:
			fun_anim_active = true
			replay_mode = "viewer-preview"
	host._sync()

func tick(delta: float) -> void:
	if not fun_anim_active:
		return
	if host and host.reduced_motion:
		fun_anim_active = false
		replay_mode = "static-reduced-motion"
		host.queue_redraw()
		return
	if replay_mode == "silent-vacuum":
		fun_anim_active = false
		if host:
			host.queue_redraw()
		return
	# Never slow down a live audio playhead: audio-est tracks playback position
	# or real-time wall elapsed bounds; viewer-preview runs at 1.0x preview time.
	fun_anim_t += delta
	var done_audio: bool = (
		replay_mode == "audio-est"
		and host != null
		and host.speaker != null
		and not host.speaker.playing
		and fun_anim_t >= maxf(fun_anim_dur, 0.12)
	)
	if done_audio or fun_anim_t >= maxf(fun_anim_dur + 0.18, 0.45):
		fun_anim_t = 0.0
		fun_anim_active = false
		replay_mode = "idle"
	if host:
		host.queue_redraw()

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
	var issues := validate_offgrid(123.5, 1.15, 0.77, 1450.0)
	if not issues.is_empty():
		worker_is_error = true
		worker_status = "Input rejected: " + " · ".join(issues)
		if host:
			host._sync()
		return
	var res: Dictionary = _execute_rust_json(
		PackedStringArray(["bench", "123.5", "1.15", "0.77", "1450"]),
		"fart.bench/v1"
	)
	if not res.has("_error"):
		live_offgrid_eval = res
		worker_is_error = false
		var sha: String = str(res.get("record_sha256", ""))
		var t99_ms: float = _num(res, "t99_s", 0.0) * 1000.0
		worker_status = "Live Rust solve OK: t99 = %.2f ms · SHA-256 %s" % [t99_ms, sha.left(16)]
		worker_detail = "123.5 mL · 1.15 mm² · Cd 0.77 · 1450 Pa via sibling Rust binary (`fart bench`)"
	else:
		live_offgrid_eval = {}
		worker_is_error = false
		worker_status = "Off-grid domain check OK (123.5 mL · 1.15 mm² · Cd 0.77 · 1450 Pa)"
		worker_detail = "Run via CLI or worker:  fart bench 123.5 1.15 0.77 1450   |   fart worker"
	if host:
		host._sync()

func run_offgrid_invalid() -> void:
	var issues := validate_offgrid(999.0, 0.10, 0.77, 1450.0)
	worker_is_error = true
	worker_status = "Refused out-of-domain input (%d field errors) — zero silent clamping" % issues.size()
	worker_detail = " · ".join(issues)
	if host:
		host._sync()

func _safe_token(raw: String, allowlist: Array, fallback: String) -> String:
	return raw if raw in allowlist else fallback

func _safe_float_token(raw: String) -> String:
	if raw.is_empty() or raw.length() > 32 or not raw.is_valid_float():
		return ""
	var fv: float = float(raw)
	if not is_finite(fv):
		return ""
	for ch_i in raw.length():
		var c: String = raw.substr(ch_i, 1)
		if not ("0123456789eE.+-".contains(c)):
			return ""
	return raw

func _safe_universe_cli(ev: Dictionary) -> String:
	var u_meta: Dictionary = ev.get("universe", {}) if ev.get("universe", null) is Dictionary else {}
	var uid: String = _safe_token(str(u_meta.get("id", "earth-standard")), ALLOWED_UNIVERSES, "earth-standard")
	var parts: Array[String] = ["fart", "universe", "eval", uid]
	var raw_ex_v: Variant = ev.get("cli_example", null)
	var raw_example: String = (raw_ex_v as String).left(512) if raw_ex_v is String else ""
	var toks: PackedStringArray = raw_example.split(" ", false)
	var tok_limit: int = mini(toks.size(), 64)
	var k: int = 4
	while k + 1 < tok_limit and parts.size() < 24:
		var flg: String = toks[k]
		var safe_val: String = _safe_float_token(toks[k + 1])
		if flg in ALLOWED_UNIVERSE_FLAGS and not safe_val.is_empty():
			parts.append(flg)
			parts.append(safe_val)
		k += 2
	return " ".join(parts)

func copy_cli() -> void:
	var cmd: String = "fart universe eval earth-standard"
	if subtab == 0:
		cmd = _safe_universe_cli(active_universe())
	elif subtab == 1:
		if sound_bank == 1:
			cmd = "fart universe voices"
		elif sound_bank == 2:
			cmd = "fart universe gases"
		else:
			var p: Dictionary = active_sound()
			var pid: String = str(p.get("id", "whoopee"))
			cmd = "fart quick --preset %s --format json" % _safe_token(pid, ALLOWED_SOUNDS, "whoopee")
	elif subtab == 2:
		if nozzle_view == 1:
			var lv: Dictionary = active_launch()
			var veh: Dictionary = lv.get("vehicle", {}) if lv.get("vehicle", null) is Dictionary else {}
			var vid: String = _safe_token(str(veh.get("id", "earth-leo-two-stage")), ALLOWED_VEHICLES, "earth-leo-two-stage")
			cmd = "fart propulsion launch %s" % vid
		elif nozzle_view == 2:
			var tr: Dictionary = active_transfer()
			var fp: Dictionary = tr.get("from_planet", {}) if tr.get("from_planet", null) is Dictionary else {}
			var tp: Dictionary = tr.get("to_planet", {}) if tr.get("to_planet", null) is Dictionary else {}
			var fid: String = _safe_token(str(fp.get("id", "earth")), ALLOWED_PLANETS, "earth")
			var tid: String = _safe_token(str(tp.get("id", "mars")), ALLOWED_PLANETS, "mars")
			cmd = "fart propulsion transfer %s %s" % [fid, tid]
		elif sweep_active:
			cmd = "fart propulsion sweep shock-inside-bell --steps 9"
		else:
			var nz: Dictionary = active_nozzle()
			var nspec: Dictionary = nz.get("spec", {}) if nz.get("spec", null) is Dictionary else {}
			var nid: String = _safe_token(str(nspec.get("id", "earth-bench-de-laval")), ALLOWED_NOZZLES, "earth-bench-de-laval")
			if live_nozzle_active:
				cmd = "fart propulsion nozzle %s --chamber-pa %.3f" % [nid, _num(nspec, "chamber_pressure_pa", 120000.0)]
			else:
				cmd = "fart propulsion nozzle %s" % nid
	else:
		var f: Dictionary = active_frame()
		var cli_mode: String = _safe_token(str(f.get("cli_mode", "reference")), ALLOWED_MODES, "reference")
		cmd = "fart enclosure inspect --mode %s" % cli_mode
	DisplayServer.clipboard_set(cmd)
	if host:
		host.status = cmd + "   copied"
		host.queue_redraw()

func control_visible(id: String) -> bool:
	if id.begins_with("enc_sub"):
		return true
	if subtab == 0:
		return id.begins_with("enc_univ")
	if subtab == 1:
		if id == "enc_snd5" and sound_bank != 0:
			return false
		return id.begins_with("enc_snd")
	if subtab == 2:
		if id.begins_with("enc_noz_m") or id == "enc_noz_copy":
			return true
		if nozzle_view == 0:
			return (
				id == "enc_noz_live"
				or (id.begins_with("enc_noz") and not id.begins_with("enc_noz_l") and not id.begins_with("enc_noz_t"))
			)
		if nozzle_view == 1:
			return id.begins_with("enc_noz_l") and id != "enc_noz_live"
		return id.begins_with("enc_noz_t")
	return id.begins_with("enc_mode") or id in ["enc_offgrid_ok", "enc_offgrid_bad", "enc_chill_flash", "enc_chill_mute", "enc_copy_cli"]

func control_active(id: String) -> bool:
	if id == "enc_sub" + str(subtab):
		return true
	if subtab == 0 and id == "enc_univ" + str(universe_index):
		return true
	if subtab == 1 and id == "enc_snd" + str(sound_index):
		return true
	if subtab == 2:
		if id == "enc_noz_m" + str(nozzle_view):
			return true
		if nozzle_view == 0:
			if live_nozzle_active:
				return id == "enc_noz_live"
			if sweep_active:
				return id == "enc_noz_sweep"
			return id == "enc_noz" + str(nozzle_index)
		if nozzle_view == 1:
			return id == "enc_noz_l" + str(launch_index)
		return id == "enc_noz_t" + str(transfer_index)
	if subtab == 3 and id == "enc_mode" + str(mode_index):
		return true
	return false

func sync_controls(s) -> void:
	s.controls.enc_chill_flash.text = "No Flashing: " + ("On" if no_flashing else "Off")
	s.controls.enc_chill_flash.accessibility_name = "Chill no-flashing safety mode: " + ("on" if no_flashing else "off")
	s.controls.enc_chill_mute.text = "Audio: " + ("Muted" if chill_muted else "Active")
	s.controls.enc_chill_mute.accessibility_name = "Enclosure audio output: " + ("muted" if chill_muted else "active")
	var audio_ready: bool = bool(s.sound) and not chill_muted
	s.controls.enc_snd_audio.text = "Sound: " + ("On" if audio_ready else "Off")
	s.controls.enc_snd_audio.accessibility_name = "Soundboard audio " + ("on" if audio_ready else "off")
	match sound_bank:
		0:
			s.controls.enc_snd_bank.text = "Bank: Valve Presets (6) ->"
		1:
			s.controls.enc_snd_bank.text = "Bank: World Voices (5) ->"
		_:
			s.controls.enc_snd_bank.text = "Bank: 5 Real Gases ->"
	s.controls.enc_snd_bank.accessibility_name = s.controls.enc_snd_bank.text
	var lst: Array = active_sound_list()
	for i in 6:
		var btn: Button = s.controls["enc_snd" + str(i)]
		if i < lst.size() and lst[i] is Dictionary:
			var p: Dictionary = lst[i]
			var label: String = str(p.get("fun_title", "Sound")) if s.humor else str(p.get("science_title", "Preset"))
			btn.text = _clip(label, 24)
			btn.accessibility_name = ("Play sound preset " if s.humor else "Synthesize acoustic preset ") + _clip(label, 48)
		else:
			btn.accessibility_name = "Unused preset slot"
	s.controls.enc_snd_play.text = "Audition" if s.humor else "Synthesize"
	s.controls.enc_snd_play.accessibility_name = "Audition the selected acoustic preset" if s.humor else "Synthesize the selected acoustic preset"
	if s.controls.has("enc_snd_stage"):
		var eff: Dictionary = effective_stage_layers(s)
		if bool(eff.get("high_contrast", false)):
			s.controls.enc_snd_stage.text = "Stage: Plain (HC)"
		elif bool(eff.get("layered", false)):
			s.controls.enc_snd_stage.text = "Stage: Layered"
		else:
			s.controls.enc_snd_stage.text = "Stage: Plain"
		s.controls.enc_snd_stage.accessibility_name = "Acoustic instrument stage mode: " + s.controls.enc_snd_stage.text
	if s.controls.has("enc_noz_live"):
		s.controls.enc_noz_live.text = "Live %.3fx P0" % (1.125 if absf(live_p0_scale - 1.0) < 0.005 else live_p0_scale)
		s.controls.enc_noz_live.accessibility_name = "Solve off-atlas nozzle pressure at " + s.controls.enc_noz_live.text
	if s.controls.has("enc_noz_sweep"):
		if sweep_active and not nozzle_sweep_frames.is_empty():
			var sf: Dictionary = active_nozzle()
			var pr_v: float = _num(sf, "pressure_ratio_p0_over_pb", 1.0)
			s.controls.enc_noz_sweep.text = "Sweep ON · P0/Pb = %s" % _sci(pr_v)
		else:
			s.controls.enc_noz_sweep.text = "Shock Sweep: Drag P0/Pb"
		s.controls.enc_noz_sweep.accessibility_name = s.controls.enc_noz_sweep.text

func _num(d: Dictionary, key: String, fallback: float = 0.0) -> float:
	var v: Variant = d.get(key, null)
	if (v is int or v is float) and is_finite(float(v)):
		return float(v)
	return fallback

func _clip(txt: String, max_chars: int) -> String:
	if max_chars <= 0:
		return ""
	var limit: int = mini(txt.length(), max_chars + 1)
	var clean := ""
	for i in limit:
		var code: int = txt.unicode_at(i)
		if (
			code < 32
			or (code >= 127 and code <= 159)
			or code == 0x061C
			or code == 0x200E
			or code == 0x200F
			or (code >= 0x202A and code <= 0x202E)
			or (code >= 0x2066 and code <= 0x2069)
		):
			clean += " "
		else:
			clean += txt.substr(i, 1)
	if clean.length() > max_chars:
		if max_chars <= 3:
			return clean.left(max_chars)
		return clean.left(max_chars - 3) + "..."
	return clean

func _sci(v: float) -> String:
	if not is_finite(v):
		return "n/a"
	if v == 0.0:
		return "0"
	var av: float = absf(v)
	if av >= 0.01 and av < 10000.0:
		return "%.3f" % v if av < 10.0 else ("%.2f" % v if av < 1000.0 else "%.1f" % v)
	var exp_f: float = log(av) / log(10.0)
	var exp_i: int = floori(exp_f)
	var mant: float = av / pow(10.0, float(exp_i))
	if mant >= 9.995:
		mant /= 10.0
		exp_i += 1
	var sign_s: String = "-" if v < 0.0 else ""
	return "%s%.3fe%+d" % [sign_s, mant, exp_i]

func draw(s) -> void:
	s.draw_line(Vector2(324, 78), Vector2(324, 756), s.faint)
	if subtab == 0:
		_draw_multiverse(s)
	elif subtab == 1:
		_draw_soundboard(s)
	elif subtab == 2:
		_draw_nozzle(s)
	else:
		_draw_enclosure(s)

func _draw_multiverse(s) -> void:
	var ev: Dictionary = active_universe()
	if ev.is_empty():
		return
	var u_meta: Dictionary = ev.get("universe", {}) if ev.get("universe", null) is Dictionary else {}
	var consts: Dictionary = u_meta.get("constants", {}) if u_meta.get("constants", null) is Dictionary else {}
	var planck: Dictionary = ev.get("planck_scales", {}) if ev.get("planck_scales", null) is Dictionary else {}
	var thermo: Dictionary = ev.get("derived_thermodynamics", {}) if ev.get("derived_thermodynamics", null) is Dictionary else {}
	var dimless: Dictionary = ev.get("dimensionless_groups", {}) if ev.get("dimensionless_groups", null) is Dictionary else {}
	var valid: Dictionary = ev.get("validity", {}) if ev.get("validity", null) is Dictionary else {}
	var bd_var: Variant = ev.get("blowdown", null)
	var bd: Dictionary = bd_var if bd_var is Dictionary else {}

	s._text(42, 164, "Worlds & Multiverse Presets", 17, s.ink, true)
	s._text(42, 728, "Default: Earth Sea Level (CODATA SI)", 12, s.muted)
	s._text(42, 748, "Tune c, kB, h, G, NA via CLI/MCP", 12, s.muted)

	# Top-right card: Fundamental Constants & Planck Natural Units
	s._box(348, 102, 892, 304)
	var title: String = str(u_meta.get("display_name", "Earth Sea Level"))
	var cls: String = str(u_meta.get("classification", ""))
	s._text(372, 134, _clip("Multiverse Lab   /   %s   [%s]" % [title, cls], 84), 19, s.ink, true)

	var c_val: float = _num(consts, "speed_of_light_m_s", 299792458.0)
	var kb_val: float = _num(consts, "boltzmann_j_k", 1.380649e-23)
	var h_val: float = _num(consts, "planck_j_s", 6.62607015e-34)
	var g_val: float = _num(consts, "gravitational_const_m3_kg_s2", 6.6743e-11)
	var na_val: float = _num(consts, "avogadro_per_mol", 6.02214076e23)
	var r_univ: float = _num(thermo, "universal_gas_constant_j_mol_k", 8.31446)
	var r_s: float = _num(thermo, "specific_gas_constant_j_kg_k", 287.05)

	# Left column inside top-right card: Tunable Fundamental Constants
	s._text(372, 168, "Fundamental Constants (SI / Tuned)", 14, s.ink, true)
	s._text(372, 194, "c   = %s m/s" % _sci(c_val), 13, s.ink)
	s._text(372, 216, "k_B = %s J/K" % _sci(kb_val), 13, s.ink)
	s._text(372, 238, "h   = %s J·s" % _sci(h_val), 13, s.ink)
	s._text(372, 260, "G   = %s m³/(kg·s²)" % _sci(g_val), 13, s.ink)
	s._text(372, 282, "N_A = %s mol⁻¹" % _sci(na_val), 13, s.ink)
	s._text(372, 308, "R_univ = %.3f J/(mol·K) · R_s = %.1f J/(kg·K)" % [r_univ, r_s], 13, s.accent, true)

	# Right column inside top-right card: Planck Natural Scales & Gas Ambient
	s._text(792, 168, "Planck Natural Units & Ambient State", 14, s.ink, true)
	s._text(792, 194, "Planck length l_P = %s m" % _sci(_num(planck, "planck_length_m", 0.0)), 13, s.ink)
	s._text(792, 216, "Planck time   t_P = %s s" % _sci(_num(planck, "planck_time_s", 0.0)), 13, s.ink)
	s._text(792, 238, "Planck mass   m_P = %s kg" % _sci(_num(planck, "planck_mass_kg", 0.0)), 13, s.ink)
	s._text(792, 260, "Planck temp   T_P = %s K" % _sci(_num(planck, "planck_temperature_k", 0.0)), 13, s.ink)
	var p_amb: float = _num(u_meta, "ambient_pressure_pa", 0.0)
	var t_amb: float = _num(u_meta, "ambient_temperature_k", 293.15)
	var g_loc: float = _num(u_meta, "gravity_m_s2", 9.80665)
	s._text(792, 284, "Ambient: %s Pa · %.2f K · g = %.2f m/s²" % [_sci(p_amb), t_amb, g_loc], 13, s.muted)
	var a_snd: float = _num(thermo, "classical_sound_speed_m_s", 0.0)
	var a_max: float = _num(thermo, "relativistic_sound_ceiling_m_s", 0.0)
	s._text(792, 308, "Sound a = %s m/s  (c/√3 = %s)" % [_sci(a_snd), _sci(a_max)], 13, s.ink)

	var gas_lbl: String = str(u_meta.get("gas_label", ""))
	var nonclaim: String = _clip(str(u_meta.get("nonclaim", "")), 106)
	s._text(372, 344, _clip("Gas: %s  ·  γ = %.3f  ·  M = %.5f kg/mol" % [gas_lbl, _num(u_meta, "gamma", 1.4), _num(u_meta, "molar_mass_kg_mol", 0.029)], 106), 13, s.muted)
	s._text(372, 368, "Scope: " + nonclaim, 12, s.muted)
	s._text(372, 392, _clip("CLI: " + _safe_universe_cli(ev), 106), 12, s.accent, true)

	# Bottom-right card: CERN Dimensionless Ledger & Continuum Validity
	s._box(348, 424, 892, 326)
	var cont_ok: bool = bool(valid.get("continuum_solver_valid", false))
	var ac_ok: bool = bool(valid.get("acoustic_medium_valid", false))
	var kn_reg: String = _clip(str(dimless.get("knudsen_regime", "unknown")).to_upper(), 32)
	var rel_reg: String = _clip(str(dimless.get("relativistic_regime", "classical")).to_upper(), 36)
	var badge: String = "CONTINUUM VALID" if cont_ok else "CONTINUUM WITHHELD (BOUNDARY EXCEEDED)"
	s._text(372, 456, "CERN Dimensionless & Validity Ledger   /   " + badge, 17, s.ink if cont_ok else s.accent, true)

	var kn_var: Variant = dimless.get("knudsen_number", null)
	var kn_txt: String = _sci(float(kn_var)) if ((kn_var is int or kn_var is float) and is_finite(float(kn_var))) else "∞ (vacuum)"
	var re_val: float = _num(dimless, "reynolds_number", 0.0)
	var fr_var: Variant = dimless.get("froude_number", null)
	var fr_txt: String = "%.1f" % float(fr_var) if ((fr_var is int or fr_var is float) and is_finite(float(fr_var))) else "∞ (0g)"
	var beta_val: float = _num(dimless, "relativistic_beta", 0.0)
	var lor_var: Variant = dimless.get("lorentz_gamma", null)
	var lor_txt: String = "%.6f" % float(lor_var) if ((lor_var is int or lor_var is float) and is_finite(float(lor_var))) else ("withheld (v>=c)" if beta_val >= 0.999999 else "withheld (a>=c/√3)")
	var q_deg: float = _num(thermo, "quantum_degeneracy", 0.0)
	var l_th: float = _num(thermo, "thermal_de_broglie_m", 0.0)

	s._text(372, 490, "Knudsen Kn = %s [%s]   ·   Reynolds Re = %s   ·   Froude Fr = %s" % [kn_txt, kn_reg, _sci(re_val), fr_txt], 13, s.ink)
	s._text(372, 516, "Relativistic β = v/c = %s   ·   Lorentz γ_L = %s   [%s]" % [_sci(beta_val), lor_txt, rel_reg], 13, s.ink)
	s._text(372, 542, "Thermal de Broglie λ_th = %s m   ·   Quantum degeneracy n·λ_th³ = %s" % [_sci(l_th), _sci(q_deg)], 13, s.ink)
	s._text(372, 568, "Acoustic medium: %s   ·   Dynamic viscosity μ = %s Pa·s" % ["active" if ac_ok else "NONE (silent)", _sci(_num(thermo, "dynamic_viscosity_pa_s", 0.0))], 13, s.muted)

	s._line(372, 588, 1216)
	if cont_ok and not bd.is_empty():
		var t99_v: Variant = bd.get("t99_s", null)
		var t99_s: String = "%.2f ms" % (float(t99_v) * 1000.0) if ((t99_v is int or t99_v is float) and is_finite(float(t99_v))) else "n/a"
		var mach0: float = _num(bd, "initial_mach", 0.0)
		var recoil: float = _num(bd, "recoil_impulse_n_s", 0.0)
		var hz_v: Variant = bd.get("helmholtz_hz", null)
		var hz_s: String = "%.1f Hz" % float(hz_v) if ((hz_v is int or hz_v is float) and is_finite(float(hz_v))) else "silent"
		var choked: bool = bool(bd.get("initially_choked", false))
		s._text(372, 618, "Coupled Continuum Blowdown Solution (100 mL · 1.0 mm² · Cd 0.80)", 14, s.ink, true)
		s._text(372, 646, "t99 = %s  ·  Initial Mach = %.3f (%s)  ·  Helmholtz = %s" % [t99_s, mach0, "CHOKED" if choked else "subsonic", hz_s], 14, s.accent if choked else s.ink, true)
		s._text(372, 674, "Recoil impulse = %s N·s  ·  Mass residual = %s kg  ·  Emitted mass = %s kg" % [_sci(recoil), _sci(_num(bd, "mass_residual_kg", 0.0)), _sci(_num(bd, "emitted_mass_kg", 0.0))], 13, s.muted)
	else:
		s._text(372, 618, "Continuum Blowdown Intentionally Withheld — Physical Boundary Exceeded", 15, s.accent, true)
		s._text(372, 646, "F.A.R.T. Lab refuses to fabricate Navier-Stokes/Euler results outside continuum, classical, or causal regimes.", 13, s.ink)

	var raw_notes: Variant = valid.get("notes", [])
	var notes: Array = raw_notes if raw_notes is Array else []
	if notes.size() == 1:
		s._text(372, 704, "Diagnostic: " + _clip(str(notes[0]), 98), 12, s.accent, true)
		s._text(372, 730, "Use `fart universe eval --c ... --kb ... --h ... --g ... --na ...` to explore any custom universe offline.", 12, s.muted)
	elif notes.size() >= 2:
		s._text(372, 702, "Diagnostic 1: " + _clip(str(notes[0]), 96), 12, s.accent, true)
		s._text(372, 724, "Diagnostic 2: " + _clip(str(notes[1]), 96), 12, s.accent, true)
	else:
		var sha: String = _clip(str(ev.get("record_sha256", "")), 24)
		s._text(372, 704, "All continuum, classical, and relativistic causality checks satisfied  ·  SHA-256: " + sha, 12, s.muted)
		s._text(372, 730, "Use `fart universe eval --c ... --kb ... --h ... --g ... --na ...` to explore any custom universe offline.", 12, s.muted)

func _draw_soundboard(s) -> void:
	var p: Dictionary = active_sound()
	if p.is_empty():
		return
	var fun_on: bool = bool(s.humor)
	s._text(42, 164, "Sound bench" if fun_on else "Acoustic presets", 17, s.ink, true)
	s._text(42, 622, "Humor changes the caption.", 12, s.muted)
	s._text(42, 642, "The clip and the physics", 12, s.muted)
	s._text(42, 662, "stay on this preset.", 12, s.muted)

	# Stage: the same valve schematic in both Humor states. Humor adds a caption.
	s._box(348, 102, 892, 344)
	var heading: String = _clip(str(p.get("fun_title", "Sound")) if fun_on else str(p.get("science_title", "Preset")), 48)
	s._text(372, 134, ("Bench note   /   " if fun_on else "Two-mass synthesis   /   ") + heading, 20, s.ink, true)

	var stage_rect := Rect2(372, 152, 844, 212)
	var eff: Dictionary = effective_stage_layers(s)
	var use_housing: bool = bool(eff.get("housing", false))
	var use_depth: bool = bool(eff.get("depth", false))
	var use_trace: bool = bool(eff.get("trace", false))
	var clk: Dictionary = replay_clock_state(s)
	var clk_mode: String = str(clk.get("mode", "idle"))
	var play_prog: float = float(clk.get("progress", -1.0))
	var animate_rings: bool = bool(clk.get("animate_rings", false))
	var puff_t: float = play_prog if (animate_rings and play_prog >= 0.0) else 0.0

	# Layer 2 (optional): baked contact shadow and subtle bevel under the instrument stage.
	if use_depth:
		var shadow_a: float = 0.22 if bool(s.dark) else 0.11
		var shadow_col := Color(0.0, 0.0, 0.0, shadow_a)
		s.draw_style_box(s._style(shadow_col, Color.TRANSPARENT, 13, 0), Rect2(stage_rect.position + Vector2(3, 5), stage_rect.size))
		var shadow_soft := Color(0.0, 0.0, 0.0, shadow_a * 0.5)
		s.draw_style_box(s._style(shadow_soft, Color.TRANSPARENT, 14, 0), Rect2(stage_rect.position + Vector2(5, 8), stage_rect.size))

	# Layer 1 (optional): brushed-metal bezel, enamel face, and engraved fasteners (plain fallback in HC / Plain).
	var bezel_col: Color = s.soft.darkened(0.14) if bool(s.dark) else s.soft.darkened(0.07)
	var enamel_col: Color = s.paper.lightened(0.03) if bool(s.dark) else Color("fbfaf6")
	if use_housing:
		s.draw_style_box(s._style(bezel_col, s.muted, 12, 1), stage_rect)
		# Deterministic brushed grain strictly on the decorative outer bezel border (never on plots/text).
		var grain_col := Color(s.ink.r, s.ink.g, s.ink.b, 0.045 if bool(s.dark) else 0.035)
		for gi in 18:
			var gx: float = stage_rect.position.x + 14.0 + float((gi * 47) % 812)
			s.draw_line(Vector2(gx, stage_rect.position.y + 3.0), Vector2(gx + 18.0, stage_rect.position.y + 3.0), grain_col, 1.0)
			s.draw_line(Vector2(gx, stage_rect.end.y - 4.0), Vector2(gx + 18.0, stage_rect.end.y - 4.0), grain_col, 1.0)
		var face_rect := Rect2(stage_rect.position + Vector2(8, 8), stage_rect.size - Vector2(16, 16))
		s.draw_style_box(s._style(enamel_col, s.faint, 9, 1), face_rect)
		if use_depth:
			var hi_col := Color(1.0, 1.0, 1.0, 0.08 if bool(s.dark) else 0.45)
			s.draw_line(Vector2(face_rect.position.x + 8, face_rect.position.y + 1), Vector2(face_rect.end.x - 8, face_rect.position.y + 1), hi_col, 1.2)
		# Corner engraved fasteners
		for corner in [
			Vector2(stage_rect.position.x + 15, stage_rect.position.y + 15),
			Vector2(stage_rect.end.x - 15, stage_rect.position.y + 15),
			Vector2(stage_rect.position.x + 15, stage_rect.end.y - 15),
			Vector2(stage_rect.end.x - 15, stage_rect.end.y - 15),
		]:
			s.draw_circle(corner, 3.2, s.faint)
			s.draw_line(corner + Vector2(-2.0, 0.0), corner + Vector2(2.0, 0.0), s.muted, 1.0)
		s._text(392, 178, "SCHEMATIC CUTAWAY  /  TWO-MASS VALVE", 10, s.muted, true)
	else:
		s.draw_style_box(s._style(s.paper, s.faint, 12, 1), stage_rect)

	# Reservoir chamber & throat conduit (layered machined schematic vs plain rectangle fallback)
	var res_rect := Rect2(404, 204, 134, 104)
	if use_depth:
		var c_sh := Color(0.0, 0.0, 0.0, 0.18 if bool(s.dark) else 0.09)
		s.draw_rect(Rect2(res_rect.position + Vector2(2, 4), res_rect.size), c_sh)
	if use_housing:
		s.draw_style_box(s._style(s.soft, s.ink, 6, 2), res_rect)
		# Graduation tick marks on chamber sidewall (decorative housing scale)
		for ti in 5:
			var ty: float = res_rect.position.y + 18.0 + float(ti) * 17.0
			s.draw_line(Vector2(res_rect.position.x + 4, ty), Vector2(res_rect.position.x + 10, ty), s.muted, 1.0)
		# Tapered valve duct flange
		s.draw_rect(Rect2(538, 246, 78, 20), bezel_col)
		s.draw_rect(Rect2(538, 246, 78, 20), s.ink, false, 1.5)
		s.draw_rect(Rect2(616, 224, 30, 64), s.accent)
		s.draw_rect(Rect2(616, 224, 30, 64), s.ink, false, 1.5)
		s.draw_line(Vector2(631, 228), Vector2(631, 284), enamel_col, 1.5)
	else:
		s.draw_rect(res_rect, s.soft)
		s.draw_rect(res_rect, s.ink, false, 2.0)
		s.draw_line(Vector2(538, 256), Vector2(616, 256), s.ink, 3.0)
		s.draw_rect(Rect2(616, 224, 30, 64), s.accent)
	s._text(422, 250, "Reservoir V", 14, s.ink, true)
	s._text(422, 272, "%.0f mL" % _num(p, "volume_ml", 100.0), 13, s.muted)
	s._text(580, 210, "2-Mass Valve (k1=%.0f N/m)" % _num(p, "stiffness_k1_n_m", 72.0), 12, s.ink, true)
	var is_vac_s: bool = bool(p.get("vacuum_silence", false))
	if not is_vac_s:
		for ring in 4:
			var rad: float = 24.0 + float(ring) * 24.0 + (puff_t * 20.0 if animate_rings else 0.0)
			var ring_a: float = clampf(0.88 - float(ring) * 0.17, 0.25, 0.9) if use_housing else 1.0
			var ring_col := Color(s.accent.r, s.accent.g, s.accent.b, ring_a)
			s.draw_arc(Vector2(666, 256), rad, -0.7, 0.7, 24, ring_col, 2.0, true)
		if use_housing:
			s._text(668, 316, "Schematic waves (not measured Pa)", 10, s.muted)
	else:
		s._text(672, 260, "NO ACOUSTIC MEDIUM", 12, s.accent, true)
	if fun_on:
		var note_hz: float = _num(p, "fundamental_hz", 0.0)
		if is_vac_s:
			s._text(404, 338, "Note: radiated pressure is 0.", 12, s.muted)
		else:
			s._text(404, 338, "Note: flutter %.1f Hz." % note_hz, 12, s.muted)
	else:
		s._text(404, 338, str(clk.get("label", "")), 10, s.accent if clk_mode == "audio-est" else s.muted, clk_mode == "audio-est")

	# Right instrument scope: verified Rust-synthesized PCM16 waveform envelope + truthful clock cursor
	var wf_rect := Rect2(856, 168, 344, 180)
	if use_depth:
		var wf_sh := Color(0.0, 0.0, 0.0, 0.18 if bool(s.dark) else 0.08)
		s.draw_style_box(s._style(wf_sh, Color.TRANSPARENT, 9, 0), Rect2(wf_rect.position + Vector2(2, 3), wf_rect.size))
	s.draw_style_box(s._style(s.panel, s.muted if use_housing else s.faint, 8, 1), wf_rect)
	var sr_khz: float = clampf(_num(p, "sample_rate_hz", 48000.0), 8000.0, 96000.0) / 1000.0
	s._text(868, 186, "Normalized Peak Envelope (%.1f kHz Rust)" % sr_khz, 11, s.ink, true)
	s._text(868, 200, _clip(str(clk.get("label", "")), 44), 10, s.accent if clk_mode == "audio-est" else s.muted, clk_mode == "audio-est")
	var wf_mid_y: float = 268.0
	if use_trace:
		var grid_col := Color(s.faint.r, s.faint.g, s.faint.b, 0.55)
		s.draw_line(Vector2(868, wf_mid_y - 52.0), Vector2(1188, wf_mid_y - 52.0), grid_col, 1.0)
		s.draw_line(Vector2(868, wf_mid_y + 52.0), Vector2(1188, wf_mid_y + 52.0), grid_col, 1.0)
		for gx_i in 5:
			var gx_pos: float = 868.0 + float(gx_i) * 79.0
			s.draw_line(Vector2(gx_pos, 210.0), Vector2(gx_pos, 326.0), grid_col, 1.0)
	s.draw_line(Vector2(868, wf_mid_y), Vector2(1188, wf_mid_y), s.faint, 1.0)
	var raw_peaks: Variant = p.get("waveform_peaks", [])
	var wpeaks: Array = raw_peaks if raw_peaks is Array else []
	var peak_count: int = mini(wpeaks.size(), 256)
	# Optional restrained decorative ghost trace from previous preset (never obscures current reading)
	if use_trace and not is_vac_s and not prev_sound_peaks.is_empty() and prev_sound_peaks != wpeaks:
		var g_count: int = mini(prev_sound_peaks.size(), 256)
		if g_count > 1:
			var g_pts := PackedVector2Array()
			var g_w: float = 316.0 / float(g_count)
			for gi in g_count:
				var gpv: Variant = prev_sound_peaks[gi]
				var gmag: float = clampf(float(gpv), 0.0, 1.0) if (gpv is int or gpv is float) else 0.0
				g_pts.append(Vector2(868.0 + float(gi) * g_w + g_w * 0.5, wf_mid_y - maxf(gmag * 56.0, 1.0)))
			var g_col := Color(s.muted.r, s.muted.g, s.muted.b, 0.38)
			s.draw_polyline(g_pts, g_col, 1.2, true)
	if peak_count > 0:
		var bar_w: float = 316.0 / float(peak_count)
		var env_hi := PackedVector2Array()
		var env_lo := PackedVector2Array()
		for bi in peak_count:
			var pv: Variant = wpeaks[bi]
			var mag: float = clampf(float(pv), 0.0, 1.0) if (pv is int or pv is float) else 0.0
			var bh: float = maxf(mag * 56.0, 1.2)
			var bx: float = 868.0 + float(bi) * bar_w
			var b_frac: float = float(bi) / float(maxi(peak_count - 1, 1))
			var bcol: Color = s.accent if (play_prog >= 0.0 and b_frac <= play_prog) else s.muted
			if use_trace:
				var bar_fill := Color(bcol.r, bcol.g, bcol.b, 0.55)
				s.draw_rect(Rect2(bx, wf_mid_y - bh, maxf(bar_w - 1.2, 1.5), bh * 2.0), bar_fill)
				env_hi.append(Vector2(bx + bar_w * 0.5, wf_mid_y - bh))
				env_lo.append(Vector2(bx + bar_w * 0.5, wf_mid_y + bh))
			else:
				s.draw_rect(Rect2(bx, wf_mid_y - bh, maxf(bar_w - 1.2, 1.5), bh * 2.0), bcol)
		if use_trace and env_hi.size() > 1:
			s.draw_polyline(env_hi, s.ink, 1.4, true)
			s.draw_polyline(env_lo, s.muted, 1.0, true)
		if play_prog >= 0.0:
			var cur_x: float = 868.0 + play_prog * 316.0
			var cur_col: Color = s.accent if clk_mode == "audio-est" else s.ink
			s.draw_line(Vector2(cur_x, 206.0), Vector2(cur_x, 330.0), cur_col, 1.8)
	s._text(868, 342, "4x TP: %.2f dBFS   |   f0: %.1f Hz" % [_num(p, "intersample_true_peak_dbfs", -144.0), _num(p, "fundamental_hz", 0.0)], 11, s.muted)

	var caption: String = str(p.get("fun_caption", "")) if fun_on else str(p.get("science_caption", ""))
	s._text(372, 396, _clip(caption, 104), 14, s.ink, true)
	s._text(372, 424, "Rust two-mass valve and monopole radiator. No recorded audio.", 12, s.muted)

	# Bottom-right card: The Real Science Behind the Sound
	s._box(348, 464, 892, 286)
	if sound_bank == 1:
		s._text(372, 496, "Planetary Acoustic Impedance & Vacuum Check   /   100 mL · 930 Pa Reference", 17, s.ink, true)
		var p_amb: float = _num(p, "ambient_pressure_pa", 0.0)
		var t_amb: float = _num(p, "ambient_temperature_k", 293.15)
		var rho_a: float = _num(p, "ambient_density_kg_m3", 0.0)
		var a_spd: float = _num(p, "sound_speed_m_s", 0.0)
		var rms_pa: float = _num(p, "radiated_rms_pa", 0.0)
		var peak_db_v: float = _num(p, "intersample_true_peak_dbfs", -144.0)
		var wsha: String = _clip(str(p.get("wav_sha256", "")), 28)
		s._text(372, 534, "Ambient Pressure: %s Pa   ·   Temperature: %.1f K   ·   Density: %.3f kg/m³" % [_sci(p_amb), t_amb, rho_a], 14, s.ink)
		s._text(372, 562, "Sound Speed: %.1f m/s   ·   Radiated RMS (1 m): %s Pa   ·   4× True Peak: %.2f dBFS" % [a_spd, _sci(rms_pa), peak_db_v], 14, s.accent, true)
		s._text(372, 590, "Vacuum Silence Enforced: %s   ·   Sample Rate: %d Hz" % ["YES (0.0 Pa radiated)" if bool(p.get("vacuum_silence", false)) else "No (continuum medium)", int(clampf(_num(p, "sample_rate_hz", 48000.0), 8000.0, 96000.0))], 14, s.ink)
		s._line(372, 616, 1216)
		s._text(372, 646, "Why each world sounds different:", 14, s.ink, true)
		s._text(372, 672, "Acoustic radiation scales with mass-flux rate d(m_dot)/dt and c = sqrt(gamma*R*T); playback is peak-normalized, Moon = 0 Pa.", 12, s.muted)
		s._text(372, 700, "WAV SHA-256: %s   ·   CLI: fart universe voices" % wsha, 12, s.accent, true)
		s._text(372, 724, "Humor changes the caption. Audio and physics stay on this clip.", 12, s.muted)
		return
	if sound_bank == 2:
		s._text(372, 496, "5-Gas Acoustic Medium Properties   /   Helium vs Air vs CO2 vs SF6", 17, s.ink, true)
		var g_mw: float = _num(p, "molar_mass_kg_mol", 0.0289647) * 1000.0
		var g_gam: float = _num(p, "gamma", 1.4)
		var g_r: float = _num(p, "gas_constant_j_kg_k", 287.05)
		var g_c: float = _num(p, "sound_speed_m_s", 343.0)
		var g_rho: float = _num(p, "ambient_density_kg_m3", 1.204)
		var g_rms: float = _num(p, "radiated_rms_pa", 0.0)
		var g_wsha: String = _clip(str(p.get("wav_sha256", "")), 28)
		s._text(372, 534, "Molar mass: %.2f g/mol   ·   gamma: %.3f   ·   Gas constant R: %.1f J/(kg·K)" % [g_mw, g_gam, g_r], 14, s.ink)
		s._text(372, 562, "Sound speed: %.1f m/s   ·   Density: %.3f kg/m³   ·   Radiated RMS (1 m): %s Pa" % [g_c, g_rho, _sci(g_rms)], 14, s.accent, true)
		s._text(372, 590, "Estimated peak SPL (1 m): %.1f dB   ·   4× True Peak: %.2f dBFS" % [_num(p, "estimated_spl_db", 0.0), _num(p, "intersample_true_peak_dbfs", -144.0)], 14, s.ink)
		s._line(372, 616, 1216)
		s._text(372, 646, "Why pitch and blowdown rate shift across gases:", 14, s.ink, true)
		s._text(372, 672, "Light gases (Helium, c = 1008 m/s) discharge ~3x faster than Air; heavy gases (SF6, c = 135 m/s) extend duration and acoustic spectrum.", 12, s.muted)
		s._text(372, 700, "WAV SHA-256: %s   ·   CLI: fart universe gases" % g_wsha, 12, s.accent, true)
		s._text(372, 724, "Humor changes the caption. Audio and physics stay on this clip.", 12, s.muted)
		return
	s._text(372, 496, "The Real Physics Inside This Sound   /   Transparent Patch over ref:rp1:v1", 17, s.ink, true)
	var v_ml: float = _num(p, "volume_ml", 100.0)
	var a_mm2: float = _num(p, "area_mm2", 1.0)
	var dp_pa: float = _num(p, "overpressure_pa", 930.0)
	var k1: float = _num(p, "stiffness_k1_n_m", 72.0)
	var m_mg: float = _num(p, "valve_mass_mg", 110.0)
	var f0: float = _num(p, "fundamental_hz", 0.0)
	var dur_ms: float = _num(p, "elapsed_s", 0.0) * 1000.0
	var ke_j: float = _num(p, "jet_kinetic_energy_j", 0.0)
	var peak_db: float = _num(p, "intersample_true_peak_dbfs", _num(p, "true_peak_dbfs", -1.0))
	var sha: String = _clip(str(p.get("record_sha256", "")), 28)

	s._text(372, 534, "Volume: %.0f mL   ·   Aperture: %.2f mm²   ·   Overpressure: %.0f Pa" % [v_ml, a_mm2, dp_pa], 14, s.ink)
	s._text(372, 562, "Valve Stiffness k1: %.1f N/m   ·   Valve Mass: %.2f mg   ·   Flutter Fundamental: %.1f Hz" % [k1, m_mg, f0], 14, s.accent, true)
	s._text(372, 590, "Discharge Duration: %.1f ms   ·   Jet Kinetic Energy: %s J   ·   4× True Peak: %.2f dBFS" % [dur_ms, _sci(ke_j), peak_db], 14, s.ink)
	s._line(372, 616, 1216)
	s._text(372, 646, "Why it sounds this way:", 14, s.ink, true)
	s._text(372, 672, "A light, stiff valve (high k1, small mass) oscillates faster. A heavy, soft valve sits lower.", 13, s.muted)
	var safe_pid: String = _safe_token(str(p.get("id", "whoopee")), ALLOWED_SOUNDS, "whoopee")
	s._text(372, 700, "Physics+Audio SHA-256: %s   ·   CLI: fart quick --preset %s" % [sha, safe_pid], 12, s.accent, true)
	s._text(372, 724, "Humor changes the caption. Audio and physics stay on this clip.", 12, s.muted)

func compose_nozzle_status() -> String:
	var ev: Dictionary = active_nozzle()
	if ev.is_empty():
		nozzle_status = ""
		return nozzle_status
	var rg_box: Dictionary = ev.get("thermodynamics", {}) if ev.get("thermodynamics", null) is Dictionary else {}
	var ver: Dictionary = ev.get("verification", {}) if ev.get("verification", null) is Dictionary else {}
	var mres: float = _num(ver, "mass_continuity_residual_rel", 0.0)
	var ds_r: float = _num(ver, "entropy_jump_over_r", 0.0)
	var honesty := "Model shock Δs/R = %.4f. Not a second-law proof." % ds_r
	var rg_var: Variant = rg_box.get("real_gas_chamber", null)
	if rg_var is Dictionary:
		var rg: Dictionary = rg_var
		var z_val: float = _num(rg, "compressibility_z", 1.0)
		var dep: float = _num(rg, "ideal_departure_pct", 0.0)
		nozzle_status = "Redlich-Kwong Z = %.4f (%+.2f%% vs ideal). Continuity %s. %s" % [z_val, dep, _sci(mres), honesty]
	else:
		nozzle_status = "Continuity residual %s. %s" % [_sci(mres), honesty]
	return nozzle_status

func _draw_nozzle(s) -> void:
	if nozzle_view == 1:
		_draw_ascent(s)
		return
	if nozzle_view == 2:
		_draw_porkchop(s)
		return
	var ev: Dictionary = active_nozzle()
	if ev.is_empty():
		return
	var sp: Dictionary = ev.get("spec", {}) if ev.get("spec", null) is Dictionary else {}
	var rg_box: Dictionary = ev.get("thermodynamics", {}) if ev.get("thermodynamics", null) is Dictionary else {}
	var reg: Dictionary = ev.get("regime", {}) if ev.get("regime", null) is Dictionary else {}
	var perf: Dictionary = ev.get("performance", {}) if ev.get("performance", null) is Dictionary else {}
	var ver: Dictionary = ev.get("verification", {}) if ev.get("verification", null) is Dictionary else {}
	var raw_prof: Variant = ev.get("axial_profile", [])
	var prof: Array = raw_prof if raw_prof is Array else []

	s._text(42, 198, "De Laval Aerospace Nozzles", 15, s.ink, true)
	var pr_live: float = _num(sp, "chamber_pressure_pa", 0.0) / maxf(_num(sp, "ambient_pressure_pa", 1.0), 1e-3)
	s._text(42, 398, "P0/Pb Shock Slider (%s)" % ("Vac" if _num(sp, "ambient_pressure_pa", 0.0) <= 0.0 else _sci(pr_live)), 12, s.accent if sweep_active else s.muted, sweep_active)
	s._text(42, 446, "Off-Atlas Live P0 Scale (%.3fx)" % live_p0_scale, 12, s.accent if live_nozzle_active else s.muted, live_nozzle_active)
	s._text(42, 578, "Aerospace Solver Legend", 14, s.ink, true)
	s._text(42, 602, "• Drag P0/Pb slider -> shock to PM", 12, s.muted)
	s._text(42, 624, "• Drag P0 scale -> live Rust solve", 12, s.muted)
	s._text(42, 646, "• Red bar = standing normal shock", 12, s.muted)
	s._text(42, 668, "• Rays = Prandtl-Meyer expansion", 12, s.muted)
	s._text(42, 690, "• Redlich-Kwong Z (>2% non-ideal)", 12, s.muted)
	s._text(42, 720, "CLI: fart propulsion nozzle|launch", 11, s.accent, true)

	# Top-right card: Mach-colored 33-station De Laval Cutaway + Centerline Mach/P Plot
	s._box(348, 102, 892, 344)
	var title: String = _clip(str(sp.get("display_name", "De Laval Nozzle")), 60)
	var reg_id: String = _clip(str(reg.get("id", "unknown")).to_upper(), 28)
	var live_tag: String = "  [LIVE RUST]" if live_nozzle_active else ""
	var badge_str: String = "[" + reg_id + "]" + live_tag
	var badge_w: float = s.bold.get_string_size(badge_str, HORIZONTAL_ALIGNMENT_LEFT, -1, s._eff_px(12)).x
	s._text(372, 134, title, 16, s.accent if live_nozzle_active else s.ink, true)
	s._text(1216.0 - badge_w, 134, badge_str, 12, s.accent if live_nozzle_active else s.ink, true)

	var cut_rect := Rect2(372, 152, 538, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), cut_rect)
	var plot_rect := Rect2(926, 152, 290, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), plot_rect)

	var prof_n: int = mini(prof.size(), 128)
	var max_mach: float = 1.2
	var max_ar: float = 1.0
	for pi in prof_n:
		var st_v: Variant = prof[pi]
		if st_v is Dictionary:
			var st: Dictionary = st_v
			max_mach = maxf(max_mach, clampf(_num(st, "mach", 0.0), 0.0, 100.0))
			max_ar = maxf(max_ar, clampf(_num(st, "area_ratio", 1.0), 1.0, 1000.0))

	# Draw Mach-colored axial cutaway quads + upper/lower bell contour walls
	# Log-compressed radial mapping preserves converging-throat-diverging shape even at high area_ratio (eps=80+).
	var x0: float = 394.0
	var x_span: float = 436.0
	var y_mid: float = 258.0
	var half_h_min: float = 14.0
	var half_h_max: float = 76.0
	var log_ar_max: float = maxf(log(max_ar), 0.15)
	var x_throat_norm: float = 0.3125
	var upper_wall := PackedVector2Array()
	var lower_wall := PackedVector2Array()
	var shock_x: float = -1.0
	var has_shock: bool = str(reg.get("id", "")) == "shock-inside-nozzle"
	var shock_ar: float = clampf(_num(reg, "shock_area_ratio", -1.0), -1.0, 1000.0)
	for i in prof_n:
		if not (prof[i] is Dictionary):
			continue
		var st: Dictionary = prof[i]
		var xn: float = clampf(_num(st, "x_norm", 0.0), 0.0, 1.0)
		var ar_v: float = clampf(_num(st, "area_ratio", 1.0), 1.0, 1000.0)
		var r_frac: float = clampf(log(ar_v) / log_ar_max, 0.0, 1.0) if max_ar > 1.02 else 0.35
		var r_px: float = half_h_min + r_frac * (half_h_max - half_h_min)
		var px: float = x0 + xn * x_span
		upper_wall.append(Vector2(px, y_mid - r_px))
		lower_wall.append(Vector2(px, y_mid + r_px))
		if has_shock and shock_x < 0.0 and xn >= x_throat_norm and ar_v >= shock_ar:
			shock_x = px
		if i + 1 < prof_n and prof[i + 1] is Dictionary:
			var st2: Dictionary = prof[i + 1]
			var xn2: float = clampf(_num(st2, "x_norm", xn), 0.0, 1.0)
			var ar_v2: float = clampf(_num(st2, "area_ratio", 1.0), 1.0, 1000.0)
			var r_frac2: float = clampf(log(ar_v2) / log_ar_max, 0.0, 1.0) if max_ar > 1.02 else 0.35
			var r_px2: float = half_h_min + r_frac2 * (half_h_max - half_h_min)
			var px2: float = x0 + xn2 * x_span
			var m_avg: float = 0.5 * (clampf(_num(st, "mach", 0.0), 0.0, 100.0) + clampf(_num(st2, "mach", 0.0), 0.0, 100.0))
			var fill_col: Color = s._heat(clampf(m_avg / max_mach, 0.0, 1.0))
			var quad := PackedVector2Array([
				Vector2(px, y_mid - r_px),
				Vector2(px2, y_mid - r_px2),
				Vector2(px2, y_mid + r_px2),
				Vector2(px, y_mid + r_px),
			])
			s.draw_colored_polygon(quad, Color(fill_col, 0.88))
	if upper_wall.size() > 1:
		s.draw_polyline(upper_wall, s.ink, 2.4, true)
		s.draw_polyline(lower_wall, s.ink, 2.4, true)
	# Throat marker (exact station index 10 at x = 10/32 = 0.3125)
	var throat_x: float = x0 + x_throat_norm * x_span
	s.draw_line(Vector2(throat_x, 174.0), Vector2(throat_x, 342.0), Color(s.ink, 0.45), 1.2)
	s._text(throat_x - 16.0, 168.0, "Throat", 11, s.muted)
	# Standing Normal Shock wave bar if ShockInsideNozzle (label placed in top margin, clear of Throat & bottom Mach legend)
	if has_shock and shock_x > 0.0:
		s.draw_line(Vector2(shock_x, 180.0), Vector2(shock_x, 336.0), Color("ff3b30"), 3.4)
		var sh_lbl_x: float = clampf(shock_x - 36.0, throat_x + 30.0, 810.0)
		s._text(sh_lbl_x, 168.0, "NORMAL SHOCK", 11, Color("ff3b30"), true)
	# Prandtl-Meyer expansion rays driven by real Rust prandtl_meyer_turn_deg
	var pm_v: Variant = reg.get("prandtl_meyer_turn_deg", null)
	var pm_deg: float = float(pm_v) if ((pm_v is int or pm_v is float) and is_finite(float(pm_v))) else -1.0
	if str(reg.get("id", "")) == "underexpanded-prandtl-meyer" and upper_wall.size() > 0:
		var exit_top := upper_wall[upper_wall.size() - 1]
		var exit_bot := lower_wall[lower_wall.size() - 1]
		var max_ang: float = deg_to_rad(clampf(pm_deg if pm_deg > 0.0 else 28.0, 6.0, 64.0))
		for rk in 3:
			var ang: float = max_ang * (0.35 + float(rk) * 0.32)
			s.draw_line(exit_top, exit_top + Vector2(58.0 * cos(ang), -58.0 * sin(ang)), s.accent, 1.5, true)
			s.draw_line(exit_bot, exit_bot + Vector2(58.0 * cos(ang), 58.0 * sin(ang)), s.accent, 1.5, true)
		var pm_lbl: String = ("PM %.1f°" % pm_deg) if pm_deg > 0.0 else "PM fan"
		s._text(exit_top.x + 6.0, y_mid + 4.0, pm_lbl, 11, s.accent, true)
	if bool(reg.get("summerfield_separation_warning", false)):
		s._text(throat_x + 42.0, 168.0, "SEPARATION WARN (Pe/Pb<0.35)", 11, Color("ff3b30"), true)
	s._text(384, 354, "Mach 0 -> %.2f (log-scaled bell)" % max_mach, 11, s.muted)

	# Right mini-plot: Centerline Mach M(x) (accent) & P(x)/P0 (ink)
	s._text(938, 172, "Centerline Mach (accent) & P/P0 (ink)", 11, s.ink, true)
	var m_pts := PackedVector2Array()
	var p_pts := PackedVector2Array()
	var px0: float = 942.0
	var pw: float = 256.0
	var py_bot: float = 338.0
	var ph: float = 144.0
	s.draw_line(Vector2(px0, py_bot), Vector2(px0 + pw, py_bot), s.faint, 1.0)
	var sonic_y: float = py_bot - (1.0 / max_mach) * ph
	s.draw_line(Vector2(px0, sonic_y), Vector2(px0 + pw, sonic_y), Color(s.muted, 0.5), 1.0)
	s._text(px0 + 4.0, sonic_y - 3.0, "M=1", 10, s.muted)
	for pi in prof_n:
		var st_v: Variant = prof[pi]
		if st_v is Dictionary:
			var st: Dictionary = st_v
			var gx: float = px0 + clampf(_num(st, "x_norm", 0.0), 0.0, 1.0) * pw
			var my: float = py_bot - clampf(_num(st, "mach", 0.0) / max_mach, 0.0, 1.0) * ph
			var py: float = py_bot - clampf(_num(st, "p_over_p0", 0.0), 0.0, 1.0) * ph
			m_pts.append(Vector2(gx, my))
			p_pts.append(Vector2(gx, py))
	if p_pts.size() > 1:
		s.draw_polyline(p_pts, s.ink, 1.8, true)
	if m_pts.size() > 1:
		s.draw_polyline(m_pts, s.accent, 2.2, true)
	s._text(938, 356, "Inlet (x=0)      Throat (0.31)      Exit (1.0)", 10, s.muted)

	# Caption lines under cutaway inside top card
	var gas_id: String = _clip(str(sp.get("gas_id", "air")), 24)
	s._text(372, 394, "Chamber: %s Pa · %.0f K   ·   Ambient: %s Pa   ·   Gas: %s (γ=%.3f)   ·   A_e/A_t = %.2f" % [_sci(_num(sp, "chamber_pressure_pa", 0.0)), _num(sp, "chamber_temperature_k", 300.0), _sci(_num(sp, "ambient_pressure_pa", 0.0)), gas_id, _num(sp, "gamma", 1.4), _num(sp, "area_ratio", 1.0)], 12, s.ink)
	var nid_safe: String = _safe_token(str(sp.get("id", "earth-bench-de-laval")), ALLOWED_NOZZLES, "earth-bench-de-laval")
	var cli_str: String = "fart propulsion sweep shock-inside-bell --steps 9" if sweep_active else ("fart propulsion nozzle %s --chamber-pa %.3f" % [nid_safe, _num(sp, "chamber_pressure_pa", 120000.0)] if live_nozzle_active else ("fart propulsion nozzle %s" % nid_safe))
	s._text(372, 422, _clip("CLI: %s   ·   SHA-256: %s" % [cli_str, str(ev.get("record_sha256", "")).left(20)], 108), 12, s.accent, true)

	# Bottom-right card: Propulsion Performance, Real-Gas Z & KSP/JPL Hohmann Bench
	s._box(348, 464, 892, 286)
	s._text(372, 496, "Aerospace Propulsion, Redlich-Kwong Real-Gas Z & Hohmann Orbital Bench", 16, s.ink, true)
	var isp: float = _num(perf, "specific_impulse_s", 0.0)
	var cstar: float = _num(perf, "characteristic_velocity_c_star_m_s", 0.0)
	var cf: float = _num(perf, "thrust_coefficient_cf", 0.0)
	var thrust: float = _num(perf, "thrust_n", 0.0)
	var mdot: float = _num(perf, "mass_flow_kg_s", 0.0)
	var me: float = _num(reg, "exit_mach", 0.0)
	var ve: float = _num(perf, "exit_velocity_m_s", 0.0)
	s._text(372, 530, "Specific Impulse I_sp = %.1f s   ·   c* = %.1f m/s   ·   Thrust Coeff C_F = %.3f   ·   Exit Mach = %.3f" % [isp, cstar, cf, me], 14, s.accent, true)
	s._text(372, 558, "Thrust F = %s N   ·   Mass Flow = %s kg/s   ·   Exit Speed = %.1f m/s" % [_sci(thrust), _sci(mdot), ve], 13, s.ink)
	compose_nozzle_status()
	var rg_var: Variant = rg_box.get("real_gas_chamber", null)
	var rg_warn := false
	if rg_var is Dictionary:
		var rg: Dictionary = rg_var
		rg_warn = bool(rg.get("real_gas_warning", false))
	s._text(372, 586, nozzle_status, 13, s.accent if rg_warn else s.muted, rg_warn)

	s._line(372, 608, 1216)
	s._text(372, 634, "Tsiolkovsky & Keplerian Hohmann Orbital Transfer Benchmarks (`fart propulsion mission`):", 13, s.ink, true)
	var oy: int = 660
	for mi in mini(orbital_missions.size(), 3):
		if orbital_missions[mi] is Dictionary:
			var m_ev: Dictionary = orbital_missions[mi]
			var mb: Dictionary = m_ev.get("body", {}) if m_ev.get("body", null) is Dictionary else {}
			var mv: Dictionary = m_ev.get("vehicle", {}) if m_ev.get("vehicle", null) is Dictionary else {}
			var mt: Dictionary = m_ev.get("transfer", {}) if m_ev.get("transfer", null) is Dictionary else {}
			var bname: String = _clip(str(mb.get("display_name", "Body")), 30)
			var dv_av: float = _num(mv, "delta_v_available_m_s", 0.0)
			var dv_req: float = _num(mt, "hohmann_total_dv_m_s", 0.0)
			var ok_m: bool = bool(mt.get("transfer_feasible", false))
			s._text(372, oy, "• %s  |  Δv avail %s m/s vs Hohmann %s m/s  [%s]" % [bname, _sci(dv_av), _sci(dv_req), "FEASIBLE" if ok_m else "SHORT"], 12, s.ink if ok_m else s.accent)
			oy += 22
	s._text(372, 732, nozzle_scope_line(), 11, s.muted)

func _draw_ascent(s) -> void:
	var ev: Dictionary = active_launch()
	if ev.is_empty():
		return
	var veh: Dictionary = ev.get("vehicle", {}) if ev.get("vehicle", null) is Dictionary else {}
	var loss: Dictionary = ev.get("losses", {}) if ev.get("losses", null) is Dictionary else {}
	var mq: Dictionary = ev.get("max_q", {}) if ev.get("max_q", null) is Dictionary else {}
	var orb: Dictionary = ev.get("orbit", {}) if ev.get("orbit", null) is Dictionary else {}
	var raw_tr: Variant = ev.get("trajectory", [])
	var trace: Array = raw_tr if raw_tr is Array else []
	var raw_se: Variant = ev.get("stage_events", [])
	var stage_ev: Array = raw_se if raw_se is Array else []

	s._text(42, 198, "Multi-Stage Launch Vehicles", 15, s.ink, true)
	s._text(42, 578, "Gravity-Turn RK4 Solver", 14, s.ink, true)
	s._text(42, 604, "• US76 7-layer Earth / Mars CO2", 12, s.muted)
	s._text(42, 622, "  atmosphere + transonic Cd(M)", 12, s.muted)
	s._text(42, 646, "• Stage separation + closed Δv", 12, s.muted)
	s._text(42, 664, "  gravity/drag/pressure ledger", 12, s.muted)
	s._text(42, 692, "CLI: fart propulsion launch", 12, s.accent, true)

	# Top-right card: Altitude vs Downrange Ascent Arc + Dynamic Pressure / Mach Plot
	s._box(348, 102, 892, 344)
	var vname: String = _clip(str(veh.get("display_name", "Launch Vehicle")), 62)
	var ok_orb: bool = bool(orb.get("orbit_achieved", false))
	s._text(372, 134, _clip(vname + ("   [ORBIT ACHIEVED]" if ok_orb else "   [SUBORBITAL]"), 86), 17, s.ink if ok_orb else s.accent, true)

	var arc_rect := Rect2(372, 152, 538, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), arc_rect)
	var q_rect := Rect2(926, 152, 290, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), q_rect)

	var tr_n: int = mini(trace.size(), 96)
	var max_dr: float = 1.0
	var max_alt: float = 1.0
	var max_t: float = 1.0
	var max_q: float = 1.0
	var max_m: float = 1.0
	for ti in tr_n:
		if trace[ti] is Dictionary:
			var pt: Dictionary = trace[ti]
			max_dr = maxf(max_dr, _num(pt, "downrange_m", 0.0))
			max_alt = maxf(max_alt, _num(pt, "altitude_m", 0.0))
			max_t = maxf(max_t, _num(pt, "time_s", 0.0))
			max_q = maxf(max_q, _num(pt, "dynamic_pressure_pa", 0.0))
			max_m = maxf(max_m, _num(pt, "mach", 0.0))

	var ax0: float = 396.0
	var aw: float = 486.0
	var ay_bot: float = 336.0
	var ah: float = 152.0
	s.draw_line(Vector2(ax0, ay_bot), Vector2(ax0 + aw, ay_bot), s.faint, 1.0)
	var s1_pts := PackedVector2Array()
	var s2_pts := PackedVector2Array()
	var mq_t: float = _num(mq, "time_s", -1.0)
	var mq_pos := Vector2(-1.0, -1.0)
	var best_mq_dt: float = 1e18
	for ti in tr_n:
		if trace[ti] is Dictionary:
			var pt: Dictionary = trace[ti]
			var gx: float = ax0 + clampf(_num(pt, "downrange_m", 0.0) / max_dr, 0.0, 1.0) * aw
			var gy: float = ay_bot - clampf(_num(pt, "altitude_m", 0.0) / max_alt, 0.0, 1.0) * ah
			var stg_i: int = int(_num(pt, "stage_index", 1.0))
			if stg_i <= 1:
				s1_pts.append(Vector2(gx, gy))
			else:
				if s2_pts.is_empty() and s1_pts.size() > 0:
					s2_pts.append(s1_pts[s1_pts.size() - 1])
				s2_pts.append(Vector2(gx, gy))
			var dt_mq: float = absf(_num(pt, "time_s", 0.0) - mq_t)
			if _num(mq, "dynamic_pressure_pa", 0.0) > 0.0 and dt_mq < best_mq_dt:
				best_mq_dt = dt_mq
				mq_pos = Vector2(gx, gy)
	if s1_pts.size() > 1:
		s.draw_polyline(s1_pts, s.accent, 2.8, true)
	if s2_pts.size() > 1:
		s.draw_polyline(s2_pts, s.ink, 2.6, true)
	if s2_pts.size() > 0:
		var sep_p: Vector2 = s2_pts[0]
		s.draw_circle(sep_p, 5.0, s.ink)
		s._text(clampf(sep_p.x + 8.0, ax0 + 8.0, ax0 + aw - 84.0), clampf(sep_p.y + 4.0, 180.0, 326.0), "Stage Sep", 11, s.ink, true)
	if mq_pos.x > 0.0:
		s.draw_circle(mq_pos, 5.0, Color("ff3b30"))
		s._text(clampf(mq_pos.x + 12.0, ax0 + 12.0, ax0 + aw - 114.0), clampf(mq_pos.y + 6.0, 184.0, 324.0), "Max-Q (%.1f kPa)" % (_num(mq, "dynamic_pressure_pa", 0.0) / 1000.0), 11, Color("ff3b30"), true)
	var alt_unit: String = "%.1f km" % (max_alt / 1000.0) if max_alt >= 1000.0 else "%.2f m" % max_alt
	var dr_unit: String = "%.0f km" % (max_dr / 1000.0) if max_dr >= 1000.0 else "%.1f m" % max_dr
	s._text(384, 170, "Altitude vs Downrange (S1 accent, S2 ink)  ·  Peak %s" % alt_unit, 11, s.ink, true)
	s._text(384, 356, "Pad (0)                                         Downrange %s" % dr_unit, 10, s.muted)

	# Right mini-plot: Dynamic Pressure q(t) & Mach(t)
	s._text(938, 170, "Max-Q q(t) (accent) & Speed (ink)", 11, s.ink, true)
	var qx0: float = 942.0
	var qw: float = 256.0
	var qy_bot: float = 336.0
	var qh: float = 142.0
	s.draw_line(Vector2(qx0, qy_bot), Vector2(qx0 + qw, qy_bot), s.faint, 1.0)
	var q_pts := PackedVector2Array()
	var v_pts := PackedVector2Array()
	var max_v: float = maxf(_num(orb, "final_speed_m_s", 1.0), 1e-6)
	for ti in tr_n:
		if trace[ti] is Dictionary:
			var pt: Dictionary = trace[ti]
			var tx: float = qx0 + clampf(_num(pt, "time_s", 0.0) / max_t, 0.0, 1.0) * qw
			var qy: float = qy_bot - clampf(_num(pt, "dynamic_pressure_pa", 0.0) / max_q, 0.0, 1.0) * qh
			var vy: float = qy_bot - clampf(_num(pt, "speed_m_s", 0.0) / max_v, 0.0, 1.0) * qh
			q_pts.append(Vector2(tx, qy))
			v_pts.append(Vector2(tx, vy))
	if q_pts.size() > 1 and _num(mq, "dynamic_pressure_pa", 0.0) > 0.0:
		s.draw_polyline(q_pts, s.accent, 2.2, true)
	if v_pts.size() > 1:
		s.draw_polyline(v_pts, s.ink, 2.0, true)
	s._text(938, 356, "t = 0 s                       Burnout %.1f s" % _num(orb, "burnout_time_s", 0.0), 10, s.muted)

	var vid_safe: String = _safe_token(str(veh.get("id", "earth-leo-two-stage")), ALLOWED_VEHICLES, "earth-leo-two-stage")
	s._text(372, 394, "Liftoff Mass: %s kg  ·  Payload: %s kg  ·  Liftoff TWR: %.2f  ·  Stages: %d" % [_sci(_num(veh, "liftoff_mass_kg", 0.0)), _sci(_num(veh, "payload_mass_kg", 0.0)), _num(veh, "liftoff_twr", 0.0), int(_num(veh, "stage_count", 1.0))], 12, s.ink)
	s._text(372, 422, "CLI: fart propulsion launch %s   ·   SHA-256: %s" % [vid_safe, _clip(str(ev.get("record_sha256", "")), 20)], 12, s.accent, true)

	# Bottom-right card: Closed Delta-V Loss Ledger & Final Keplerian Orbit
	s._box(348, 464, 892, 286)
	s._text(372, 496, "Closed Delta-V Loss Ledger & Final Orbital Insertion", 16, s.ink, true)
	var dv_id: float = _num(loss, "ideal_vacuum_dv_m_s", 0.0)
	var dv_del: float = _num(loss, "delivered_dv_m_s", 0.0)
	var dv_g: float = _num(loss, "gravity_loss_m_s", 0.0)
	var dv_d: float = _num(loss, "drag_loss_m_s", 0.0)
	var dv_p: float = _num(loss, "pressure_loss_m_s", 0.0)
	s._text(372, 532, "Ideal Vac Δv = %s m/s   ·   Delivered Δv = %s m/s   ·   Final Speed = %s m/s" % [_sci(dv_id), _sci(dv_del), _sci(_num(orb, "final_speed_m_s", 0.0))], 14, s.accent, true)
	s._text(372, 560, "Gravity Loss = %s m/s   ·   Aero Drag Loss = %s m/s   ·   Back-Pressure Loss = %s m/s" % [_sci(dv_g), _sci(dv_d), _sci(dv_p)], 13, s.ink)
	var pe_alt: float = _num(orb, "final_periapsis_altitude_m", 0.0)
	var ap_v: Variant = orb.get("final_apoapsis_altitude_m", null)
	var ap_txt: String = (_sci(float(ap_v)) + " m") if ((ap_v is int or ap_v is float) and is_finite(float(ap_v))) else "hyperbolic"
	s._text(372, 588, "Final Orbit: Periapsis = %s m   ·   Apoapsis = %s   ·   Eccentricity e = %.4f" % [_sci(pe_alt), ap_txt, _num(orb, "final_eccentricity", 0.0)], 13, s.ink)
	s._line(372, 612, 1216)
	var sy: int = 640
	s._text(372, sy, "Max-Q = %s Pa at t = %.1f s (alt = %s m, M = %.2f)" % [_sci(_num(mq, "dynamic_pressure_pa", 0.0)), _num(mq, "time_s", 0.0), _sci(_num(mq, "altitude_m", 0.0)), _num(mq, "mach", 0.0)], 13, s.ink, true)
	sy += 24
	for si in mini(stage_ev.size(), 2):
		if stage_ev[si] is Dictionary:
			var se: Dictionary = stage_ev[si]
			s._text(372, sy, "• Stage %d (%s) burnout at t = %.1f s · alt = %s m · speed = %s m/s" % [int(_num(se, "stage_index", 1.0)), _clip(str(se.get("stage_name", "Stage")), 24), _num(se, "time_s", 0.0), _sci(_num(se, "altitude_m", 0.0)), _sci(_num(se, "speed_m_s", 0.0))], 12, s.muted)
			sy += 22
	s._text(372, 732, "Scope: planar 2D RK4 multi-stage ascent with US76/Mars atmosphere; omits Earth rotation, winds, and 3D inclination.", 11, s.muted)

func _draw_porkchop(s) -> void:
	var ev: Dictionary = active_transfer()
	if ev.is_empty():
		return
	var fp: Dictionary = ev.get("from_planet", {}) if ev.get("from_planet", null) is Dictionary else {}
	var tp: Dictionary = ev.get("to_planet", {}) if ev.get("to_planet", null) is Dictionary else {}
	var tr: Dictionary = ev.get("transfer", {}) if ev.get("transfer", null) is Dictionary else {}
	var pk: Dictionary = ev.get("porkchop", {}) if ev.get("porkchop", null) is Dictionary else {}
	var raw_cells: Variant = pk.get("cells", [])
	var cells: Array = raw_cells if raw_cells is Array else []

	s._text(42, 198, "Interplanetary Transfers", 15, s.ink, true)
	s._text(42, 578, "Universal Lambert Solver", 14, s.ink, true)
	s._text(42, 604, "• Stumpff C(z), S(z) elliptic,", 12, s.muted)
	s._text(42, 622, "  parabolic & hyperbolic arcs", 12, s.muted)
	s._text(42, 646, "• 9×9 Porkchop Δv grid colored", 12, s.muted)
	s._text(42, 664, "  by active CVD-safe colormap", 12, s.muted)
	s._text(42, 692, "CLI: fart propulsion transfer", 12, s.accent, true)

	# Top-right card: 9x9 Porkchop Heatmap + Heliocentric Transfer Orbit Diagram
	s._box(348, 102, 892, 344)
	var fname: String = _clip(str(fp.get("display_name", "Earth")), 20)
	var tname: String = _clip(str(tp.get("display_name", "Mars")), 20)
	s._text(372, 134, "Patched-Conic Lambert Porkchop   /   %s -> %s" % [fname, tname], 18, s.ink, true)

	var map_rect := Rect2(372, 152, 538, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), map_rect)
	var orb_rect := Rect2(926, 152, 290, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), orb_rect)

	var n_grid: int = clampi(int(_num(pk, "grid_size", 9.0)), 1, 32)
	var min_dv: float = _num(pk, "min_dv_m_s", 1.0)
	var max_dv: float = maxf(_num(pk, "max_dv_m_s", min_dv + 1.0), min_dv + 1.0)
	var gx0: float = 416.0
	var gy0: float = 178.0
	var gw: float = 468.0
	var gh: float = 152.0
	var cw: float = gw / float(n_grid)
	var ch: float = gh / float(n_grid)
	var best_row: int = -1
	var best_col: int = -1
	var best_val: float = 1e30
	for ci in mini(cells.size(), n_grid * n_grid):
		if cells[ci] is Dictionary:
			var cell: Dictionary = cells[ci]
			var dv_c: float = _num(cell, "total_dv_m_s", max_dv)
			var row: int = clampi(int(_num(cell, "row", float(floori(float(ci) / float(n_grid))))), 0, n_grid - 1)
			var col: int = clampi(int(_num(cell, "col", float(ci % n_grid))), 0, n_grid - 1)
			if dv_c < best_val:
				best_val = dv_c
				best_row = row
				best_col = col
			var norm_c: float = clampf((dv_c - min_dv) / (max_dv - min_dv), 0.0, 1.0)
			# Invert so low-delta-v sweet spot glows bright!
			var c_col: Color = s._heat(1.0 - norm_c)
			var rx: float = gx0 + float(col) * cw
			var ry: float = gy0 + float(n_grid - 1 - row) * ch
			s.draw_rect(Rect2(rx + 1.0, ry + 1.0, cw - 2.0, ch - 2.0), c_col)
	if best_row >= 0 and best_col >= 0:
		var bx: float = gx0 + (float(best_col) + 0.5) * cw
		var by: float = gy0 + (float(n_grid - 1 - best_row) + 0.5) * ch
		s.draw_arc(Vector2(bx, by), 7.5, 0.0, TAU, 24, Color.WHITE, 2.2, true)
		s.draw_arc(Vector2(bx, by), 9.2, 0.0, TAU, 24, Color.BLACK, 1.2, true)
	s._text(384, 170, "9×9 Total Δv Porkchop (bright = low Δv %.2f km/s; circle = sweet spot)" % (min_dv / 1000.0), 11, s.ink, true)
	s._text(384, 354, "X: Time of Flight (0.65..1.35 × Hohmann)   ·   Y: Departure Offset (days)", 10, s.muted)

	# Right mini-diagram: Heliocentric orbits + Hohmann/Lambert transfer ellipse
	s._text(938, 170, "Heliocentric Transfer Arc", 11, s.ink, true)
	var oc := Vector2(1071.0, 266.0)
	var r_from_au: float = maxf(_num(fp, "semi_major_axis_au", 1.0), 0.05)
	var r_to_au: float = maxf(_num(tp, "semi_major_axis_au", 1.524), 0.05)
	var r_max_au: float = maxf(maxf(r_from_au, r_to_au), 0.05)
	var r1_px: float = 28.0 + 48.0 * (r_from_au / r_max_au)
	var r2_px: float = 28.0 + 48.0 * (r_to_au / r_max_au)
	s.draw_circle(oc, 6.0, Color("f5b041"))
	s.draw_arc(oc, r1_px, 0.0, TAU, 48, s.muted, 1.5, true)
	s.draw_arc(oc, r2_px, 0.0, TAU, 48, s.ink, 1.5, true)
	var arc_pts := PackedVector2Array()
	var ang_rad: float = deg_to_rad(clampf(_num(tr, "transfer_angle_deg", 180.0), 30.0, 330.0))
	for ai in 33:
		var u: float = float(ai) / 32.0
		var th: float = u * ang_rad
		var rr: float = lerpf(r1_px, r2_px, 0.5 - 0.5 * cos(u * PI))
		arc_pts.append(oc + Vector2(rr * cos(th), -rr * sin(th)))
	if arc_pts.size() > 1:
		s.draw_polyline(arc_pts, s.accent, 2.6, true)
		s.draw_circle(arc_pts[0], 4.0, s.ink)
		s.draw_circle(arc_pts[arc_pts.size() - 1], 4.5, s.accent)
	s._text(938, 356, "Sun (center) · %.2f AU -> %.2f AU" % [r_from_au, r_to_au], 10, s.muted)

	var fid_s: String = _safe_token(str(fp.get("id", "earth")), ALLOWED_PLANETS, "earth")
	var tid_s: String = _safe_token(str(tp.get("id", "mars")), ALLOWED_PLANETS, "mars")
	s._text(372, 394, "Time of Flight: %.1f days (Hohmann %.1f d)   ·   Transfer Angle: %.1f°   ·   Synodic: %.1f d" % [_num(tr, "tof_days", 0.0), _num(tr, "hohmann_tof_days", 0.0), _num(tr, "transfer_angle_deg", 180.0), _num(tr, "synodic_period_days", 0.0)], 12, s.ink)
	s._text(372, 422, "CLI: fart propulsion transfer %s %s   ·   SHA-256: %s" % [fid_s, tid_s, _clip(str(ev.get("record_sha256", "")), 20)], 12, s.accent, true)

	# Bottom-right card: Departure C3, Hyperbolic Excess & Oberth Burns
	s._box(348, 464, 892, 286)
	s._text(372, 496, "Patched-Conic Oberth Departure / Arrival Budget & Residual", 16, s.ink, true)
	var c3: float = _num(tr, "departure_c3_km2_s2", 0.0)
	var vinf1: float = _num(tr, "departure_v_inf_m_s", 0.0) / 1000.0
	var dv_dep: float = _num(tr, "departure_burn_dv_m_s", 0.0) / 1000.0
	var vinf2: float = _num(tr, "arrival_v_inf_m_s", 0.0) / 1000.0
	var dv_arr: float = _num(tr, "arrival_capture_dv_m_s", 0.0) / 1000.0
	var dv_tot: float = _num(tr, "total_dv_m_s", 0.0) / 1000.0
	var lam_res: float = _num(tr, "tof_residual_rel", 0.0)
	s._text(372, 534, "Characteristic Energy C3 = %.2f km²/s²   ·   Total Mission Δv = %.3f km/s" % [c3, dv_tot], 15, s.accent, true)
	s._text(372, 566, "Departure: v_inf = %.3f km/s   ·   Parking-Orbit Oberth Burn Δv1 = %.3f km/s" % [vinf1, dv_dep], 13, s.ink)
	s._text(372, 594, "Arrival:   v_inf = %.3f km/s   ·   Capture Burn Δv2 = %.3f km/s" % [vinf2, dv_arr], 13, s.ink)
	s._line(372, 622, 1216)
	s._text(372, 650, "Lambert TOF Closure Residual: %s   ·   Porkchop Range: %.2f .. %.2f km/s" % [_sci(lam_res), min_dv / 1000.0, max_dv / 1000.0], 13, s.ink, true)
	s._text(372, 680, "Tune TOF or transfer angle via CLI/MCP:  fart propulsion transfer earth mars --tof-days 180 --transfer-angle-deg 150", 12, s.muted)
	s._text(372, 732, "Scope: coplanar circular-planet patched-conic universal Lambert; omits eccentricity, inclination, and gravity assists.", 11, s.muted)

func _draw_enclosure(s) -> void:
	var frame: Dictionary = active_frame()
	if frame.is_empty():
		return
	var cli_mode: String = _safe_token(str(frame.get("cli_mode", "reference")), ALLOWED_MODES, "reference")

	s._text(42, 164, "Enclosure Modes", 17, s.ink, true)
	s._text(42, 372, "Off-Grid Validation", 16, s.ink, true)

	# Top-right card: Synchronized Native Enclosure Stage
	s._box(348, 102, 892, 344)
	var mode_title: String = MODE_LABELS[mode_index]
	var rev: int = int(clampf(_num(frame, "presentation_revision", 0.0), 0.0, 1e9))
	s._text(372, 134, "Native Enclosure   /   %s   (rev %d)" % [mode_title, rev], 19, s.ink, true)

	var room_on: bool = bool(frame.get("spatial_room_active", false))
	var audio_on: bool = bool(frame.get("audio_active", false)) and not chill_muted
	var digest_var: Variant = frame.get("source_physics_digest", null)
	var digest_str: String = "none (no-occurrence conformance)" if digest_var == null else _clip(str(digest_var), 28)

	var stage_rect := Rect2(372, 150, 364, 176)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), stage_rect)
	if cli_mode == "no-occurrence":
		s._text(394, 198, "CONFORMANCE: NO OCCURRENCE", 16, s.accent, true)
		s._text(394, 226, "spatial_room_active = false", 14, s.ink)
		s._text(394, 248, "audio_active = false", 14, s.ink)
		s._text(394, 270, "Zero fabricated chamber, gas, or sound.", 13, s.muted)
		s._text(394, 294, "Source digest: none", 12, s.muted)
	elif cli_mode == "tiled-chamber":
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
		s._text(388, 308, "Authored Earth Tiled Chamber · Recoil view", 12, s.muted)
	elif cli_mode == "chill":
		s._text(394, 190, "Calm Scoreless Stream (Chill Mode)", 15, s.ink, true)
		s.draw_rect(Rect2(394, 212, 320, 14), s.soft)
		var bar_frac: float = 0.55 if s.reduced_motion else 0.68
		s.draw_rect(Rect2(394, 212, 320.0 * bar_frac, 14), s.accent)
		s._text(394, 254, "Reduced Motion: %s  ·  No Flashing: %s" % ["On" if s.reduced_motion else "Off", "On" if no_flashing else "Off"], 13, s.ink)
		s._text(394, 278, "Audio: %s  ·  Display Sleep Allowed: Yes" % ("Muted" if chill_muted else "Gentle"), 13, s.muted)
		s._text(394, 304, "Zero timers, zero scores, verified physics.", 12, s.muted)
	else:
		s.draw_rect(Rect2(414, 198, 108, 66), s.soft)
		s.draw_rect(Rect2(414, 198, 108, 66), s.ink, false, 1.8)
		s.draw_line(Vector2(522, 231), Vector2(688, 231), s.accent, 2.6, true)
		s.draw_circle(Vector2(692, 231), 5.0, s.accent)
		s._text(432, 236, "ref:rp1", 13, s.ink, true)
		s._text(544, 220, "Calibrated orifice -> observer", 12, s.muted)
		var stg: Variant = frame.get("staging", null)
		if stg is Dictionary:
			var l1: String = _clip("Stage: %s · %s" % [str((stg as Dictionary).get("spatial_stage", "")), str((stg as Dictionary).get("character_cue", ""))], 46)
			var l2: String = _clip("Exhibit: %s (truth=false)" % str((stg as Dictionary).get("replay_exhibit_ref", "")), 46)
			s._text(388, 286, l1, 12, s.ink)
			s._text(388, 308, l2, 12, s.muted)
		else:
			s._text(388, 300, "Biology-neutral Reference Enclosure (SI)", 12, s.muted)

	s._text(756, 168, "Source-Linked Captions & Provenance", 14, s.ink, true)
	s._text(756, 192, "Room: %s   ·   Audio: %s" % ["active" if room_on else "off", "active" if audio_on else "off"], 13, s.ink)
	s._text(756, 214, "Digest: %s" % digest_str, 12, s.muted)
	var raw_caps: Variant = frame.get("captions", [])
	var captions: Array = raw_caps if raw_caps is Array else []
	var cy: int = 240
	for i in mini(captions.size(), 3):
		s._text(756, cy, "• " + _clip(str(captions[i]), 58), 12, s.ink)
		cy += 22
	var raw_a11y: Variant = frame.get("accessibility_tree", [])
	var a11y_tree: Array = raw_a11y if raw_a11y is Array else []
	var a11y_count: int = a11y_tree.size() if a11y_tree.size() > 0 else int(clampf(_num(frame, "accessibility_nodes", 0.0), 0.0, 100000.0))
	s._text(756, 314, "Accessibility tree: %d semantic nodes synced to rev %d" % [a11y_count, rev], 12, s.accent, true)

	var proj: String = _clip(str(frame.get("projection_label", "")), 106)
	s._text(372, 356, "Projection: " + proj, 12, s.muted)
	var stg_box: Variant = frame.get("staging", null)
	if stg_box is Dictionary:
		s._text(372, 382, _clip("Translation card: %s   ·   Callback: %s" % [str((stg_box as Dictionary).get("translation_card_ref", "")), str((stg_box as Dictionary).get("callback_ref", ""))], 108), 12, s.ink)
	else:
		var raw_branches: Variant = mach_area.get("branches", [])
		var branches: Array = raw_branches if raw_branches is Array else []
		if branches.size() == 2 and branches[0] is Dictionary and branches[1] is Dictionary:
			s._text(372, 382, "Isentropic Mach-Area (A/A*=2.0, γ=1.4): subsonic Ma %.4f  |  supersonic Ma %.4f (neither chosen silently)" % [_num(branches[0], "mach", 0.0), _num(branches[1], "mach", 0.0)], 12, s.ink)
	s._text(372, 416, "CLI: fart enclosure inspect --mode %s" % cli_mode, 12, s.accent, true)

	# Bottom-right card: Off-Grid Domain Validation & Dual-Branch Reference
	s._box(348, 464, 892, 286)
	s._text(372, 498, "Off-Grid Domain Validation   /   Zero silent clamping (headless Rust CLI / worker)", 16, s.ink, true)
	s._text(372, 536, _clip(worker_status, 92), 15, s.accent if worker_is_error else s.ink, true)
	s._text(372, 566, _clip(worker_detail, 108), 13, s.muted)
	s._line(372, 600, 1216)
	s._text(372, 632, "Wolfram-Grade CLI & Persistent Worker Commands:", 14, s.ink, true)
	s._text(372, 660, "• fart calc convert 930 Pa_g Pa --ambient-pa 101325 --sigma 3 --ambient-sigma 4", 12, s.muted)
	s._text(372, 684, "• fart calc roots 2.0 --gamma 1.4   |   fart universe compare earth-standard gamow-low-c", 12, s.muted)
	s._text(372, 708, "• fart worker   (bounded persistent JSON-lines Rust engine, zero unverified subprocesses)", 12, s.muted)
