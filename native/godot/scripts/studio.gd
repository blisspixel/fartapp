extends Control
## Presentation only. Measurements and mission inputs come from the Rust bench.

const Library = preload("res://scripts/bench.gd")
const TABS = ["Lab", "Flight", "Pier 9", "Inference", "Relay"]
const THEMES = ["System", "Light", "Dark"]
const TASKS = ["Free play", "Last call", "Photo finish", "Perfect alibi"]
const DEFAULT = [2, 3, 2, 1]
const LABELS = ["Volume", "Opening", "Flow coefficient", "Overpressure"]
const UNITS = ["%.0f mL", "%.2f mm²", "%.2f Cd", "%.0f Pa"]
const PROFILE = "user://appearance.cfg"
var ink: Color
var paper: Color
var panel: Color
var faint: Color
var soft: Color
var muted: Color
var accent: Color
var dark := false
var scheme := 0
var humor := true
var page := 0
var mission := 0
var reachable := true
var data: Dictionary
var pick := DEFAULT.duplicate()
var pin := DEFAULT.duplicate()
var undo := []
var current: Dictionary
var reference: Dictionary
var knobs := []
var controls := {}
var pair_delay := 0.0
var first := AudioStreamPlayer.new()
var running := false
var sound := false
var phase := 0.43
var duration := 0.08
var scored := false
var wins := {}
var hint := false
var mass := 5
var assisted := false
var body: ImageTexture
var dock_key := ""
var study := 0
var revealed := false
var pattern := [0, 0, 0]
var status := ""
var check := false
var designer := preload("res://scripts/designer.gd").new()
var response := preload("res://scripts/response_map.gd").new()
var map_mode := false
var chart := Rect2(417, 248, 796, 154)
var dragging := false
var spectrum: ImageTexture
var peaks := PackedVector2Array()
var speaker := AudioStreamPlayer.new()
var library := Library.new()
var font := ThemeDB.fallback_font
var bold := FontVariation.new()
var logo := preload("res://icon.svg")
var file := FileDialog.new()
var pending_csv := ""

func _ready() -> void:
	check = "--smoke" in OS.get_cmdline_user_args() or "--film" in OS.get_cmdline_user_args()
	bold.base_font = font
	bold.variation_embolden = 0.51
	body = _moon()
	data = JSON.parse_string(FileAccess.get_file_as_string("res://bench.json"))
	if data.get("runs", []).size() != 784 or data.dock.size() != 63:
		push_error("Rebuild the bench data with scripts/prepare_desktop.py")
		get_tree().quit(3)
		return
	var config := ConfigFile.new()
	if not check and config.load(PROFILE) == OK:
		scheme = clampi(int(config.get_value("lab", "theme", 0)), 0, 2)
		humor = bool(config.get_value("lab", "humor", true))
	library.visible = false
	add_child(library)
	library.size = Vector2(1280, 800)
	add_child(first)
	first.volume_db = -14
	add_child(speaker)
	speaker.volume_db = -14
	for i in TABS.size():
		_btn("tab" + str(i), TABS[i], Rect2(241 + i * 91, 20, 88, 38), _page.bind(i))
	_btn("scale", "Scale", Rect2(696, 20, 66, 38), _page.bind(6))
	_btn("library", "Replays", Rect2(764, 20, 86, 38), _page.bind(5))
	_btn("designer","Designer",Rect2(852,20,102,38),_page.bind(7))
	_btn("assist", "", Rect2(731, 104, 222, 42), _assist)
	_btn("back", "Back to lab", Rect2(913, 21, 151, 38), _page.bind(0))
	_btn("jokes", "", Rect2(964, 20, 136, 38), _jokes)
	_btn("scheme", "", Rect2(1112, 20, 128, 38), _theme_next)
	for i in 4:
		var slider := HSlider.new()
		slider.position = Vector2(46, 200 + 86 * i)
		slider.size = Vector2(245, 30)
		slider.max_value = data.axes[i].size() - 1
		slider.step = 1
		slider.focus_mode = Control.FOCUS_ALL
		slider.accessibility_name = LABELS[i]
		slider.value_changed.connect(_adjust.bind(i))
		knobs.append(slider)
		add_child(slider)
	_btn("pin", "Pin run", Rect2(42, 558, 120, 40), _pin)
	_btn("restore", "Restore pin", Rect2(172, 558, 124, 40), _restore)
	_btn("undo", "Undo", Rect2(42, 609, 120, 40), _undo)
	_btn("reset", "Reset", Rect2(172, 609, 124, 40), _set_run.bind(DEFAULT))
	_btn("csv", "Export CSV", Rect2(42, 690, 120, 40), _export)
	_btn("copy", "Copy CLI", Rect2(172, 690, 124, 40), _copy)
	_btn("pair", "Hear A / B", Rect2(588,104,138,42), _pair)
	_btn("map", "", Rect2(736,104,218,42), _map)
	_btn("play", "", Rect2(1106, 104, 130, 42), _play)
	_btn("sound", "", Rect2(973, 104, 122, 42), _audio)
	_btn("task", "", Rect2(373, 681, 175, 42), _mission)
	_btn("hint", "Hint", Rect2(1144, 681, 81, 42), _hint)
	_btn("lighter", "−", Rect2(961, 547, 48, 40), _load_mass.bind(-1))
	_btn("heavier", "+", Rect2(1174, 547, 48, 40), _load_mass.bind(1))
	_btn("left", "", Rect2(462, 644, 210, 48), _choose.bind(0))
	_btn("right", "", Rect2(690, 644, 210, 48), _choose.bind(1))
	_btn("again", "Start over", Rect2(1000, 644, 170, 48), _restart)
	_btn("study", "", Rect2(70, 644, 304, 48), _study)
	_btn("reveal", "", Rect2(424, 644, 260, 48), _reveal)
	for i in 3:
		_btn("switch"+str(i), "", Rect2(111 + 200 * i, 486, 173, 46), _shift.bind(i))
	file.file_mode = FileDialog.FILE_MODE_SAVE_FILE
	file.access = FileDialog.ACCESS_FILESYSTEM
	file.filters = PackedStringArray(["*.csv ; Data table"])
	file.use_native_dialog = true
	file.file_selected.connect(_save)
	add_child(file)
	if DisplayServer.has_method("set_system_theme_change_callback"):
		DisplayServer.set_system_theme_change_callback(_palette)
	designer.setup(self)
	_palette()
	_refresh()
	if "--film" in OS.get_cmdline_user_args():
		designer.film(OS.get_cmdline_user_args())
	elif check:
		_smoke.call_deferred()

func _btn(id: String, title: String, box: Rect2, action: Callable) -> void:
	var button := Button.new()
	button.text = title
	button.position = box.position
	button.size = box.size
	button.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	button.add_theme_font_size_override("font_size", 15)
	button.pressed.connect(action)
	controls[id] = button
	add_child(button)

func _style(bg: Color, border: Color, radius := 9) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(1)
	s.set_corner_radius_all(radius)
	return s

func _palette() -> void:
	dark = scheme == 2 or (scheme == 0 and DisplayServer.is_dark_mode())
	paper = Color("161616" if dark else "f8f8f7")
	panel = Color("1d1d1d" if dark else "ffffff")
	faint = Color("363636" if dark else "dededb")
	soft = Color("303030" if dark else "ebebe9")
	ink = Color("f3f3f2" if dark else "1a1a19")
	muted = Color("ababaa" if dark else "61615f")
	accent = Color("ffb473" if dark else "a33e0e")
	library.apply_palette(paper, panel, faint, ink, muted, soft, accent)
	for slider in knobs + designer.sliders:
		var track := _style(muted, muted, 2)
		track.content_margin_top = 2
		track.content_margin_bottom = 2
		slider.add_theme_stylebox_override("slider", track)
		for state in ["grabber_area", "grabber_area_highlight"]:
			slider.add_theme_stylebox_override(state, _style(ink, ink, 2))
		var dot := Image.create_empty(20, 20, false, Image.FORMAT_RGBA8)
		for x in 20:
			for y in 20:
				dot.set_pixel(x, y, Color(ink, clampf(9.5 - Vector2(x - 9.5, y - 9.5).length(), 0, 1)))
		for id in ["grabber", "grabber_highlight"]:
			slider.add_theme_icon_override(id, ImageTexture.create_from_image(dot))
		slider.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, accent))
	if not current.is_empty():
		_sync()

func _theme_next() -> void:
	scheme = (scheme + 1) % 3
	_palette()
	_preferences()

func _preferences() -> void:
	if check:
		return
	var config := ConfigFile.new()
	config.set_value("lab", "theme", scheme)
	config.set_value("lab", "humor", humor)
	config.save(PROFILE)

func _jokes() -> void:
	humor = not humor
	_preferences()
	_sync()

func _page(next: int) -> void:
	speaker.stop()
	_cancel_pair()
	library.speaker.stop()
	library.playing = false
	library._sync()
	if page == 7:
		designer.active = false
		_render_audio()
	page = next
	library.visible = page == 5
	library.set_process_input(library.visible)
	running = false
	dragging = false
	scored = false
	status = ""
	phase = 0.0 if page == 1 else 0.43
	_sync()

func _sync() -> void:
	controls.pulse.text = "Stop" if designer.active else "Pulse"
	for slider in designer.sliders:
		slider.visible = page == 7
	controls.map.text = "Show traces" if map_mode else "Response map"
	controls.assist.text = "Engine   +5 mm/s" if assisted else "Engine   Off"
	controls.scheme.text = "Theme   " + THEMES[scheme]
	controls.jokes.text = "Humor   " + ("on" if humor else "off")
	controls.play.text = "Pause" if running else ("Resume" if scored and phase < 1 else ("Launch" if page == 1 else ("Run" if mission == 0 else "Test")))
	controls.sound.text = "Sound   " + ("on" if sound else "off")
	controls.task.text = TASKS[mission] + "    ›"
	controls.hint.text = ("Hide" if hint else "Hint") if reachable else "Repin"
	controls.hint.tooltip_text = "" if reachable else "Replace the pin with a solvable starting run. Keep the current run."
	controls.study.text = (["Fixed coefficient", "One changed run", "Hidden bias"][study] if revealed else ["Case A", "Case B", "Case C"][study]) + "    ›"
	controls.reveal.text = "Hide fourth reading" if revealed else "Reveal fourth reading"
	var obs: Dictionary = data.dock[dock_key]
	for i in 3:
		controls["switch"+str(i)].text = "Phase %d    +1" % (i+1)
	for i in 2:
		controls[["left","right"][i]].text = str(obs.choices[i]).capitalize() if obs.choices.size() else ""
	for slider in knobs:
		slider.visible = page < 2
	for id in controls:
		var b: Button = controls[id]
		var nav: bool = id.begins_with("tab") or id in ["scheme", "jokes", "library","scale","designer"]
		b.visible = (
			(nav and page != 5)
			or (page == 5 and id == "back")
			or (page == 7 and (id.begins_with("form") or id in ["pulse","designcopy","sound","evidence"]))
			or (page < 2 and id in ["pin","restore","undo","reset","copy","csv","play","sound"])
			or (page == 0 and id in ["task","hint","map","pair"])
			or (page == 1 and id in ["lighter","heavier","assist"])
			or (page == 2 and id in ["left","right"] and obs.choices.size() > 0)
			or (page in [2,4] and id == "again")
			or (page == 3 and id in ["study","reveal"])
			or (page == 4 and id.begins_with("switch"))
		)
		if not b.visible:
			continue
		var active: bool = id == "tab"+str(page) or (id=="scale" and page==6) or (id=="designer" and page==7) or (id=="form"+str(designer.who) and designer.pick==designer.PRESETS[designer.who])
		var primary: bool = id in ["play", "reveal", "pulse"]
		var fill := ink if primary else (soft if active else (paper if nav else panel))
		var text := paper if primary else ink
		b.add_theme_stylebox_override("normal", _style(fill, fill if nav or primary else faint))
		b.add_theme_stylebox_override("hover", _style(fill, muted))
		b.add_theme_stylebox_override("pressed", _style(fill, ink))
		b.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, accent))
		for state in ["font_color","font_hover_color","font_pressed_color","font_focus_color"]:
			b.add_theme_color_override(state, text)
	queue_redraw()

func _record(indices: Array) -> Dictionary:
	var offset := 0
	for i in 4:
		offset = offset * data.axes[i].size() + int(indices[i])
	return data.runs[offset]

func _refresh() -> void:
	current = _record(pick)
	reference = _record(pin)
	_check_mission()
	for i in 4:
		knobs[i].set_value_no_signal(pick[i])
		knobs[i].tooltip_text = LABELS[i] + "   " + UNITS[i] % data.axes[i][pick[i]]
		knobs[i].accessibility_name = knobs[i].tooltip_text
	duration = maxf(maxf(current.elapsed_s, reference.elapsed_s),current.samples/48000.0)
	_render_audio()
	_stop()

func _render_audio() -> void:
	var bins := Marshalls.base64_to_raw(current.spectrum)
	var img := Image.create_empty(96, 64, false, Image.FORMAT_RGB8)
	for x in 96:
		for y in 64:
			img.set_pixel(x, 63 - y, _heat(bins[x*64+y] / 80.0))
	spectrum = ImageTexture.create_from_image(img)
	var pcm := Marshalls.base64_to_raw(current.pcm)
	var clip := AudioStreamWAV.new()
	clip.format = AudioStreamWAV.FORMAT_16_BITS
	clip.mix_rate = 48000
	clip.data = pcm
	speaker.stream = clip
	peaks.clear()
	for i in 512:
		var limits := Vector2(1,-1)
		for j in range(int(i * current.samples / 512), int((i + 1) * current.samples / 512)):
			var v := pcm.decode_s16(2*j) / 32768.0
			limits.x = minf(limits.x, v)
			limits.y = maxf(limits.y, v)
		peaks.append(limits)

func _heat(v: float) -> Color:
	var colors := [Color("111116"), Color("31293c"), Color("87444a"), Color("d96f39"), Color("ffcc79"), Color("fff8db")]
	var scaled := clampf(v * 5.0, 0, 5)
	var i := mini(4, int(scaled))
	return colors[i].lerp(colors[i+1], scaled-i)

func _stop() -> void:
	running = false
	scored = false
	phase = 0.0 if page == 1 else 0.43
	status = ""
	speaker.stop()
	_cancel_pair()
	_sync()

func _set_run(next: Array) -> void:
	if next != pick:
		undo.append(pick.duplicate())
		if undo.size() > 64:
			undo.pop_front()
		pick = next.duplicate()
	_refresh()

func _adjust(value: float, i: int) -> void:
	var next := pick.duplicate()
	next[i] = int(value)
	_set_run(next)

func _map() -> void:
	map_mode = not map_mode
	_stop()

func _pin() -> void:
	pin = pick.duplicate()
	_refresh()
	status = "Pinned. Change a setting to compare."

func _restore() -> void:
	_set_run(pin)

func _undo() -> void:
	if undo.size():
		pick = undo.pop_back()
		_refresh()
	else:
		status = "No earlier change."
		queue_redraw()

func _assist() -> void:
	assisted = not assisted
	_stop()

func _load_mass(step: int) -> void:
	mass = clampi(mass + step, 0, 9)
	_stop()

func _hint() -> void:
	if not reachable:
		pin = [2,2,2,1] if mission == 3 else DEFAULT.duplicate()
		_refresh()
		status = "Starter pinned. Current run unchanged."
		return
	hint = not hint
	queue_redraw()
	_sync()

func _mission() -> void:
	mission = (mission + 1) % TASKS.size()
	hint = false
	_check_mission()
	_stop()

func _study() -> void:
	study = (study+1)%3
	revealed = false
	_sync()

func _reveal() -> void:
	revealed = not revealed
	_sync()

func _choose(i: int) -> void:
	var node: Dictionary = data.dock[dock_key]
	if i < node.choices.size():
		dock_key += ("" if dock_key.is_empty() else "/") + str(node.choices[i])
	_sync()

func _restart() -> void:
	if page == 2:
		dock_key = ""
	elif page == 4:
		pattern = [0,0,0]
	_sync()

func _shift(i: int) -> void:
	pattern[i] = (pattern[i]+1)%5
	_sync()

func _audio() -> void:
	sound = not sound
	speaker.stop()
	_cancel_pair()
	status = "Start at low volume. Audio plays at original speed." if sound else "Audio off."
	_sync()

func _cancel_pair() -> void:
	pair_delay = 0
	first.stop()

func _pair() -> void:
	if not sound:
		status = "Enable Sound at low volume to hear the pin, then the current run."
		queue_redraw()
		return
	_stop()
	var clip := AudioStreamWAV.new()
	clip.format = AudioStreamWAV.FORMAT_16_BITS
	clip.mix_rate = 48000
	clip.data = Marshalls.base64_to_raw(reference.pcm)
	first.stream = clip
	first.play()
	pair_delay = clip.get_length() + 0.55
	status = "A   /   Pinned run"

func _play() -> void:
	_cancel_pair()
	status = ""
	if page == 0 and map_mode:
		map_mode = false
	if running:
		running = false
		speaker.stop()
		_cancel_pair()
	else:
		if phase >= 1.0 or not scored or map_mode:
			phase = 0
			if sound:
				speaker.play()
		running = true
		scored = true
		if page == 0 and mission:
			hint = false
			if _won():
				wins[mission] = true
	_sync()

func _process(delta: float) -> void:
	if page==7:
		designer.tick(delta)
		return
	if status == "B   /   Current run" and not speaker.playing:
		status = ""
		queue_redraw()
	if pair_delay > 0:
		pair_delay -= delta
		if pair_delay <= 0 and sound:
			speaker.play()
			status = "B   /   Current run"
			queue_redraw()
	if not running:
		return
	phase = minf(1, phase + delta / (4.0 if page == 1 else 2.4))
	if phase == 1:
		running = false
		_sync()
	queue_redraw()

func _solutions() -> Array:
	var idx := int(reference.grid_index)
	match mission:
		1: return data.missions.last
		2: return data.missions.photo[idx]
		3: return data.missions.alibi[idx]
	return []

func _check_mission() -> void:
	reachable = mission == 0 or not _solutions().is_empty()
	if not reachable:
		hint = false

func _won() -> bool:
	return _solutions().has(current.grid_index)

func _input(event: InputEvent) -> void:
	if library.save_dialog.visible or file.visible or not event is InputEventKey or not event.pressed or event.echo:
		return
	if event.keycode == KEY_F6:
		_page((page + 1) % 8)
	elif page == 7:
		match event.keycode:
			KEY_SPACE: designer.play()
			KEY_M: _audio()
			KEY_COMMA, KEY_PERIOD: designer.seek(designer.elapsed*48000.0/designer.row.samples + (0.005 if event.keycode==KEY_PERIOD else -0.005))
			_: return
	elif page == 0 and not map_mode and event.keycode in [KEY_COMMA, KEY_PERIOD]:
		_seek(phase + (0.01 if event.keycode == KEY_PERIOD else -0.01))
	elif page < 2:
		match event.keycode:
			KEY_SPACE: _play()
			KEY_M: _audio()
			KEY_P: _pin()
			KEY_Z: _undo()
			KEY_R: _restore()
			_: return
	else:
		return
	get_viewport().set_input_as_handled()

func _gui_input(event: InputEvent) -> void:
	if page == 7:
		if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
			dragging = event.pressed and designer.GRAPH.has_point(event.position)
		if dragging and (event is InputEventMouseMotion or event is InputEventMouseButton):
			designer.seek((event.position.x-designer.GRAPH.position.x)/designer.GRAPH.size.x)
		return
	if page != 0:
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		dragging = event.pressed and (response.PLOT if map_mode else Rect2(400,220,820,440)).has_point(event.position)
	if dragging and (event is InputEventMouseMotion or event is InputEventMouseButton):
		if map_mode:
			var next := response.select(event.position,data.axes,pick)
			if pick != next:
				_set_run(next)
			return
		_seek((event.position.x - chart.position.x) / chart.size.x)

func _seek(position_fraction: float) -> void:
	phase = clampf(position_fraction, 0, 1)
	running = false
	scored = false
	status = ""
	speaker.stop()
	_cancel_pair()
	_sync()

func _command() -> String:
	return "fart bench %d %.2f %.2f %d" % [current.volume_ml, current.area_mm2, current.cd, current.overpressure_pa]

func _copy() -> void:
	DisplayServer.clipboard_set(_command())
	status = _command() + "   copied"
	queue_redraw()

func _csv() -> String:
	var rows := "record_sha256,volume_ml,area_mm2,cd,overpressure_pa,time_s,gauge_pa,flow_kg_s,thrust_n\n"
	for point in current.trace:
		rows += current.record_sha256 + "," + ",".join([current.volume_ml,current.area_mm2,current.cd,current.overpressure_pa]) + "," + JSON.stringify(point, "", true, true).trim_prefix("[").trim_suffix("]") + "\n"
	return rows

func _export() -> void:
	pending_csv = _csv()
	file.current_file = "vent-" + current.record_sha256.left(12) + ".csv"
	file.popup_centered_ratio(0.7)

func _save(path: String) -> void:
	if pending_csv.is_empty() or not Library.export_allowed(path,"csv"):
		status = "Choose a local .csv file without a symbolic link."
		queue_redraw()
		return
	var out := FileAccess.open(path, FileAccess.WRITE)
	status = "Could not save data."
	if out:
		out.store_string(pending_csv)
		out.flush()
		if out.get_error() == OK:
			status = "Trace exported in SI units."
		out.close()
	queue_redraw()

func _text(x: float, y: float, s: String, px := 15, color := Color.TRANSPARENT, heavy := false) -> void:
	draw_string(bold if heavy else font, Vector2(x,y), s, HORIZONTAL_ALIGNMENT_LEFT, -1, px, ink if color == Color.TRANSPARENT else color)

func _box(x: float,y: float,w: float,h: float) -> void:
	draw_style_box(_style(panel, faint, 14), Rect2(x,y,w,h))

func _line(x: float, y: float, end: float) -> void:
	draw_line(Vector2(x,y), Vector2(end,y), faint, 1)

func _draw() -> void:
	if current.is_empty() or page == 5:
		return
	draw_rect(Rect2(0,0,1280,800), paper)
	draw_texture_rect(logo, Rect2(35,15,48,48), false)
	_text(94,47,"F.A.R.T. Lab",22,ink,true)
	_line(0,78,1280)
	if page==7:
		designer.draw(self)
		return
	if page < 2:
		_sidebar()
		_text(352,136,"Discharge" if page == 0 else "Transfer orbit",29,ink,true)
		match page:
			0: _lab()
			1: _flight()
		_text(42,779,status if status else "Run   " + current.record_sha256.left(16) + "     /     Simulated air at 293.15 K",13,muted)
		_text(725,779,"Space   Run       M   Sound       P   Pin       R   Restore       Z   Undo       F6   View",13,muted)
	else:
		match page:
			2: _dock()
			3: _analysis()
			4: _relay()
			6: _scale_view()
		_text(42,779,"Offline   /   F6 cycles views",13,muted)

func _sidebar() -> void:
	draw_line(Vector2(324,78),Vector2(324,750),faint)
	_text(42,135,"Conditions",22,ink,true)
	for i in 4:
		var y := 188 + i*86
		_text(44,y,LABELS[i],15,muted)
		var label: String = UNITS[i] % data.axes[i][pick[i]]
		_text(290-bold.get_string_size(label,HORIZONTAL_ALIGNMENT_LEFT,-1,16).x,y,label,16,ink,true)
		_text(44,y+54,str(data.axes[i][0]),12,muted)
		var high := str(data.axes[i][-1])
		_text(290-font.get_string_size(high,HORIZONTAL_ALIGNMENT_LEFT,-1,12).x,y+54,high,12,muted)
	_line(42,520,294)
	_text(43,545,"Pin   %d mL  /  %.2f mm²  /  %.2f  /  %d Pa" % [reference.volume_ml,reference.area_mm2,reference.cd,reference.overpressure_pa],13,muted)
	_line(42,670,294)

func _lab() -> void:
	if map_mode:
		response.paint(self)
		_mission_card()
		return
	_box(350,165,888,289)
	_text(374,200,"Initial flow",14,muted)
	_text(462,200,"%.2f mg/s" % (current.trace[0][2]*1e6),16,ink,true)
	_text(610,200,"Excess mass",14,muted)
	_text(710,200,"%.3f mg" % (current.excess_kg*1e6),16,ink,true)
	_text(829,200,"99% released",14,muted)
	_text(940,200,"%.2f ms" % (current.t99_s*1000),16,ink,true)
	_text(1071,200,"Pin  %.2f ms" % (reference.t99_s*1000),14,muted)
	_line(373,217,1215)
	_plot(1, "Gauge pressure", "Pa", 1, 250, 55)
	_plot(2, "Mass flow", "mg/s", 1e6, 339, 55)
	var cursor := 417.0 + phase*796
	draw_line(Vector2(cursor,247),Vector2(cursor,397),accent,1.5)
	_text(clampf(cursor - 24,630,960),240,"%.2f ms" % (phase*duration*1000),13,accent,true)
	for i in 5:
		_text(minf(411+i*199,1153),419,"%.1f" % (i*duration*250),12,muted)
	_text(1199,419,"ms",12,muted)
	_text(376,441,"Solid   Current     /     Dashed   Pin     /     Points   Solver samples",13,muted)
	var gap: float = (current.t99_s-reference.t99_s)*1000
	_text(966,441,"99% clocks tied" if absf(gap)<0.001 else "99%% gap    %+.3f ms" % gap,14,ink,true)
	_box(350,467,888,190)
	_text(374,495,"Synthesized sound",16,ink,true)
	_text(556,495,"PCM16   /   48 kHz   /   %.1f ms" % (current.samples/48.0),13,muted)
	_text(974,495,"−80",12,muted)
	for i in 95:
		draw_line(Vector2(1005+i,490),Vector2(1005+i,483),_heat(i/94.0))
	_text(1109,495,"0 dBFS",12,muted)
	_text(368,524,"2 kHz",13,muted)
	_text(365,581,"31 Hz",13,muted)
	var width: float = 796.0 * current.samples/48000.0 / duration
	draw_texture_rect(spectrum,Rect2(417,509,width,77),false)
	_text(373,623,"PCM",13,muted)
	_line(417,616,417+width)
	var upper := PackedVector2Array()
	var lower := PackedVector2Array()
	for i in peaks.size():
		var x := 417 + width*i/512.0
		upper.append(Vector2(x,616-26*peaks[i].y))
		lower.append(Vector2(x,616-26*peaks[i].x))
		draw_line(lower[-1],upper[-1],ink,1.1,true)
	draw_polyline(upper,ink,1.05,true)
	draw_polyline(lower,ink,1.05,true)
	var sx := 417+phase*796
	draw_line(Vector2(sx,508),Vector2(sx,642),accent,1.4)
	_text(1060,648,"Time   %.1f ms" % (phase*duration*1000),12,muted)
	_text(418,648,"32 ms Hann window     /     Drag to inspect     /     Sound at 1×",12,muted)
	_mission_card()

# Interpolate sqrt(gauge pressure), which is nearly linear near equilibrium.
# Anchor both known mass milestones. The exported trace stays untouched.
func _estimate(row: Dictionary, a: Array, b: Array, col: int, time: float) -> float:
	if col != 1:
		return lerpf(a[col], b[col], inverse_lerp(a[0], b[0], time))
	var lo: float = a[0]
	var hi: float = b[0]
	var left: float = maxf(0, a[1])
	var right: float = maxf(0, b[1])
	for mark in [row.t90_s, row.t99_s]:
		if lo < mark and mark < hi:
			var gauge: float = row.overpressure_pa * (0.01 if mark == row.t99_s else 0.1)
			if time <= mark:
				hi = mark
				right = gauge
			else:
				lo = mark
				left = gauge
	return pow(lerpf(sqrt(left),sqrt(right),inverse_lerp(lo,hi,time)),2)

func _plot(col: int, name: String, unit: String, scale: float, top: float, height: float) -> void:
	var peak := maxf(current.trace[0][col],reference.trace[0][col])
	var readout := "After release"
	var t := duration * phase
	for i in range(1,current.trace.size()):
		var a: Array = current.trace[i-1]
		var b: Array = current.trace[i]
		if t <= b[0]:
			readout = "≈ %.2f %s" % [_estimate(current,a,b,col,t)*scale,unit]
			break
	_text(1042,top-9,readout,13,muted)
	for i in 5:
		draw_line(Vector2(417+199*i,top),Vector2(417+199*i,top+height),faint)
	_line(417,top+height,1213)
	_line(417,top,1213)
	_text(365,top+6,"%.1f" % (peak*scale) if col == 2 else "%.0f" % peak,12,muted)
	_text(376,top+height,"0",12,muted)
	_text(418,top-9,name+"  ("+unit+")",13,muted)
	for row in [reference,current] if pick != pin else [current]:
		var pts := PackedVector2Array()
		var samples := PackedVector2Array()
		var previous: Array = []
		for p in row.trace:
			if col == 1 and not previous.is_empty():
				for k in range(1,8):
					var when := lerpf(previous[0],p[0],k/8.0)
					var value := _estimate(row, previous, p, col, when)
					pts.append(Vector2(417.0+796.0*when/duration,top+height-height*value/peak))
			var dot := Vector2(417.0+796.0*p[0]/duration,top+height-height*p[col]/peak)
			samples.append(dot)
			pts.append(dot)
			previous = p
		if pts.size() > 1:
			if is_same(row,current):
				var polygon := pts.duplicate()
				polygon.append(Vector2(417,top+height))
				draw_colored_polygon(polygon,Color(ink,0.05))
				draw_polyline(pts,ink,1.8,true)
				for point in samples:
					draw_circle(point,2.3,ink,true,-1,true)
				var marker: float = 417+796*row.t99_s/duration
				draw_line(Vector2(marker,top),Vector2(marker,top+height),Color(muted,0.42),1.1)
				draw_circle(Vector2(marker,top),2.6,muted,true,-1,true)
			else:
				var line := Curve2D.new()
				line.bake_interval = 2
				for pt in pts:
					line.add_point(pt)
				var length := line.get_baked_length()
				for dx in range(0,ceili(length),10):
					draw_line(line.sample_baked(dx),line.sample_baked(minf(dx+5,length)),muted,1.4,true)

func _mission_card() -> void:
	var goals := ["Try a mission or change any input to explore.","Release 99% of excess gas in 78–80 ms.","Same pressure. Time within 1 ms. Change initial flow by at least 25%.","Change opening and Cd. Match pressure, time and initial flow."]
	var tips := ["Change only volume. Which reading stays put?","Increase the tank volume first. Keep pressure fixed.","Keep pressure fixed. Scale volume and opening together.","Keep pressure fixed. Look at the product Cd × area."]
	var jokes := ["","The committee regrets that you are on time.","The stopwatch has requested legal representation.","Both vents passed the identity check."]
	var detail := "Cycle challenges at left.   %d / 3 solved" % wins.size()
	if not reachable:
		detail = "No match on this grid. Repin for a starter or choose your own pin."
	elif mission:
		if mission == 1:
			var ms: float = current.t99_s * 1000
			detail = "Inside the target window." if _won() else ("%.3f ms early" % (78-ms) if ms < 78 else "%.3f ms late" % (ms-80))
		else:
			detail = "Gap %+.3f ms     Flow %+.1f%%     Pressure %+.0f Pa" % [(current.t99_s-reference.t99_s)*1000,100*(current.trace[0][2]/reference.trace[0][2]-1),current.overpressure_pa-reference.overpressure_pa]
		if scored and _won():
			detail = "Solved.  " + (jokes[mission] if humor else "All target conditions met.")
		elif scored:
			detail = "Retry.  " + detail
	_text(566,697,goals[mission],15,ink,true)
	_text(566,721,tips[mission] if hint else detail,14,muted)

func _flight() -> void:
	var flight: Dictionary = current.fictional_orbit.assisted[mass] if assisted else current.fictional_orbit.cases[mass]
	var q: float = flight.q
	_box(350,165,888,565)
	var sky := Rect2(369,186,563,520)
	draw_style_box(_style(Color("111117"),Color("111117"),10),sky)
	for i in 202:
		var p := Vector2(380+fposmod(i*177.97+sin(i*24.2)*69,540),196+fposmod(i*31.17+cos(i*9.1)*63,498))
		draw_circle(p,0.3+fposmod(i*0.7,0.82),Color(1,1,1,0.22+fposmod(i*0.13,0.53)))
	var center := Vector2(650,443)
	for i in range(0,360,6):
		draw_arc(center,146,deg_to_rad(i),deg_to_rad(i+3),5,Color("85858b"),1,true)
	# Conic through a tangential launch point. Anomaly is a geometric coordinate.
	var pts := PackedVector2Array()
	var dist := 20.0
	var path_phase := 1.0
	for i in 1441:
		var a := TAU*i/1440
		var denom := 1.0+(q-1.0)*cos(a)
		if denom <= 0:
			break
		dist = 20*q/denom
		var pt := center+Vector2(cos(a),-sin(a))*dist*7.3
		if dist < 10 or not sky.grow(-5).has_point(pt):
			break
		pts.append(pt)
	if pts.size()>1:
		draw_polyline(pts,Color("bfa680"),1.6,true)
		path_phase = phase * (pts.size()-1)
		var probe := pts[int(path_phase)]
		if path_phase>=1:
			draw_polyline(pts.slice(0,int(path_phase)+1),Color("fff0c7"),2.8,true)
		draw_circle(probe,9,Color(1,0.77,0.45,0.35))
		draw_circle(probe,4.5,Color("ffdc96"))
	draw_texture_rect(body,Rect2(center-Vector2(74,74),Vector2(148,148)),false)
	_text(392,221,"Silt   /   Seed courier",17,Color.WHITE,true)
	_text(392,681,"Orbit guide · 20 m radius      Replay by angle     /     View cropped",13,Color("c4c4ca"))
	_text(959,216,"Hold the ring",21,ink,true)
	_text(959,247,"Match circular speed squared",14,muted)
	_text(959,267,"within 10% on a fictional moon.",14,muted)
	var info := [["Vent impulse","%.2f µN·s" % (current.impulse_ns*1e6)],["Speed","%.2f mm/s" % (flight.speed_m_s*1000)],["Circular","7.07 mm/s"],["Escape","10.00 mm/s"],["Speed² ratio","%.3f" % q]]
	for i in info.size():
		_line(960,296+i*42,1217)
		_text(960,323+i*42,info[i][0],14,muted)
		_text(1081,323+i*42,info[i][1],15,ink,true)
	_text(959,529,"Courier mass",14,muted)
	_text(1073,575,"%d g" % flight.mass_g,18,ink,true)
	var states := {"escape":"Escape","bound":"Elliptic orbit","contact":"Surface contact","ring":"Ring achieved"}
	var quips := {"escape":"Delivery address no longer local.","bound":"Scenic route approved.","contact":"The moon has signed for it.","ring":"Parcel filed under satellite."}
	_text(959,626,states[flight.state] if scored else "Ready",19,ink,true)
	_text(959,651,quips[flight.state] if humor and scored else ("Kick = impulse / mass + assist" if assisted else "Kick = impulse / courier mass"),14,muted)
	_text(959,682,"Equivalent kick in vacuum.",13,muted)
	_text(959,701,"Any audio is from the lab run.",13,muted)

func _dock() -> void:
	var obs: Dictionary = data.dock[dock_key]
	var steps := ["predict","inspect","explain","vary","transfer","review"]
	_text(62,155,"Pier 9",32,ink,true)
	_text(62,188,"A missing docking signal",16,muted)
	for i in 6:
		var selected: bool = steps[i] == obs.stage
		_text(67,270+48*i,"0%d     %s" % [i+1,steps[i].capitalize()],17,ink if selected else muted,selected)
		if selected:
			draw_circle(Vector2(49,264+i*48),4,accent)
	_text(66,604,"Light signal only",15,ink,true)
	_text(66,629,"No microphone or audio.",14,muted)
	_box(331,115,895,612)
	var lines := str(obs.text).split("\n")
	for i in lines.size():
		var final: bool = i == lines.size()-1
		if not humor and lines[i].begins_with("The tug has"):
			continue
		_text(379,168+26*i,lines[i],19 if i==0 else 16,ink if i==0 or final else muted,i==0 or final)
	_text(380,608,"Evidence    " + obs.evidence_sha256,13,muted)

func _analysis() -> void:
	_text(67,149,"Can the instruments agree and still mislead you?",29,ink,true)
	_text(68,183,"Infer the opening from three 99% release times. Test a fourth run against the prediction.",17,muted)
	var sample: Dictionary = data.crossed[["control","interaction","confounded"][study]]
	_box(65,217,538,370)
	_box(625,217,589,370)
	_text(94,261,"Intervention",17,ink,true)
	_text(433,261,"Time   /   ms",15,muted)
	for i in 4:
		_line(93,280+50*i,569)
		_text(94,314+50*i,["Baseline","Add 100 mL","Add 1 mm²","Both additions"][i],16)
		_text(433,314+50*i,"%.5f" % (1000*sample.time_s[i]) if i<3 or revealed else "Held out",16,ink,true)
	_text(94,519,"Prediction    t₁₀ × t₀₁ / t₀₀",16,muted)
	_text(433,519,"%.5f" % (1000*sample.prediction_s),16,ink,true)
	_text(94,556,"All readings are simulated.",14,muted)
	_text(657,261,"Fit assuming constant Cd",19,ink,true)
	_text(657,301,"%.1f mL      %.3f mm²      Cd %.3f" % sample.inferred_ml_mm2_cd,21,ink,true)
	_text(657,338,"Assumed timing scatter 0.1%, independent of other runs.",14,muted)
	_text(657,366,"Area uncertainty ≈ %.3f%%  (linearized, 1σ)" % (100*sqrt(sample.log_covariance[1][1])),15)
	_line(657,391,1185)
	if revealed:
		_text(657,427,"Log interaction    %+.6f" % sample.log_residual,18,ink,true)
		_text(657,464,["Timing agrees. The true area was 1 mm².","The fourth run alone used Cd 0.72.","Timing agrees. The true area was 1 mm²."][study],16)
		_text(657,495,["All runs used Cd 0.80.","A common coefficient misses the fourth reading.","Both wider openings used Cd 0.72. The fit is biased."][study],16)
		_text(657,547,"An independent area measurement tests the assumption.",15,muted)
	else:
		_text(657,438,"Would an exact prediction prove the geometry?",17,ink,true)
		_text(657,475,"Try all three coefficient scenarios.",16,muted)
	_text(734,662,"Batch check    %d model runs" % int(data.audit.count),15,ink,true)
	_text(734,687,"Largest 99% clock error   " + String.num_scientific(data.audit.max_abs.t99_s) + " s",14,muted)

func _relay() -> void:
	_text(68,152,"The silent relay",32,ink,true)
	_text(68,191,"A fictional rule system without space, gas, time or a listener. Match a relation using only five symbols.",17,muted)
	_box(65,237,704,356)
	_box(795,237,420,356)
	for i in 3:
		var origin := Vector2(196+200*i,363)
		for j in 5:
			var p := origin + Vector2.UP.rotated(j*TAU/5)*62
			draw_circle(p,10,ink if j==pattern[i] else faint,true,-1,true)
		_text(origin.x-10,origin.y+11,str(pattern[i]),30,ink,true)
	var one: int = (pattern[0]+pattern[1])%5
	var two: int = (pattern[1]+pattern[2])%5
	var won := one==4 and two==2
	_text(827,291,"Match both sums",21,ink,true)
	_text(827,330,"Each symbol wraps after 4.",15,muted)
	_text(827,378,"First + second   mod 5      %d / 4" % one,17)
	_text(827,419,"Second + third   mod 5    %d / 2" % two,17)
	_line(827,452,1181)
	_text(827,495,"Match" if won else "Unmatched",18,ink,true)
	_text(827,532,"Existence acknowledged." if humor and won else "How many solutions are there?",15,muted)
	_text(67,663,"The display is a diagram. No source has emitted sound.",16,muted)
	_text(67,691,"The three controls act on values in ℤ / 5ℤ.",15,muted)

func _capture(name: String) -> void:
	await get_tree().process_frame
	if DisplayServer.get_name() != "headless" and OS.has_environment("LAB_SCREEN_DIR"):
		await RenderingServer.frame_post_draw
		get_viewport().get_texture().get_image().save_png(OS.get_environment("LAB_SCREEN_DIR").path_join(name+".png"))

func _smoke() -> void:
	var ok: bool = _csv().split("\n").size() == current.trace.size()+2
	for row in data.runs:
		for j in range(1,row.trace.size()):
			if row.trace[j][0] >= row.t99_s:
				var value := _estimate(row,row.trace[j-1],row.trace[j],1,row.t99_s)
				ok = ok and absf(value-row.overpressure_pa*0.01)<0.00001
				break
	ok = ok and not Library.export_allowed("res://bench.json","csv")
	var start: String = current.record_sha256
	_pin()
	_mission()
	ok = ok and reachable and not _won()
	_adjust(4,0)
	ok = ok and _won()
	_hint()
	_play()
	ok = ok and not hint and wins.has(1)
	_adjust(5,1)
	_mission()
	ok = ok and _won()
	_audio()
	_pair()
	ok = ok and pair_delay>0
	_process(2)
	ok = ok and pair_delay<=0
	_play()
	ok = ok and speaker.stream.get_length()>0
	_process(3)
	ok = ok and not running and phase==1
	_audio()
	_restore()
	ok = ok and current.record_sha256==start
	_set_run([0,6,3,1])
	_pin()
	ok = ok and not reachable and controls.hint.text == "Repin"
	var before_repin: String = current.record_sha256
	_hint()
	ok = ok and reachable and pin == DEFAULT and current.record_sha256 == before_repin
	_mission()
	ok = ok and not reachable and pin == DEFAULT
	_hint()
	ok = ok and reachable and current.record_sha256 == before_repin
	_set_run([2,4,0,1])
	ok = ok and _won()
	_mission()
	_set_run(DEFAULT)
	_pin()
	_set_run([4,3,2,1])
	scheme = 1
	_palette()
	await _capture("Lab")
	_map()
	ok = ok and response.select(response.pos(150,1),data.axes,pick)==pick
	await _capture("Map")
	_map()
	_page(1)
	scheme = 2
	_palette()
	_load_mass(0)
	_play()
	_process(2.55)
	running = false
	_sync()
	await _capture("Flight")
	_assist()
	_page(6)
	await _capture("Scale")
	_page(2)
	_choose(1)
	_choose(0)
	await _capture("Dock")
	_choose(1)
	_choose(1)
	_choose(0)
	ok = ok and data.dock[dock_key].stage=="review"
	await _capture("Review")
	_page(3)
	_study()
	_study()
	_reveal()
	await _capture("Inference")
	_page(4)
	for i in [0,0,1,1]:
		_shift(i)
	await _capture("Relay")
	_restart()
	ok = ok and pattern == [0,0,0] and data.dock[dock_key].stage == "review"
	_shift(0)
	_page(2)
	_restart()
	ok = ok and pattern == [1,0,0] and dock_key.is_empty()
	_page(7)
	ok = ok and designer.atlas.runs.size()==972 and absf(designer.row.drive_hz-106.935)<0.001
	designer.play()
	designer.tick(0.27)
	designer.active = false
	_sync()
	await _capture("Designer")
	designer.compare()
	await _capture("Anatomy")
	designer.compare()
	designer.seek(0.15)
	designer.adjust(2,6)
	designer.adjust(2,1)
	designer.adjust(2,4)
	ok = ok and designer.row.summit_goal
	scheme = 1
	_palette()
	await _capture("Summit")
	for i in 4:
		designer.preset(i)
		ok = ok and designer.motion.size()>0
	_page(5)
	await library._smoke()
	first.stream = null
	library.speaker.stream = null
	speaker.stream = null
	await get_tree().process_frame
	if ok:
		print("Desktop smoke passed")
	get_tree().quit(0 if ok else 9)

# A decorative moon texture. The radius guide and trajectory carry the data.
func _moon() -> ImageTexture:
	var tex := Image.create_empty(256,256,false,Image.FORMAT_RGBA8)
	var noise := FastNoiseLite.new()
	noise.seed = 81
	noise.frequency = 0.037
	var sun := Vector3(-0.78,-0.48,0.25).normalized()
	for j in 256:
		for i in 256:
			var xy := (Vector2(i,j)-Vector2(127.5,127.5))/126
			if xy.length_squared() >= 1:
				continue
			var z := sqrt(1-xy.length_squared())
			var surface := Vector3(xy.x,xy.y,z)
			var rock := noise.get_noise_3dv(surface*128)
			var light := maxf(0.0,sun.dot(surface)+rock*0.15)
			var color := Color("272834").lerp(Color("e7d9be"),sqrt(light)*(0.82+0.32*rock))
			tex.set_pixel(i,j,color.lerp(Color("a5a4ae"),pow(1-z,6)*0.52))
	return ImageTexture.create_from_image(tex)

func _scale_view() -> void:
	_text(65,146,"The scale of the incident",29,ink,true)
	_text(66,183,"Logarithmic energy comparison   /   One division is a factor of 100 in joules.",16,muted)
	_box(63,217,1151,411)
	var energies: Dictionary = current.scale_j
	var ids := ["kick_4g","escape_4g","jet","lift_1kg_1m","moon_binding","planet_binding"]
	var labels := ["4 g courier kick","4 g escape from 20 m","Modeled jet energy","Raise 1 kg by 1 m","Bind a uniform tiny moon","Bind a uniform planet"]
	for tick in 23:
		var x := 353+31*tick
		draw_line(Vector2(x,247),Vector2(x,573),faint)
		if tick % 2 == 0:
			_text(x-10,598,"1e%d" % (2*tick-10),12,muted)
	for i in 6:
		var y := 278+i*53
		var value: float = energies[ids[i]]
		var exponent := log(value)/log(10.0)
		var x := 353 + (exponent+10.0)*15.5
		var tone := accent if i==2 else ink
		_text(88,y,labels[i],16,tone,i==2)
		draw_line(Vector2(353,y-6),Vector2(x,y-6),tone,1.5)
		draw_circle(Vector2(x,y-6),4,tone,true,-1,true)
		_text(1063,y,"%.2fe%d J" % [value/pow(10,floor(exponent)),floori(exponent)],15,tone,true)
	_text(67,670,"A scale comparison only. Energy alone cannot predict damage or extinction.",17,ink,true)
	_text(67,704,"Courier values use the equivalent vent impulse without engine assist. Change the lab inputs to compare.",15,muted)
	if humor:
		_text(67,736,"The planetary emergency committee has returned to lunch.",15,muted)
