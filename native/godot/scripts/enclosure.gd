extends RefCounted
## Page 8: Multiverse Fundamental Constants Lab (Earth CODATA SI default),
## Playable Real-Physics Soundboard & Kid-Friendly Character Stage (gated by Humor
## inside the Gear Settings panel), and 3.0 Native Reference Enclosure.
## Presentation only. Every constant, Planck scale, CERN dimensionless ledger,
## soundboard PCM16 clip, and enclosure frame comes directly from Rust via res://enclosure.json.
## Zero OS.execute / zero unverified subprocess execution.

const SUBTAB_LABELS = ["Worlds", "Sounds", "Nozzle", "3.0 Lab"]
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
var nozzles := []
var orbital_missions := []
var mach_area := {}

var subtab := 0 # 0 = Multiverse (Earth default), 1 = Sounds & Voices, 2 = De Laval Nozzle, 3 = 3.0 Enclosure
var universe_index := 0 # 0 = earth-standard (CODATA SI default)
var sound_bank := 0 # 0 = 6 Fun Presets, 1 = 5 Planetary Voices
var sound_index := 0
var nozzle_index := 0
var mode_index := 0
var no_flashing := true
var chill_muted := false
var fun_anim_t := 0.0
var fun_anim_dur := 0.85
var fun_anim_active := false

var worker_status := "Idle — select Valid Off-Grid Check or Test Invalid Input."
var worker_detail := "Verified continuous domain: 50..200 mL · 0.5..2.0 mm² · Cd 0.6..0.9 · 350..4200 Pa."
var worker_is_error := false
var host

func setup(studio) -> bool:
	host = studio
	if not FileAccess.file_exists("res://enclosure.json"):
		push_error("Missing res://enclosure.json; rebuild with scripts/prepare_desktop.py")
		studio.get_tree().quit(3)
		return false
	var fa := FileAccess.open("res://enclosure.json", FileAccess.READ)
	if fa == null or fa.get_length() > 16 * 1024 * 1024:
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
	nozzles = raw_nozzles
	orbital_missions = raw_orb if raw_orb is Array else []
	if modes.size() != 7 or worlds.size() != 7 or universes.size() < 8 or soundboard_presets.size() != 6 or voices.size() != 5 or nozzles.size() != 8:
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
	studio._btn("enc_snd_copy", "Copy CLI", Rect2(40, 544, 260, 36), copy_cli)

	# Sub-tab 2: 8 Aerospace / Cryogenic De Laval Nozzles + Copy CLI
	for i in mini(nozzles.size(), 8):
		var n_entry: Variant = nozzles[i]
		var raw_nlbl: String = str((n_entry as Dictionary).get("short_label", "Nozzle " + str(i))) if n_entry is Dictionary else ("Nozzle " + str(i))
		var nlbl: String = _clip(raw_nlbl, 22)
		studio._btn(
			"enc_noz" + str(i),
			nlbl,
			Rect2(40 + (i % 2) * 134, 178 + floori(float(i) / 2.0) * 40, 126, 34),
			select_nozzle.bind(i)
		)
		studio.controls["enc_noz" + str(i)].add_theme_font_size_override("font_size", 13)
		studio.controls["enc_noz" + str(i)].accessibility_name = "Select De Laval nozzle " + _clip(raw_nlbl, 48)
	studio._btn("enc_noz_copy", "Copy CLI", Rect2(40, 356, 260, 36), copy_cli)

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
	studio._btn("enc_chill_mute", "Audio: Active", Rect2(174, 492, 126, 36), toggle_chill_mute)
	studio._btn("enc_copy_cli", "Copy CLI", Rect2(40, 540, 260, 36), copy_cli)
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
	nozzle_index = clampi(idx, 0, nozzles.size() - 1)
	if host:
		host._sync()

func toggle_sound_bank() -> void:
	sound_bank = 1 - sound_bank
	sound_index = 0
	fun_anim_active = false
	fun_anim_t = 0.0
	if host:
		host.speaker.stop()
		host.status = "Switched to 5 Planetary Voices (Earth, Everest, Mars, Titan, Moon Vacuum)." if sound_bank == 1 else "Switched to 6 Two-Mass Valve Soundboard Presets."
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
	return voices if sound_bank == 1 else soundboard_presets

func active_sound() -> Dictionary:
	var lst: Array = active_sound_list()
	if sound_index >= 0 and sound_index < lst.size() and lst[sound_index] is Dictionary:
		return lst[sound_index]
	return {}

func active_nozzle() -> Dictionary:
	if nozzle_index >= 0 and nozzle_index < nozzles.size() and nozzles[nozzle_index] is Dictionary:
		return nozzles[nozzle_index]
	return {}

func play_soundboard(idx: int) -> void:
	var lst: Array = active_sound_list()
	if lst.is_empty():
		return
	sound_index = clampi(idx, 0, lst.size() - 1)
	play_active_sound()

func play_active_sound() -> void:
	var preset: Dictionary = active_sound()
	if preset.is_empty() or not host:
		return
	fun_anim_t = 0.0
	var sr_f: float = clampf(_num(preset, "sample_rate_hz", 48000.0), 8000.0, 96000.0)
	var samp_f: float = _num(preset, "samples", 0.0)
	fun_anim_dur = clampf(samp_f / sr_f, 0.25, 4.0) if samp_f > 0.0 else 0.85
	fun_anim_active = true
	var is_vac: bool = bool(preset.get("vacuum_silence", false))
	if is_vac:
		host.speaker.stop()
		host.status = "Lunar Vacuum: exact digital silence (-144.0 dBFS, zero acoustic medium)."
	elif not host.sound:
		host.status = "Audio is off — click Sound: Off (or press M) to hear the synthesized sound."
	elif chill_muted:
		host.status = "Audio is muted — click Sound: Off to unmute and hear the synthesized sound."
	else:
		var raw_b64_v: Variant = preset.get("pcm_base64", null)
		var raw_b64: String = raw_b64_v if raw_b64_v is String else ""
		if raw_b64.length() > 0 and raw_b64.length() <= 2_097_152:
			var pcm: PackedByteArray = Marshalls.base64_to_raw(raw_b64)
			if pcm.size() >= 2 and (pcm.size() % 2) == 0:
				var clip := AudioStreamWAV.new()
				clip.format = AudioStreamWAV.FORMAT_16_BITS
				clip.mix_rate = int(sr_f)
				clip.data = pcm
				if samp_f <= 0.0:
					fun_anim_dur = clampf(float(pcm.size() / 2) / sr_f, 0.25, 4.0)
				host.speaker.stop()
				host.speaker.stream = clip
				host.speaker.play()
				var allow: Array = ALLOWED_VOICES if sound_bank == 1 else ALLOWED_SOUNDS
				var safe_id: String = _safe_token(str(preset.get("id", allow[0])), allow, allow[0])
				host.status = "Playing %.1f kHz real-physics synthesis (%s)." % [sr_f / 1000.0, safe_id]
	host._sync()

func tick(delta: float) -> void:
	if not fun_anim_active:
		return
	var speed: float = 0.55 if (host and host.reduced_motion) else 1.0
	fun_anim_t += delta * speed
	if fun_anim_t >= maxf(fun_anim_dur + 0.18, 0.55):
		fun_anim_t = 0.0
		fun_anim_active = false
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
		else:
			var p: Dictionary = active_sound()
			var pid: String = str(p.get("id", "whoopee"))
			cmd = "fart quick --preset %s --format json" % _safe_token(pid, ALLOWED_SOUNDS, "whoopee")
	elif subtab == 2:
		var nz: Dictionary = active_nozzle()
		var nspec: Dictionary = nz.get("spec", {}) if nz.get("spec", null) is Dictionary else {}
		var nid: String = _safe_token(str(nspec.get("id", "earth-bench-de-laval")), ALLOWED_NOZZLES, "earth-bench-de-laval")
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
		if id == "enc_snd5" and sound_bank == 1:
			return false
		return id.begins_with("enc_snd")
	if subtab == 2:
		return id.begins_with("enc_noz")
	return id.begins_with("enc_mode") or id in ["enc_offgrid_ok", "enc_offgrid_bad", "enc_chill_flash", "enc_chill_mute", "enc_copy_cli"]

func control_active(id: String) -> bool:
	if id == "enc_sub" + str(subtab):
		return true
	if subtab == 0 and id == "enc_univ" + str(universe_index):
		return true
	if subtab == 1 and id == "enc_snd" + str(sound_index):
		return true
	if subtab == 2 and id == "enc_noz" + str(nozzle_index):
		return true
	if subtab == 3 and id == "enc_mode" + str(mode_index):
		return true
	return false

func sync_controls(s) -> void:
	s.controls.enc_chill_flash.text = "No Flashing: " + ("On" if no_flashing else "Off")
	s.controls.enc_chill_mute.text = "Audio: " + ("Muted" if chill_muted else "Active")
	var audio_ready: bool = bool(s.sound) and not chill_muted
	s.controls.enc_snd_audio.text = "Sound: " + ("On" if audio_ready else "Off")
	s.controls.enc_snd_audio.accessibility_name = "Soundboard audio " + ("on" if audio_ready else "off")
	s.controls.enc_snd_bank.text = "Bank: World Voices (5) ->" if sound_bank == 1 else "Bank: Valve Presets (6) ->"
	var lst: Array = active_sound_list()
	for i in 6:
		var btn: Button = s.controls["enc_snd" + str(i)]
		if i < lst.size() and lst[i] is Dictionary:
			var p: Dictionary = lst[i]
			var label: String = str(p.get("fun_title", "Sound")) if s.humor else str(p.get("science_title", "Preset"))
			btn.text = _clip(label, 24)
			btn.accessibility_name = ("Play sound preset " if s.humor else "Synthesize acoustic preset ") + _clip(label, 48)
	s.controls.enc_snd_play.text = "Play Sound!" if s.humor else "Synthesize"
	s.controls.enc_snd_play.accessibility_name = "Play selected real-physics acoustic preset"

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
	s._text(42, 164, "Funny Soundboard!" if fun_on else "Acoustic Presets (SI)", 17, s.ink, true)
	s._text(42, 622, "Toggle Humor in the top-right", 12, s.muted)
	s._text(42, 642, "Settings gear icon to switch", 12, s.muted)
	s._text(42, 662, "between Kid Fun & Pure SI Lab.", 12, s.muted)

	# Top-right stage card: Cartoon Character (when Humor ON) vs Valve Oscillator Schematic (when Humor OFF)
	s._box(348, 102, 892, 344)
	var heading: String = _clip(str(p.get("fun_title", "Sound")) if fun_on else str(p.get("science_title", "Preset")), 48)
	s._text(372, 134, ("Fun Sound Lab   /   " if fun_on else "Two-Mass Acoustic Synthesis   /   ") + heading, 20, s.ink, true)

	var stage_rect := Rect2(372, 152, 844, 212)
	s.draw_style_box(s._style(s.paper, s.faint, 12, 1), stage_rect)

	var bounce: float = sin(fun_anim_t * 22.0) * exp(-fun_anim_t * 3.8) if (fun_anim_active and not s.reduced_motion) else 0.0
	var recoil_shift: float = -22.0 * sin(minf(fun_anim_t * 4.5, PI)) if (fun_anim_active and not s.reduced_motion) else 0.0
	var puff_t: float = clampf(fun_anim_t / 0.85, 0.0, 1.0) if fun_anim_active else 0.0

	if fun_on:
		# Charming, wholesome, all-ages cartoon cheek-balloon / astro-buddy character reacting to real physics!
		var cx: float = 524.0 + recoil_shift
		var cy: float = 258.0
		var rx: float = 48.0 + bounce * 7.0
		var body_col: Color = Color("f6b89e") if not s.dark else Color("d99379")
		var style_id: String = str(p.get("character_style", "cheek-balloon"))
		if style_id == "whoopee-cushion":
			body_col = Color("e86d6d")
		elif style_id == "astro-butt":
			body_col = Color("c5d4e8")
		elif style_id == "bubble-cloud":
			body_col = Color("7fc8e8")
		elif style_id == "ninja-puff":
			body_col = Color("8a8f9e")
		# Two bouncy cartoon cheeks / balloon lobes
		s.draw_circle(Vector2(cx - 24.0, cy), rx * 0.78, body_col)
		s.draw_circle(Vector2(cx + 24.0, cy), rx * 0.78, body_col)
		s.draw_arc(Vector2(cx - 24.0, cy), rx * 0.78, 0.0, TAU, 36, s.ink, 2.2, true)
		s.draw_arc(Vector2(cx + 24.0, cy), rx * 0.78, 0.0, TAU, 36, s.ink, 2.2, true)
		# Cute rocket helmet rim for Space Rocket Pfft
		if style_id == "astro-butt":
			s.draw_arc(Vector2(cx, cy - 10.0), 62.0, PI * 1.1, PI * 1.9, 28, s.accent, 3.0, true)
		# Expressive googly eyes (wide-eyed during puff!)
		var eye_r: float = 11.0 if fun_anim_active else 9.0
		for ex in [-22.0, 22.0]:
			s.draw_circle(Vector2(cx + ex, cy - 12.0), eye_r, Color.WHITE)
			s.draw_arc(Vector2(cx + ex, cy - 12.0), eye_r, 0.0, TAU, 24, s.ink, 1.8, true)
			s.draw_circle(Vector2(cx + ex + (3.0 if fun_anim_active else 1.5), cy - 12.0), 4.2, s.ink)
		# Cute rosy cheeks + surprised "O" mouth when puffing, big grin at rest
		if fun_anim_active:
			s.draw_circle(Vector2(cx, cy + 16.0), 8.5, s.ink)
			s.draw_circle(Vector2(cx, cy + 16.0), 5.0, s.accent)
		else:
			s.draw_arc(Vector2(cx, cy + 10.0), 14.0, 0.2, PI - 0.2, 20, s.ink, 2.2, true)
		# Comical wavy toot-cloud & rings puffing out to the right!
		var cloud_base_x: float = cx + 68.0
		var is_vac_v: bool = bool(p.get("vacuum_silence", false))
		var puffs: int = 0 if is_vac_v else (4 if fun_anim_active else 2)
		for k in puffs:
			var prog: float = fmod(puff_t + float(k) * 0.22, 1.0) if fun_anim_active else (0.25 + float(k) * 0.35)
			var px: float = cloud_base_x + prog * 130.0
			var py: float = cy + sin(prog * 9.0 + float(k)) * 16.0
			var pr: float = 10.0 + prog * 18.0
			var alpha: float = clampf(1.0 - prog * 0.78, 0.15, 0.85)
			var puff_col := Color(Color("9ad98c" if not s.dark else "85d479"), alpha)
			s.draw_circle(Vector2(px, py), pr, puff_col)
			s.draw_arc(Vector2(px, py), pr, 0.0, TAU, 24, Color(s.ink, alpha * 0.6), 1.4, true)
		if is_vac_v:
			s._text(cloud_base_x + 4.0, cy - 18.0, "0 dB VACUUM!", 16, s.accent, true)
			s._text(cloud_base_x + 4.0, cy + 4.0, "(exact silence)", 12, s.muted)
		elif fun_anim_active:
			s._text(cloud_base_x + 12.0, cy - 42.0, "PFFFT!!" if style_id != "whoopee-cushion" else "BRAAAAP!!", 20, s.accent, true)
		else:
			s._text(cloud_base_x + 4.0, cy - 36.0, "Pick any sound!", 13, s.muted, true)
	else:
		# Biology-neutral scientific schematic when Humor is OFF
		s.draw_rect(Rect2(404, 204, 134, 104), s.soft)
		s.draw_rect(Rect2(404, 204, 134, 104), s.ink, false, 2.0)
		s._text(422, 250, "Reservoir V", 14, s.ink, true)
		s._text(422, 272, "%.0f mL" % _num(p, "volume_ml", 100.0), 13, s.muted)
		s.draw_line(Vector2(538, 256), Vector2(616, 256), s.ink, 3.0)
		s.draw_rect(Rect2(616, 224, 30, 64), s.accent)
		s._text(580, 210, "2-Mass Valve (k1=%.0f N/m)" % _num(p, "stiffness_k1_n_m", 72.0), 12, s.ink, true)
		var is_vac_s: bool = bool(p.get("vacuum_silence", false))
		if not is_vac_s:
			for ring in 4:
				var rad: float = 24.0 + float(ring) * 24.0 + (puff_t * 20.0 if fun_anim_active else 0.0)
				s.draw_arc(Vector2(666, 256), rad, -0.7, 0.7, 24, s.accent, 2.0, true)
		else:
			s._text(672, 260, "NO ACOUSTIC MEDIUM", 12, s.accent, true)

	# Real-time 64-bar Rust-synthesized acoustic waveform envelope on the right side of the stage!
	var wf_rect := Rect2(856, 168, 344, 180)
	s.draw_style_box(s._style(s.panel, s.faint, 8, 1), wf_rect)
	var sr_khz: float = clampf(_num(p, "sample_rate_hz", 48000.0), 8000.0, 96000.0) / 1000.0
	s._text(868, 188, "Real %.1f kHz Waveform Envelope (Rust)" % sr_khz, 12, s.ink, true)
	var wf_mid_y: float = 266.0
	s.draw_line(Vector2(868, wf_mid_y), Vector2(1188, wf_mid_y), s.faint, 1.0)
	var raw_peaks: Variant = p.get("waveform_peaks", [])
	var wpeaks: Array = raw_peaks if raw_peaks is Array else []
	var peak_count: int = mini(wpeaks.size(), 256)
	if peak_count > 0:
		var bar_w: float = 316.0 / float(peak_count)
		var play_prog: float = clampf(fun_anim_t / maxf(fun_anim_dur, 0.2), 0.0, 1.0) if fun_anim_active else -1.0
		for bi in peak_count:
			var pv: Variant = wpeaks[bi]
			var mag: float = clampf(float(pv), 0.0, 1.0) if (pv is int or pv is float) else 0.0
			var bh: float = maxf(mag * 62.0, 1.2)
			var bx: float = 868.0 + float(bi) * bar_w
			var b_frac: float = float(bi) / float(maxi(peak_count - 1, 1))
			var bcol: Color = s.accent if (play_prog >= 0.0 and b_frac <= play_prog) else s.muted
			s.draw_rect(Rect2(bx, wf_mid_y - bh, maxf(bar_w - 1.2, 1.5), bh * 2.0), bcol)
		if play_prog >= 0.0:
			var cur_x: float = 868.0 + play_prog * 316.0
			s.draw_line(Vector2(cur_x, 198.0), Vector2(cur_x, 336.0), s.ink, 1.6)
	s._text(868, 342, "4× TP: %.2f dBFS   ·   f0: %.1f Hz" % [_num(p, "intersample_true_peak_dbfs", -144.0), _num(p, "fundamental_hz", 0.0)], 11, s.muted)

	var caption: String = str(p.get("fun_caption", "")) if fun_on else str(p.get("science_caption", ""))
	s._text(372, 396, _clip(caption, 104), 14, s.ink, true)
	s._text(372, 424, "100% real-physics Rust synthesis (two-mass valve oscillator + monopole radiator) — zero pre-recorded MP3s!", 12, s.muted)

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
		s._text(372, 724, "Turning Humor off in the top-right Settings menu removes cartoon styling while keeping identical audio & physics.", 12, s.muted)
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
	s._text(372, 672, "Light, stiff valves (high k1 / small mass) oscillate fast -> high squeak. Heavy, floppy valves -> low rumble!", 13, s.muted)
	var safe_pid: String = _safe_token(str(p.get("id", "whoopee")), ALLOWED_SOUNDS, "whoopee")
	s._text(372, 700, "Physics+Audio SHA-256: %s   ·   CLI: fart quick --preset %s" % [sha, safe_pid], 12, s.accent, true)
	s._text(372, 724, "Turning Humor off in the top-right Settings menu removes cartoon styling while keeping identical audio & physics.", 12, s.muted)

func _draw_nozzle(s) -> void:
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

	s._text(42, 164, "De Laval Aerospace Nozzles", 17, s.ink, true)
	s._text(42, 424, "Aerospace Solver Legend", 15, s.ink, true)
	s._text(42, 450, "• Mach fill uses active Settings", 12, s.muted)
	s._text(42, 468, "  scientific colormap (Cividis/etc)", 12, s.muted)
	s._text(42, 492, "• Bright vertical bar = standing", 12, s.muted)
	s._text(42, 510, "  Rankine-Hugoniot normal shock", 12, s.muted)
	s._text(42, 534, "• Rays at exit = Prandtl-Meyer", 12, s.muted)
	s._text(42, 552, "  underexpanded expansion fan", 12, s.muted)
	s._text(42, 578, "• Redlich-Kwong Z flags real-gas", 12, s.muted)
	s._text(42, 596, "  departures (>2% from ideal gas)", 12, s.muted)
	s._text(42, 628, "CLI: fart propulsion nozzle|mission", 12, s.accent, true)

	# Top-right card: Mach-colored 33-station De Laval Cutaway + Centerline Mach/P Plot
	s._box(348, 102, 892, 344)
	var title: String = _clip(str(sp.get("display_name", "De Laval Nozzle")), 60)
	var reg_id: String = _clip(str(reg.get("id", "unknown")).to_upper(), 32)
	s._text(372, 134, _clip(title + "   [" + reg_id + "]", 88), 17, s.ink, true)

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
	s._text(372, 422, "CLI: fart propulsion nozzle %s   ·   SHA-256: %s" % [nid_safe, _clip(str(ev.get("record_sha256", "")), 20)], 12, s.accent, true)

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
	var mres: float = _num(ver, "mass_continuity_residual_rel", 0.0)
	var ds_r: float = _num(ver, "entropy_jump_over_r", 0.0)
	s._text(372, 530, "Specific Impulse I_sp = %.1f s   ·   c* = %.1f m/s   ·   Thrust Coeff C_F = %.3f   ·   Exit Mach = %.3f" % [isp, cstar, cf, me], 14, s.accent, true)
	s._text(372, 558, "Thrust F = %s N   ·   Mass Flow = %s kg/s   ·   Exit Speed = %.1f m/s" % [_sci(thrust), _sci(mdot), ve], 13, s.ink)
	var rg_var: Variant = rg_box.get("real_gas_chamber", null)
	if rg_var is Dictionary:
		var rg: Dictionary = rg_var
		var z_val: float = _num(rg, "compressibility_z", 1.0)
		var dep: float = _num(rg, "ideal_departure_pct", 0.0)
		var rg_warn: bool = bool(rg.get("real_gas_warning", false))
		s._text(372, 586, "Redlich-Kwong Real-Gas Z = %.4f (%+.2f%% vs ideal)   ·   Continuity Res: %s   ·   Δs/R = %.4f (2nd Law OK)" % [z_val, dep, _sci(mres), ds_r], 13, s.accent if rg_warn else s.muted, rg_warn)
	else:
		s._text(372, 586, "Continuity Residual: %s   ·   Entropy Jump Δs/R = %.4f (Second Law satisfied)" % [_sci(mres), ds_r], 13, s.muted)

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
	s._text(372, 732, "Scope: quasi-1D ideal-gas + adiabatic shock + Redlich-Kwong audit + 2-body Keplerian transfer (simulation only).", 11, s.muted)

func _draw_enclosure(s) -> void:
	var frame: Dictionary = active_frame()
	if frame.is_empty():
		return
	var cli_mode: String = _safe_token(str(frame.get("cli_mode", "reference")), ALLOWED_MODES, "reference")

	s._text(42, 164, "3.0 Enclosure Modes", 17, s.ink, true)
	s._text(42, 372, "Off-Grid Validation", 16, s.ink, true)

	# Top-right card: Synchronized 3.0 Native Enclosure Stage
	s._box(348, 102, 892, 344)
	var mode_title: String = MODE_LABELS[mode_index]
	var rev: int = int(clampf(_num(frame, "presentation_revision", 0.0), 0.0, 1e9))
	s._text(372, 134, "3.0 Native Enclosure   /   %s   (rev %d)" % [mode_title, rev], 19, s.ink, true)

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
