extends Control
## Desktop presentation of immutable quick records. No solver or network calls.

const Chamber = preload("res://scripts/chamber.gd")
var INK = Color("0b0f12")
var CARD = Color("11191e")
var EDGE = Color("253338")
var TEXT = Color("f2eee6")
var MUTED = Color("9aadb2")
var TRACE = Color("e4e4e4")
var GOLD = Color("ffb473")
const NAMES = ["Whisper", "Murmur", "Braaap", "Aftershock", "Thunderhead"]
const SCIENCE_NAMES = ["Level 1 (Low)", "Level 2 (Gentle)", "Level 3 (Ref)", "Level 4 (High)", "Level 5 (Peak)"]
const MODES = ["Experiment", "Compare", "Evidence"]
var KEEP = Color("192629")
var hosted_in_studio := false
var humor_on := true
var reduced_motion := false
var large_text := false
var records: Array
var selected := 2
var base := 0
var mode := 0
var sound_on := false
var playing := false
var cursor := 0.61
var scrubbing := false
var speed := 1.0
var elapsed := 0.0
var buttons := {}
var font := ThemeDB.fallback_font
var bold := FontVariation.new()
var chamber := Chamber.new()
var speaker := AudioStreamPlayer.new()
var save_dialog := FileDialog.new()
var status := ""
var notice_until := 0
var waveform := Rect2(464, 653, 747, 68)
var logo := preload("res://icon.svg")

func _ready() -> void:
	if DisplayServer.get_name() != "headless":
		get_window().min_size = Vector2i(960, 600)
	bold.base_font = font
	bold.variation_embolden = 0.58
	if not FileAccess.file_exists("res://records.json"):
		push_error("Generate the retained quick records with scripts/prepare_desktop.py before launch.")
		get_tree().quit(2)
		return
	var fa := FileAccess.open("res://records.json", FileAccess.READ)
	if fa == null or fa.get_length() > 32 * 1024 * 1024:
		if fa != null:
			fa.close()
		push_error("Unreadable or oversized res://records.json; rebuild with scripts/prepare_desktop.py.")
		get_tree().quit(3)
		return
	var raw_rec: String = fa.get_as_text()
	fa.close()
	var parsed: Variant = JSON.parse_string(raw_rec)
	if not (parsed is Array) or parsed.size() != 5:
		push_error("Corrupt res://records.json; rebuild with scripts/prepare_desktop.py.")
		get_tree().quit(3)
		return
	records = parsed
	add_child(speaker)
	speaker.volume_db = -14
	add_child(chamber)
	chamber.position = Vector2(339, 206 if hosted_in_studio else 194)
	chamber.size = Vector2(894, 260 if hosted_in_studio else 269)
	var top_btn_y: float = 86.0 if hosted_in_studio else 19.0
	var top_btn_h: float = 34.0 if hosted_in_studio else 42.0
	_button("export", "Save image", Rect2(1090, top_btn_y if hosted_in_studio else 21, 146, top_btn_h if hosted_in_studio else 38), _export)
	for i in 3:
		var mx: float = (336.0 + 138.0 * i) if hosted_in_studio else (412.0 + 147.0 * i)
		var mw: float = 130.0 if hosted_in_studio else 139.0
		_button("mode%d" % i, MODES[i], Rect2(mx, top_btn_y, mw, top_btn_h), _change_mode.bind(i))
	for i in 5:
		_button("run%d" % i, "0%d      %s" % [i + 1, NAMES[i]], Rect2(40, 164 + i * 68, 242, 58), _select.bind(i))
	_button("pin", "Pin as baseline", Rect2(40, 554, 242, 42), _pin)
	_button("audio", "Audio off", Rect2(40, 640, 242, 42), _toggle_sound)
	_button("motion", "Replay speed   1×", Rect2(40, 694, 242, 40), _speed)
	_button("play", "Replay", Rect2(354, 659, 93, 46), _play)
	_button("copy", "Copy command", Rect2(1019, 138 if hosted_in_studio else 123, 193, 38), _copy)
	save_dialog.file_mode = FileDialog.FILE_MODE_SAVE_FILE
	save_dialog.access = FileDialog.ACCESS_FILESYSTEM
	save_dialog.filters = PackedStringArray(["*.png ; PNG image"])
	save_dialog.title = "Save experiment image"
	save_dialog.use_native_dialog = true
	save_dialog.file_selected.connect(_save)
	add_child(save_dialog)
	_sync()
	set_process_input(false)

func _button(id: String, label: String, box: Rect2, action: Callable) -> void:
	var b := Button.new()
	b.text = label
	b.position = box.position
	b.size = box.size
	b.add_theme_font_size_override("font_size", 15)
	b.focus_mode = Control.FOCUS_ALL
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.pressed.connect(action)
	buttons[id] = b
	add_child(b)

func _style(bg: Color, line: Color, radius := 8, border_w := 1) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = bg
	style.border_color = line
	style.set_border_width_all(border_w)
	style.set_corner_radius_all(radius)
	return style

func _run_name(idx: int) -> String:
	return NAMES[idx] if humor_on else SCIENCE_NAMES[idx]

func _sync() -> void:
	if records.is_empty() or buttons.is_empty():
		return
	for i in 5:
		var rname := _run_name(i)
		var b_run: Button = buttons["run%d" % i]
		b_run.text = "0%d      %s" % [i + 1, rname]
		var rec_i: Dictionary = records[i]
		var dp_pa: float = float(rec_i.get("report", {}).get("inputs", {}).get("overpressure_pa", 0.0))
		b_run.accessibility_name = "Select record %d: %s, %.0f Pa peak gauge" % [i + 1, rname, dp_pa]
		b_run.tooltip_text = b_run.accessibility_name
	chamber.visible = mode == 0
	var rec: Dictionary = records[selected]
	var rep: Dictionary = rec.report
	chamber.envelope = rec.peaks
	chamber.phase = cursor
	chamber.strength = selected + 1
	if rep.has("exterior") and rep.exterior is Dictionary:
		chamber.exit_diameter_mm = float(rep.exterior.get("exit_diameter_m", 0.00113)) * 1000.0
		chamber.stroke_ratio_l_d = float(rep.exterior.get("stroke_ratio_l_d", 12.0))
		chamber.ring_fraction = float(rep.exterior.get("ring_fraction", 0.33))
	if rep.has("flow_regime") and rep.flow_regime is Dictionary:
		chamber.reynolds_d = float(rep.flow_regime.get("reynolds_d", 2500.0))
		chamber.initial_mach = float(rep.flow_regime.get("initial_mach", 0.12))
	chamber.queue_redraw()
	for i in 3:
		var b_mode: Button = buttons["mode%d" % i]
		b_mode.accessibility_name = "Replay view mode: %s" % MODES[i]
	buttons.export.accessibility_name = "Save experiment PNG image"
	buttons.export.tooltip_text = buttons.export.accessibility_name
	buttons.audio.text = "Audio on" if sound_on else "Audio off"
	buttons.audio.accessibility_name = "Replay audio playback: " + ("on" if sound_on else "off")
	buttons.motion.text = "Replay speed   " + str(speed) + "×"
	buttons.motion.accessibility_name = "Cycle replay speed, currently %s times" % str(speed)
	buttons.play.text = "Pause" if playing else ("Resume" if cursor > 0.0 and cursor < 1.0 and elapsed > 0 else "Replay")
	buttons.play.accessibility_name = buttons.play.text + " selected quick record"
	buttons.copy.visible = mode == 2
	buttons.copy.accessibility_name = "Copy equivalent fart CLI command to clipboard"
	buttons.pin.text = "Baseline pinned" if base == selected else "Pin as baseline"
	buttons.pin.accessibility_name = "Selected record is pinned as baseline" if base == selected else "Pin selected record as comparison baseline"
	for id in buttons:
		var b: Button = buttons[id]
		var active: bool = id == "mode%d" % mode or id == "run%d" % selected or (id == "audio" and sound_on)
		var fill: Color = KEEP if active else CARD
		var outline: Color = TEXT if active else EDGE
		if id.begins_with("mode") and not active:
			fill = INK
			outline = INK
		var primary: bool = id == "play"
		b.add_theme_stylebox_override("normal", _style(TRACE if primary else fill, TRACE if primary else outline))
		b.add_theme_stylebox_override("hover", _style(MUTED if primary else KEEP, TRACE))
		b.add_theme_stylebox_override("pressed", _style(GOLD if primary else KEEP, GOLD))
		b.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, GOLD, 8, 2))
		for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			b.add_theme_color_override(state, INK if primary else (TRACE if active else TEXT))
	queue_redraw()

func _select(i: int) -> void:
	selected = i
	playing = false
	speaker.stop()
	elapsed = 0
	cursor = 0.61
	_sync()

func _change_mode(i: int) -> void:
	mode = i
	_sync()

func _pin() -> void:
	base = selected
	_message("Baseline pinned. Select a different run to compare.")
	_sync()

func _toggle_sound() -> void:
	sound_on = not sound_on
	speaker.stop()
	_message("Play from low device volume." if sound_on else "Audio muted")
	_sync()

func _speed() -> void:
	speed = 0.5 if speed == 1.0 else (0.25 if speed == 0.5 else 1.0)
	_sync()

func _play() -> void:
	if playing:
		playing = false
		speaker.stop()
	else:
		if cursor >= 1 or elapsed == 0:
			cursor = 0
		playing = true
		if sound_on and cursor == 0:
			var clip := AudioStreamWAV.new()
			clip.format = AudioStreamWAV.FORMAT_16_BITS
			clip.mix_rate = 48000
			clip.data = Marshalls.base64_to_raw(records[selected].pcm)
			speaker.stream = clip
			speaker.play()
	_sync()

func _process(delta: float) -> void:
	if status != "" and Time.get_ticks_msec() > notice_until:
		status = ""
		queue_redraw()
	if not playing:
		return
	elapsed += delta
	var rm_scale: float = 0.55 if reduced_motion else 1.0
	cursor = minf(1.0, cursor + delta * speed * rm_scale / 2.6)
	chamber.phase = cursor
	chamber.queue_redraw()
	queue_redraw()
	if cursor >= 1.0:
		playing = false
		_sync()

func _message(text: String) -> void:
	status = text
	notice_until = Time.get_ticks_msec() + 3400
	queue_redraw()

func _copy() -> void:
	DisplayServer.clipboard_set("fart quick --preset %d --format json" % (selected + 1))
	_message("CLI command copied")

func _export() -> void:
	playing = false
	speaker.stop()
	_sync()
	save_dialog.current_file = "fart-lab-run-0%d.png" % (selected + 1)
	save_dialog.popup_centered_ratio(0.75)

static func _has_unsafe_segments(path: String) -> bool:
	if path.is_empty() or path.contains("://"):
		return true
	var normalized := path.replace("\\", "/")
	if normalized.begins_with("//"):
		return true
	var colon_idx := normalized.find(":")
	if colon_idx >= 0:
		# Only allow a Windows drive letter prefix like "C:/..."; reject NTFS ADS or other colons.
		var drive_ok := (
			colon_idx == 1
			and normalized.length() >= 3
			and normalized[2] == "/"
			and ((normalized.unicode_at(0) >= 65 and normalized.unicode_at(0) <= 90)
				or (normalized.unicode_at(0) >= 97 and normalized.unicode_at(0) <= 122))
			and normalized.find(":", 2) == -1
		)
		if not drive_ok:
			return true
	for part in normalized.split("/"):
		if part == "..":
			return true
	return false

static func _ancestors_have_symlink(path: String) -> bool:
	var cur := path.simplify_path()
	var reached_root := false
	for _depth in 64:
		var parent_path := cur.get_base_dir()
		var leaf := cur.get_file()
		# Allow OS-standard root symlinks like macOS /var -> /private/var and /tmp -> /private/tmp.
		if parent_path.is_empty() or parent_path == cur or parent_path == "/" or leaf.is_empty():
			reached_root = true
			break
		var dir := DirAccess.open(parent_path)
		# Fail closed if parent cannot be inspected or leaf is a symlink.
		if dir == null or dir.is_link(leaf):
			return true
		cur = parent_path
	return not reached_root

static func export_dir_allowed(dir_path: String) -> bool:
	if _has_unsafe_segments(dir_path) or not dir_path.is_absolute_path():
		return false
	if not DirAccess.dir_exists_absolute(dir_path):
		return false
	return not _ancestors_have_symlink(dir_path)

static func export_allowed(path: String, extension: String) -> bool:
	if _has_unsafe_segments(path) or not path.is_absolute_path():
		return false
	if path.get_extension().to_lower() != extension.to_lower():
		return false
	if DirAccess.dir_exists_absolute(path):
		return false
	var parent_path := path.get_base_dir()
	var parent := DirAccess.open(parent_path)
	if parent == null or parent.is_link(path.get_file()):
		return false
	return not _ancestors_have_symlink(parent_path)

func _save(path: String) -> void:
	await RenderingServer.frame_post_draw
	if not export_allowed(path, "png"):
		_message("Choose a local .png file without a symbolic link.")
		return
	var tex := get_viewport().get_texture()
	var img: Image = tex.get_image() if tex != null else null
	if img == null:
		_message("Image could not be captured.")
		return
	var result := img.save_png(path)
	_message("Image saved" if result == OK else "Image could not be saved")

func _input(event: InputEvent) -> void:
	if not visible or save_dialog.visible:
		return
	if not (event is InputEventKey) or not event.pressed or event.echo:
		return
	if event.ctrl_pressed or event.meta_pressed or event.alt_pressed:
		return
	var focus := get_viewport().gui_get_focus_owner()
	if focus is LineEdit or focus is TextEdit:
		return
	if event.keycode == KEY_SPACE and focus is BaseButton:
		return
	match event.keycode:
		KEY_1, KEY_2, KEY_3, KEY_4, KEY_5: _select(event.keycode - KEY_1)
		KEY_SPACE: _play()
		KEY_P: _pin()
		KEY_M: _toggle_sound()
		KEY_C: _change_mode(1)
		KEY_E: _change_mode(2)
		KEY_ESCAPE: _change_mode(0)
		KEY_LEFT, KEY_RIGHT: _seek(cursor + (0.04 if event.keycode == KEY_RIGHT else -0.04))
		_: return
	get_viewport().set_input_as_handled()

func _seek(t: float) -> void:
	cursor = clampf(t, 0, 1)
	elapsed = 0.01
	playing = false
	speaker.stop()
	_sync()

func _gui_input(event: InputEvent) -> void:
	if hosted_in_studio and event is InputEventMouseButton and event.position.y < 79:
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		scrubbing = event.pressed and waveform.has_point(event.position)
	if scrubbing and (event is InputEventMouseButton or event is InputEventMouseMotion):
		_seek((event.position.x - waveform.position.x) / waveform.size.x)

func _label(x: float, y: float, text: String, px := 15, tint := Color.TRANSPARENT, heavy := false) -> void:
	var eff_px: int = roundi(float(px) * 1.12) if (large_text and px <= 16) else px
	draw_string(bold if heavy else font, Vector2(x, y), text, HORIZONTAL_ALIGNMENT_LEFT, -1, eff_px, TEXT if tint == Color.TRANSPARENT else tint)

func _box(x: float, y: float, w: float, h: float, bg := Color.TRANSPARENT) -> void:
	draw_style_box(_style(CARD if bg == Color.TRANSPARENT else bg, EDGE, 12), Rect2(x, y, w, h))

func _rule(x: float, y: float, end: float) -> void:
	draw_line(Vector2(x, y), Vector2(end, y), EDGE, 1)

func _draw() -> void:
	if records.is_empty():
		return
	var r: Dictionary = records[selected].report
	if hosted_in_studio:
		draw_rect(Rect2(0, 79, 1280, 721), INK)
	else:
		draw_rect(Rect2(0, 0, 1280, 800), INK)
		draw_texture_rect(logo, Rect2(26, 7, 65, 65), false)
		_label(100, 48, "F.A.R.T. Lab", 25, TEXT, true)
		_rule(0, 80, 1280)
	_label(40, 121, "Run library", 22, TEXT, true)
	_label(40, 146, "Choose an intensity preset", 14, MUTED)
	_rule(40, 517, 282)
	_label(40, 542, "BASELINE     0%d   %s" % [base + 1, _run_name(base)], 13, GOLD, true)
	_label(40, 626, "PLAYBACK", 13, MUTED, true)
	draw_line(Vector2(316, 80), Vector2(316, 752), EDGE)
	_box(336, 128 if hosted_in_studio else 104, 900, 479 if hosted_in_studio else 503)
	if mode == 0:
		_experiment(r)
	elif mode == 1:
		_comparison(r)
	else:
		_evidence(r)
	_box(336, 624, 900, 110)
	_label(464, 649, "PCM ENVELOPE", 12, MUTED, true)
	_label(1033, 649, "%6.1f   /   %6.1f ms" % [cursor * r.listening.duration_s * 1000, r.listening.duration_s * 1000], 14, TRACE)
	_trace(records[selected].peaks, waveform, cursor)
	_rule(0, 752, 1280)
	draw_circle(Vector2(45, 776), 4, TRACE)
	_label(59, 781, status if status else "Local model     /     %s" % r.physics_audio_digest.left(16), 13, MUTED)
	_label(697, 781, "1–5  Run      Space  Replay      P  Pin      C  Compare      E  Evidence      M  Audio", 13, MUTED)

func _experiment(r: Dictionary) -> void:
	var dy: float = 18.0 if hosted_in_studio else 0.0
	_label(359, 138 + dy, "RUN  0%d     /     DISCHARGE" % (selected + 1), 13, TRACE, true)
	_label(358, 179 + dy, _run_name(selected), 34, TEXT, true)
	var proj_label := "Analytical starting-jet projection · Drag to tilt"
	var proj_w := font.get_string_size(proj_label, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x
	_label(1218.0 - proj_w, 139 + dy, proj_label, 13, MUTED)
	var spd_label := "Visual replay  %.2f×   /   Audio  1×" % speed
	var spd_w := font.get_string_size(spd_label, HORIZONTAL_ALIGNMENT_LEFT, -1, 14).x
	_label(1218.0 - spd_w, 166 + dy, spd_label, 14, GOLD)
	for i in range(22):
		for j in range(7 if not hosted_in_studio else 6):
			draw_circle(Vector2(365 + 40 * i, 210 + dy + 39 * j), 1, EDGE)
	for x in range(360, 1216, 10):
		draw_line(Vector2(x, 471 + dy * 0.5), Vector2(x, (465 if x % 50 == 0 else 468) + dy * 0.5), EDGE)
	_label(360, 495 + dy * 0.4, "Nozzle exit (x = 0)", 13, MUTED)
	var scope_label := "Reduced jet/ring projection · not 3D CFD"
	var scope_w := font.get_string_size(scope_label, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x
	_label(1218.0 - scope_w, 495 + dy * 0.4, scope_label, 13, MUTED)
	_rule(337, 514 + dy * 0.3, 1235)
	var tp_label := "4× true peak" if r.listening.has("intersample_true_peak_dbfs") else "Sample peak"
	var tp_val: float = r.listening.get("intersample_true_peak_dbfs", r.listening.true_peak_dbfs)
	var metrics := [
		["Discharge", "%.2f" % (r.accurate_elapsed_s * 1000), "ms"],
		["99% excess mass", "%.2f" % (r.milestones.t_99_s * 1000), "ms"],
		["Spring scale", "%.1f" % r.oscillator.fundamental_flutter_hz, "Hz"],
		[tp_label, "%.1f" % tp_val, "dBFS"]]
	for i in 4:
		var x := 359 + i * 223
		if i:
			draw_line(Vector2(x - 21, 535), Vector2(x - 21, 588), EDGE)
		var m: Array = metrics[i]
		_label(x, 544, m[0], 14, MUTED)
		_label(x, 583, m[1], 29, TEXT, true)
		_label(x + bold.get_string_size(m[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 29).x + 9, 582, m[2], 15, TRACE)

func _trace(peaks: Array, box: Rect2, progress: float) -> void:
	draw_line(Vector2(box.position.x, box.get_center().y), Vector2(box.end.x, box.get_center().y), EDGE, 1.0)
	for i in peaks.size():
		var t := float(i) / maxf(float(peaks.size() - 1), 1.0)
		var point := Vector2(box.position.x + t * box.size.x, box.get_center().y)
		var height := Vector2(0, maxf(1.1, float(peaks[i]) * 0.52 * box.size.y))
		draw_line(point - height, point + height, TRACE if t <= progress else MUTED, 1.7)
	var head := box.position + Vector2(progress * box.size.x, 3)
	draw_line(head, head + Vector2(0, box.size.y - 6), GOLD, 1.5)
	draw_circle(head, 3, GOLD)

func _values(r: Dictionary) -> Array:
	return [r.morphology.overpressure_pa, r.morphology.reservoir_volume_m3 * 1e6, r.morphology.aperture_area_m2 * 1e6, r.accurate_elapsed_s * 1000, r.oscillator.fundamental_flutter_hz, r.exterior.jet_kinetic_energy_j * 1000]

func _comparison(r: Dictionary) -> void:
	var dy: float = 16.0 if hosted_in_studio else 0.0
	_label(364, 151 + dy, "Run comparison", 26, TEXT, true)
	_label(364, 183 + dy, "Each preset changes multiple inputs. Differences cannot isolate a single cause.", 15, MUTED)
	var first := _values(records[base].report)
	var second := _values(r)
	var titles := ["Overpressure (Pa)", "Reservoir (mL)", "Opening (mm²)", "Discharge (ms)", "Spring scale (Hz)", "Jet energy (mJ)"]
	_label(365, 231 + dy, "QUANTITY", 13, MUTED, true)
	_label(605, 231 + dy, "0%d   %s" % [base + 1, _run_name(base)], 16, GOLD, true)
	_label(806, 231 + dy, "0%d   %s" % [selected + 1, _run_name(selected)], 16, TRACE, true)
	_label(1057, 231 + dy, "CHANGE", 13, MUTED, true)
	var step_y: float = 48.0 if hosted_in_studio else 52.0
	for i in titles.size():
		var y := 273 + dy + i * step_y
		_rule(365, y - 26, 1200)
		_label(365, y, titles[i], 16)
		_label(605, y, "%.3f" % first[i], 17, GOLD)
		_label(806, y, "%.3f" % second[i], 17, TRACE)
		_label(1057, y, "%+.3f" % (second[i] - first[i]), 17)
	_label(365, 588 if hosted_in_studio else 580, "P  Pin the selected run as a baseline. Use 1–5 to switch the second column.", 14, MUTED)

func _evidence(r: Dictionary) -> void:
	var dy: float = 16.0 if hosted_in_studio else 0.0
	_label(365, 152 + dy, "Run 0%d   /   Evidence" % (selected + 1), 26, TEXT, true)
	_label(365, 192 + dy, "fart quick --preset %d --format json" % (selected + 1), 18, TRACE)
	var rows := [
		["Account", r.preset_patch.preset_id + "    /    " + r.schema],
		["Clock", "Isothermal air surrogate, fixed opening. Time to pressure equilibrium."],
		["Mass-flow cross-check", "Relative error " + String.num_scientific(r.physics_audit.textbook_mass_flow_rel_err)],
		["Spring frequency", "Coupled RK4 valve & aeroacoustic decomposition; see JSON for modes."],
		["Audio", "Synthesized PCM, 48 kHz mono, 4× BS.1770-5 intersample true-peak checked."],
		["Scope", "An illustrative model. No empirical biological or listening safety claim."]]
	var row_step: float = 40.0 if hosted_in_studio else 42.0
	for i in rows.size():
		var y := 241 + dy + row_step * i
		_rule(365, y - 24, 1205)
		_label(365, y, rows[i][0], 15, MUTED)
		_label(582, y, rows[i][1], 15)
	_label(365, 512 if hosted_in_studio else 507, "PHYSICS + AUDIO    /    SHA-256", 12, GOLD, true)
	_label(365, 538 if hosted_in_studio else 535, r.physics_audio_digest, 15)
	_label(365, 582 if hosted_in_studio else 579, "The waveform shows 256 windows of absolute sample peaks. Time runs left to right.", 14, MUTED)

func _smoke() -> void:
	for i in 5:
		_select(i)
		if not (records[i].peaks.size() == 256):
			push_error("SMOKE FAIL: records[%d] peaks size != 256" % i)
			get_tree().quit(4)
			return
		if not (records[i].report.physics_audio_digest.length() == 64):
			push_error("SMOKE FAIL: records[%d] digest length != 64" % i)
			get_tree().quit(5)
			return
		_pin()
		_change_mode(1)
		_select((i + 1) % 5)
		if not (selected != base):
			push_error("SMOKE FAIL: selected == base after switch")
			get_tree().quit(6)
			return
		_change_mode(2)
		_seek(0.5)
		_play()
		_process(3.0)
		if not (not playing and cursor == 1.0):
			push_error("SMOKE FAIL: playback did not finish at cursor 1.0")
			get_tree().quit(7)
			return
		await get_tree().process_frame
	sound_on = true
	_play()
	if speaker.stream == null or speaker.stream.get_length() <= 0:
		push_error("SMOKE FAIL: library speaker stream empty")
		get_tree().quit(8)
		return
	sound_on = false
	status = ""
	base = 0
	_select(2)
	for i in [1, 2, 0]:
		_change_mode(i)
		await get_tree().process_frame
		if DisplayServer.get_name() != "headless" and OS.has_environment("LAB_SCREEN_DIR"):
			var dest := OS.get_environment("LAB_SCREEN_DIR").path_join(MODES[i] + ".png")
			if export_allowed(dest, "png"):
				await RenderingServer.frame_post_draw
				var tex := get_viewport().get_texture()
				var img: Image = tex.get_image() if tex != null else null
				if img != null:
					img.save_png(dest)
	return

func apply_palette(bg: Color, card: Color, line: Color, ink: Color, muted: Color, soft: Color, accent: Color) -> void:
	INK = bg
	CARD = card
	EDGE = line
	TEXT = ink
	MUTED = muted
	KEEP = soft
	TRACE = ink
	GOLD = accent
	chamber.trace_color = ink
	chamber.highlight = accent
	chamber.muted_color = muted
	_sync()
