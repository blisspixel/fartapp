extends Control
## Presentation only. Measurements and mission inputs come from the Rust bench.

const Library = preload("res://scripts/bench.gd")
const ResponseMap = preload("res://scripts/response_map.gd")
const WORKSPACES = [
	{"id": "play", "label": "Play & Missions", "pages": [
		{"label": "Flight", "page": 1, "enc_sub": -1},
		{"label": "Pier 9", "page": 2, "enc_sub": -1},
		{"label": "Relay", "page": 4, "enc_sub": -1},
		{"label": "Missions", "page": 9, "enc_sub": -1},
	]},
	{"id": "bench", "label": "Lab & Bench", "pages": [
		{"label": "Discharge", "page": 0, "enc_sub": -1},
		{"label": "Designer", "page": 7, "enc_sub": -1},
		{"label": "Constants & Nozzle", "page": 8, "enc_sub": 0},
	]},
	{"id": "analyze", "label": "Analyze", "pages": [
		{"label": "Inference", "page": 3, "enc_sub": -1},
		{"label": "Scale", "page": 6, "enc_sub": -1},
		{"label": "Lab Visuals", "page": 10, "enc_sub": -1},
	]},
	{"id": "library", "label": "Library & Cases", "pages": [
		{"label": "Replays", "page": 5, "enc_sub": -1},
		{"label": "Enclosure Modes", "page": 8, "enc_sub": 3},
	]},
	{"id": "settings", "label": "Settings", "pages": []},
]
const DESTINATIONS = [
	{"ws": 0, "page": 1, "enc_sub": -1},
	{"ws": 0, "page": 2, "enc_sub": -1},
	{"ws": 0, "page": 4, "enc_sub": -1},
	{"ws": 0, "page": 9, "enc_sub": -1},
	{"ws": 1, "page": 0, "enc_sub": -1},
	{"ws": 1, "page": 7, "enc_sub": -1},
	{"ws": 1, "page": 8, "enc_sub": 0},
	{"ws": 2, "page": 3, "enc_sub": -1},
	{"ws": 2, "page": 6, "enc_sub": -1},
	{"ws": 2, "page": 10, "enc_sub": -1},
	{"ws": 3, "page": 5, "enc_sub": -1},
	{"ws": 3, "page": 8, "enc_sub": 3},
]
const USER_PRESETS = [
	{"id": "custom", "label": "Custom", "ws": -1, "page": -1, "enc_sub": -1, "depth": -1, "humor": -1, "imperial": -1},
	{"id": "player", "label": "Player", "ws": 0, "page": 1, "enc_sub": -1, "depth": 0, "humor": 1, "imperial": 0},
	{"id": "student", "label": "Student", "ws": 1, "page": 0, "enc_sub": -1, "depth": 1, "humor": 1, "imperial": 0},
	{"id": "lab-pro", "label": "Lab Pro", "ws": 1, "page": 7, "enc_sub": -1, "depth": 2, "humor": 0, "imperial": 0},
	{"id": "propulsion", "label": "Propulsion", "ws": 1, "page": 8, "enc_sub": 2, "depth": 2, "humor": 0, "imperial": 0},
	{"id": "educator", "label": "Educator", "ws": 0, "page": 1, "enc_sub": -1, "depth": 1, "humor": 0, "imperial": 0},
	{"id": "researcher", "label": "Researcher", "ws": 2, "page": 3, "enc_sub": -1, "depth": 2, "humor": 0, "imperial": 0},
	{"id": "accessible", "label": "Accessible", "ws": 1, "page": 0, "enc_sub": -1, "depth": 1, "humor": -1, "imperial": 0},
]
const THEMES = ["System", "Light", "Dark", "High Contrast"]
const DEPTHS = ["Explorer", "Lab", "Research"]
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
var cmap_index := 0
var reduced_motion := false
var large_text := false
var use_imperial := false
var user_preset := 0
var depth_mode := 1
var settings_open := false
var settings_panel := Panel.new()
var settings_title := Label.new()
var settings_sub := Label.new()
var settings_controls := {}
var palette_open := false
var palette_panel := Panel.new()
var palette_title := Label.new()
var palette_search := LineEdit.new()
var palette_list := ItemList.new()
var palette_status := Label.new()
var palette_controls := {}
var palette_actions := []
var palette_filtered := []
var gear_icon: ImageTexture
var sample_table := ItemList.new()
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
var enclosure := preload("res://scripts/enclosure.gd").new()
var missions_panel := preload("res://scripts/missions_panel.gd").new()
var analyze_panel := preload("res://scripts/analyze_panel.gd").new()
var response := ResponseMap.new()
var map_mode := false
var chart := Rect2(417, 248, 796, 154)
var dragging := false
var spectrum: ImageTexture
var spectrum_bins := PackedByteArray()
var peaks := PackedVector2Array()
var speaker := AudioStreamPlayer.new()
var library := Library.new()
var font := ThemeDB.fallback_font
var bold := FontVariation.new()
var logo := preload("res://icon.svg")
var file := FileDialog.new()
var pending_csv := ""
var smoke_ok := true
var live_bench_seq := 0
var live_bench_busy := false
var live_bench_eval := {}
var live_bench_error := ""
var live_bench_ms := 0.0
var live_threads: Array[Thread] = []
var modal_focus_return: Control = null
var last_announcement: String = ""
var announcement_seq: int = 0

func _announce(msg: String) -> void:
	var clean := msg.strip_edges()
	if clean.is_empty() or clean == last_announcement:
		return
	last_announcement = clean
	announcement_seq += 1

func _ready() -> void:
	check = "--smoke" in OS.get_cmdline_user_args() or "--film" in OS.get_cmdline_user_args()
	bold.base_font = font
	bold.variation_embolden = 0.51
	body = _moon()
	if not FileAccess.file_exists("res://bench.json"):
		push_error("Missing res://bench.json; rebuild with scripts/prepare_desktop.py")
		get_tree().quit(3)
		return
	var fa := FileAccess.open("res://bench.json", FileAccess.READ)
	if fa == null or fa.get_length() > 64 * 1024 * 1024:
		if fa != null:
			fa.close()
		push_error("Unreadable or oversized res://bench.json; rebuild with scripts/prepare_desktop.py")
		get_tree().quit(3)
		return
	var raw_bench: String = fa.get_as_text()
	fa.close()
	var parsed: Variant = JSON.parse_string(raw_bench)
	if not (parsed is Dictionary):
		push_error("Corrupt res://bench.json; rebuild with scripts/prepare_desktop.py")
		get_tree().quit(3)
		return
	data = parsed
	if data.get("runs", []).size() != 784 or not (data.get("dock") is Dictionary) or data.dock.size() != 63:
		push_error("Rebuild the bench data with scripts/prepare_desktop.py")
		get_tree().quit(3)
		return
	var config := ConfigFile.new()
	if not check and config.load(PROFILE) == OK:
		scheme = clampi(int(config.get_value("lab", "theme", 0)), 0, THEMES.size() - 1)
		humor = bool(config.get_value("lab", "humor", true))
		cmap_index = clampi(int(config.get_value("lab", "colormap", 0)), 0, ResponseMap.CMAP_NAMES.size() - 1)
		reduced_motion = bool(config.get_value("lab", "reduced_motion", false))
		large_text = bool(config.get_value("lab", "large_text", false))
		depth_mode = clampi(int(config.get_value("lab", "depth", 1)), 0, 2)
		use_imperial = bool(config.get_value("lab", "imperial_units", false))
		user_preset = clampi(int(config.get_value("lab", "preset", 0)), 0, USER_PRESETS.size() - 1)
	response.rebuild(cmap_index, data.axes)
	library.hosted_in_studio = true
	library.mouse_filter = Control.MOUSE_FILTER_PASS
	library.visible = false
	library.chamber.reduced_motion = reduced_motion
	add_child(library)
	library.size = Vector2(1280, 800)
	add_child(first)
	first.volume_db = -14
	add_child(speaker)
	speaker.volume_db = -14
	var ws_rects := [
		Rect2(222, 10, 134, 30),
		Rect2(362, 10, 114, 30),
		Rect2(482, 10, 86, 30),
		Rect2(574, 10, 132, 30),
		Rect2(712, 10, 84, 30),
	]
	for i in WORKSPACES.size():
		_btn("ws" + str(i), WORKSPACES[i].label, ws_rects[i], _select_workspace.bind(i))
		controls["ws" + str(i)].add_theme_font_size_override("font_size", 13)
		controls["ws" + str(i)].accessibility_name = "Workspace " + str(WORKSPACES[i].label)
	_btn("palette", "Search (Ctrl+K)", Rect2(812, 10, 132, 30), _toggle_palette)
	controls.palette.add_theme_font_size_override("font_size", 13)
	controls.palette.accessibility_name = "Open Command Palette (Ctrl+K)"
	controls.palette.tooltip_text = "Search any screen, mission, preset, or CLI command (Ctrl+K / Cmd+K)."
	_btn("depth", "Depth: Lab", Rect2(952, 10, 146, 30), _depth_next)
	controls.depth.add_theme_font_size_override("font_size", 13)
	controls.depth.accessibility_name = "Cycle workbench depth between Explorer, Lab, and Research"
	controls.depth.tooltip_text = "Switch between Explorer, Lab, and Research on the same pinned run (D)."
	_btn("settings", "", Rect2(1196, 10, 44, 30), _toggle_settings)
	controls.settings.icon_alignment = HORIZONTAL_ALIGNMENT_CENTER
	controls.settings.accessibility_name = "Settings"
	controls.settings.tooltip_text = "Lab Settings: Theme, Humor, Colormap, Motion, Text Scale, Depth, Display Units, Presets."
	var sub_rects := [
		Rect2(222, 44, 132, 26),
		Rect2(360, 44, 132, 26),
		Rect2(498, 44, 132, 26),
		Rect2(636, 44, 132, 26),
	]
	for si in 4:
		_btn("sub" + str(si), "", sub_rects[si], _select_subpage.bind(si))
		controls["sub" + str(si)].add_theme_font_size_override("font_size", 12)
	_btn("assist", "", Rect2(731, 104, 222, 42), _assist)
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
	controls.pin.accessibility_name = "Pin current discharge run as baseline"
	_btn("restore", "Restore pin", Rect2(172, 558, 124, 40), _restore)
	controls.restore.accessibility_name = "Restore pinned baseline parameters"
	_btn("undo", "Undo", Rect2(42, 609, 120, 40), _undo)
	controls.undo.accessibility_name = "Undo last slider change"
	_btn("reset", "Reset", Rect2(172, 609, 124, 40), _set_run.bind(DEFAULT))
	controls.reset.accessibility_name = "Reset discharge sliders to default RP-1 reference"
	_btn("csv", "Export CSV", Rect2(42, 690, 120, 40), _export)
	controls.csv.accessibility_name = "Export discharge trace as SI CSV"
	_btn("copy", "Copy CLI", Rect2(172, 690, 124, 40), _copy)
	controls.copy.accessibility_name = "Copy equivalent fart CLI command to clipboard"
	_btn("worksheet", "Copy Worksheet", Rect2(1062, 180, 158, 36), _copy_worksheet)
	controls.worksheet.accessibility_name = "Copy reproducible fart.worksheet/v1 JSON to clipboard"
	controls.worksheet.tooltip_text = "Copy a declarative fart.worksheet/v1 DAG reproducing this pinned comparison."
	sample_table.position = Vector2(368, 396)
	sample_table.size = Vector2(852, 246)
	sample_table.visible = false
	sample_table.focus_mode = Control.FOCUS_ALL
	sample_table.allow_reselect = true
	sample_table.accessibility_name = "Discharge trace sample data table"
	sample_table.add_theme_font_size_override("font_size", 13)
	sample_table.item_selected.connect(_table_select)
	add_child(sample_table)
	_btn("pair", "Hear A / B", Rect2(588, 104, 138, 42), _pair)
	controls.pair.accessibility_name = "Compare pinned and current sound (A then B)"
	_btn("live_bench", "Live Solve", Rect2(736, 104, 104, 42), _trigger_live_bench)
	controls.live_bench.add_theme_font_size_override("font_size", 13)
	controls.live_bench.accessibility_name = "Solve off-grid Discharge bench condition asynchronously via background Rust thread"
	controls.live_bench.tooltip_text = "Run an off-grid perturbation (+7.5 mL, +0.07 mm², +0.02 Cd, +115 Pa) asynchronously on a background thread."
	_btn("map", "", Rect2(846, 104, 118, 42), _map)
	controls.map.add_theme_font_size_override("font_size", 13)
	controls.map.accessibility_name = "Toggle equitime contour response map view"
	_btn("play", "", Rect2(1106, 104, 130, 42), _play)
	controls.play.accessibility_name = "Play or pause simulation replay"
	_btn("sound", "", Rect2(973, 104, 122, 42), _audio)
	controls.sound.accessibility_name = "Toggle bench audio playback on or off"
	_btn("task", "", Rect2(373, 681, 175, 42), _mission)
	controls.task.accessibility_name = "Cycle bench mission challenge"
	_btn("hint", "Hint", Rect2(1144, 681, 81, 42), _hint)
	controls.hint.accessibility_name = "Show or hide mission hint"
	_btn("lighter", "−", Rect2(961, 547, 48, 40), _load_mass.bind(-1))
	controls.lighter.accessibility_name = "Decrease courier mass"
	controls.lighter.tooltip_text = "Decrease courier mass"
	_btn("heavier", "+", Rect2(1174, 547, 48, 40), _load_mass.bind(1))
	controls.heavier.accessibility_name = "Increase courier mass"
	controls.heavier.tooltip_text = "Increase courier mass"
	_btn("left", "", Rect2(462, 644, 210, 48), _choose.bind(0))
	controls.left.accessibility_name = "Choose left Pier 9 investigation option"
	_btn("right", "", Rect2(690, 644, 210, 48), _choose.bind(1))
	controls.right.accessibility_name = "Choose right Pier 9 investigation option"
	_btn("again", "Start over", Rect2(1000, 644, 170, 48), _restart)
	controls.again.accessibility_name = "Start current case over"
	_btn("study", "", Rect2(70, 644, 304, 48), _study)
	controls.study.accessibility_name = "Cycle inference study case"
	_btn("reveal", "", Rect2(424, 644, 260, 48), _reveal)
	controls.reveal.accessibility_name = "Reveal or hide held-out fourth inference reading"
	for i in 3:
		_btn("switch" + str(i), "", Rect2(111 + 200 * i, 486, 173, 46), _shift.bind(i))
		controls["switch" + str(i)].accessibility_name = "Increment relay phase %d" % (i + 1)
	file.file_mode = FileDialog.FILE_MODE_SAVE_FILE
	file.access = FileDialog.ACCESS_FILESYSTEM
	file.filters = PackedStringArray(["*.csv ; Data table"])
	file.use_native_dialog = true
	file.file_selected.connect(_save)
	add_child(file)
	if DisplayServer.has_method("set_system_theme_change_callback"):
		DisplayServer.set_system_theme_change_callback(_palette)
	if not designer.setup(self):
		return
	if not enclosure.setup(self):
		return
	if not missions_panel.setup(self):
		return
	if not analyze_panel.setup(self):
		return
	_setup_settings_panel()
	_setup_palette_panel()
	_palette()
	_refresh()
	if "--film" in OS.get_cmdline_user_args():
		designer.film(OS.get_cmdline_user_args())
	elif check:
		_smoke.call_deferred()

func _setup_settings_panel() -> void:
	# Added near last so the floating Settings drawer renders above all underlying buttons.
	# Humor & Fun Mode and Display Units live exclusively inside Settings (never changing solver/CSV/CLI).
	settings_panel.position = Vector2(868, 68)
	settings_panel.size = Vector2(372, 494)
	settings_panel.visible = false
	settings_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	settings_title.text = "Lab Settings"
	settings_title.position = Vector2(20, 14)
	settings_title.size = Vector2(220, 26)
	settings_title.add_theme_font_size_override("font_size", 17)
	settings_title.add_theme_font_override("font", bold)
	settings_panel.add_child(settings_title)
	settings_sub.text = "Theme, units, presets · Physics & JSON invariant"
	settings_sub.position = Vector2(20, 38)
	settings_sub.size = Vector2(332, 20)
	settings_sub.add_theme_font_size_override("font_size", 12)
	settings_panel.add_child(settings_sub)
	_settings_btn("set_theme", "", Rect2(20, 64, 332, 36), _theme_next, "Cycle System, Light, Dark, or WCAG AAA High Contrast theme")
	_settings_btn("set_humor", "", Rect2(20, 106, 332, 36), _jokes, "Toggle optional humor in titles and cues. Physics and audio stay the same.")
	_settings_btn("set_cmap", "", Rect2(20, 148, 332, 36), _cmap_next, "Cycle perceptually uniform scientific colormap (Cividis is CVD-safe)")
	_settings_btn("set_motion", "", Rect2(20, 190, 332, 36), _motion_toggle, "Reduce decorative motion speed")
	_settings_btn("set_text", "", Rect2(20, 232, 332, 36), _text_scale_toggle, "Toggle large accessible text scale (+12%) without altering physics")
	_settings_btn("set_depth", "", Rect2(20, 274, 332, 36), _depth_next, "Cycle Explorer, Lab, and Research depth without altering the run")
	_settings_btn("set_units", "", Rect2(20, 316, 332, 36), _units_toggle, "Toggle SI vs Imperial display labels (exports, JSON & CLI remain SI)")
	_settings_btn("set_preset", "", Rect2(20, 358, 332, 36), _preset_next, "Cycle user starting presets (workspace, depth, humor, units only)")
	_settings_btn("set_keys", "Command Palette & Shortcuts  (Ctrl+K)", Rect2(20, 400, 332, 36), _open_palette_from_settings, "Search every screen, action, mission, setting, and CLI equivalent")
	_settings_btn("set_close", "Done", Rect2(264, 448, 88, 32), _close_settings, "Close settings drawer")
	add_child(settings_panel)

func _setup_palette_panel() -> void:
	palette_panel.position = Vector2(240, 96)
	palette_panel.size = Vector2(800, 520)
	palette_panel.visible = false
	palette_panel.mouse_filter = Control.MOUSE_FILTER_STOP
	palette_title.text = "Command Palette & Quick Jump  (Ctrl+K / Cmd+K)"
	palette_title.position = Vector2(22, 16)
	palette_title.size = Vector2(560, 26)
	palette_title.add_theme_font_size_override("font_size", 17)
	palette_title.add_theme_font_override("font", bold)
	palette_panel.add_child(palette_title)
	palette_search.position = Vector2(22, 50)
	palette_search.size = Vector2(756, 36)
	palette_search.placeholder_text = "Filter screens, missions, presets, or CLI commands (aliases: Worlds, 3.0 Lab, Nozzle, Forensic)..."
	palette_search.accessibility_name = "Filter command palette entries"
	palette_search.text_changed.connect(_on_palette_search_changed)
	palette_panel.add_child(palette_search)
	palette_list.position = Vector2(22, 98)
	palette_list.size = Vector2(756, 344)
	palette_list.allow_reselect = true
	palette_list.accessibility_name = "Filtered command palette destinations"
	palette_list.add_theme_font_size_override("font_size", 13)
	palette_list.item_activated.connect(_run_palette_item)
	palette_panel.add_child(palette_list)
	palette_status.text = "Up/Down select · Enter open · CLI equivalent shown & copyable"
	palette_status.position = Vector2(22, 456)
	palette_status.size = Vector2(450, 24)
	palette_status.add_theme_font_size_override("font_size", 12)
	palette_panel.add_child(palette_status)
	var pal_defs := [
		["pal_go", "Open (Enter)", Rect2(486, 458, 108, 36), _run_selected_palette, "Open selected destination in Lab"],
		["pal_copy", "Copy CLI", Rect2(602, 458, 94, 36), _copy_palette_cli, "Copy selected palette CLI command"],
		["pal_close", "Close", Rect2(704, 458, 74, 36), _close_palette, "Close command palette"],
	]
	for pd in pal_defs:
		var pb := Button.new()
		pb.text = pd[1]
		pb.position = pd[2].position
		pb.size = pd[2].size
		pb.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
		pb.add_theme_font_size_override("font_size", 13)
		pb.accessibility_name = pd[4]
		pb.pressed.connect(pd[3])
		palette_controls[pd[0]] = pb
		palette_panel.add_child(pb)
	_build_palette_catalog()
	_rebuild_palette_items("")
	add_child(palette_panel)

func _open_palette_from_settings() -> void:
	_close_settings()
	_toggle_palette()

func _capture_modal_return(fallback: Control) -> void:
	var owner: Control = get_viewport().gui_get_focus_owner() if get_viewport() else null
	if owner != null and not settings_controls.values().has(owner) and not palette_controls.values().has(owner) and owner != palette_search and owner != palette_list:
		modal_focus_return = owner
	elif fallback != null:
		modal_focus_return = fallback

func _restore_modal_focus(fallback: Control) -> void:
	var target: Control = modal_focus_return if (modal_focus_return != null and is_instance_valid(modal_focus_return) and modal_focus_return.visible and modal_focus_return.focus_mode != Control.FOCUS_NONE) else fallback
	modal_focus_return = null
	if DisplayServer.get_name() != "headless" and target != null and target.visible and target.focus_mode != Control.FOCUS_NONE:
		target.grab_focus()

func _toggle_palette() -> void:
	if palette_open:
		_close_palette()
		return
	_capture_modal_return(controls.get("palette", null))
	settings_open = false
	palette_open = true
	_build_palette_catalog()
	palette_search.text = ""
	_rebuild_palette_items("")
	_announce("Command palette opened")
	_sync()
	if DisplayServer.get_name() != "headless":
		palette_search.grab_focus()

func _close_palette() -> void:
	if palette_open:
		palette_open = false
		_announce("Command palette closed")
		_sync()
		_restore_modal_focus(controls.get("palette", null))

func _build_palette_catalog() -> void:
	palette_actions = [
		{"ws": "Play & Missions", "title": "Flight (Transfer Orbit)", "alias": "orbit courier flight", "cli": "fart mission escape-earth", "kind": "page", "page": 1, "arg": -1},
		{"ws": "Play & Missions", "title": "Pier 9 (Guided Case)", "alias": "dock pier9 case mystery", "cli": "fart dock", "kind": "page", "page": 2, "arg": -1},
		{"ws": "Play & Missions", "title": "Relay (Silent Logic)", "alias": "relay modulo five", "cli": "fart capability inspect conformance.relation.atemporal@v0alpha1", "kind": "page", "page": 4, "arg": -1},
		{"ws": "Play & Missions", "title": "Escape Earth & What-If Missions Deck", "alias": "escape earth what-if 15kt containment planet binding", "cli": "fart mission escape-earth --variant methalox", "kind": "page", "page": 9, "arg": -1},
		{"ws": "Play & Missions", "title": "Cycle Mission (Last call / Photo finish / Perfect alibi)", "alias": "mission task goal", "cli": "fart bench missions", "kind": "mission", "page": 0, "arg": -1},
		{"ws": "Lab & Bench", "title": "Discharge Bench", "alias": "lab discharge puff slider", "cli": _command() if not current.is_empty() else "fart bench 100 1 0.8 930", "kind": "page", "page": 0, "arg": -1},
		{"ws": "Lab & Bench", "title": "Solve Off-Grid Bench Live (Async Rust Thread)", "alias": "live off-grid async worker thread bench", "cli": "fart bench 115 1.12 0.77 1380", "kind": "live_bench", "page": 0, "arg": -1},
		{"ws": "Lab & Bench", "title": "Response Map (Equitime Contours)", "alias": "map contours iso", "cli": "fart bench sensitivity", "kind": "map", "page": 0, "arg": -1},
		{"ws": "Lab & Bench", "title": "Valve Designer (Human / Robot / Alien / Rocket)", "alias": "designer valve fsi", "cli": "fart bench design", "kind": "page", "page": 7, "arg": -1},
		{"ws": "Lab & Bench", "title": "Constants (Multiverse / Worlds)", "alias": "worlds constants multiverse codata", "cli": "fart universe eval earth-standard", "kind": "enc", "page": 8, "arg": 0},
		{"ws": "Lab & Bench", "title": "Soundboard & Planetary Voices", "alias": "sounds soundboard voices", "cli": "fart universe soundboard", "kind": "enc", "page": 8, "arg": 1},
		{"ws": "Lab & Bench", "title": "De Laval Nozzle, Ascent & Porkchop", "alias": "nozzle shock ascent porkchop propulsion", "cli": "fart propulsion nozzle shock-inside-bell", "kind": "enc", "page": 8, "arg": 2},
		{"ws": "Lab & Bench", "title": "Solve Off-Atlas Nozzle P0 Live (Rust)", "alias": "offgrid off-atlas live solve", "cli": "fart propulsion nozzle shock-inside-bell --chamber-pa 6075000.000", "kind": "live_nozzle", "page": 8, "arg": 2},
		{"ws": "Analyze", "title": "Inference (Four-Run Confounding)", "alias": "inference fit causal analysis", "cli": "fart bench fit", "kind": "page", "page": 3, "arg": -1},
		{"ws": "Analyze", "title": "Scale (Orders of Magnitude)", "alias": "scale joules binding", "cli": "fart mission run planet-binding", "kind": "page", "page": 6, "arg": -1},
		{"ws": "Analyze", "title": "Lab Visuals (Schlieren CFD, Mic Array, Credibility, Extremes)", "alias": "schlieren array credibility sobol rarefied gravity cfd", "cli": "fart field schlieren --case sod-shock-tube --cells 120 --flux hllc --png schlieren.png --force", "kind": "page", "page": 10, "arg": -1},
		{"ws": "Analyze", "title": "Research Sample Table & Residuals", "alias": "research sample table residuals worksheet forensic acoustics", "cli": "fart doctor --view research", "kind": "research", "page": 0, "arg": 2},
		{"ws": "Library & Cases", "title": "Replays (Experiment / Compare / Evidence)", "alias": "replays archive library", "cli": "fart quick --preset 3 --format json", "kind": "page", "page": 5, "arg": -1},
		{"ws": "Library & Cases", "title": "Enclosure Modes & Off-Grid Check (ex-3.0 Lab)", "alias": "3.0 lab enclosure no-occurrence chill broadcast", "cli": "fart enclosure inspect --mode reference", "kind": "enc", "page": 8, "arg": 3},
		{"ws": "Settings", "title": "Toggle Display Units (SI <-> Imperial)", "alias": "units imperial si fl oz in2 psi", "cli": "fart calc convert 930 Pa_g psi_g", "kind": "units", "page": -1, "arg": -1},
		{"ws": "Settings", "title": "Toggle Humor & Fun Mode", "alias": "humor no-joke serious", "cli": "fart quick --no-joke", "kind": "humor", "page": -1, "arg": -1},
		{"ws": "Settings", "title": "Cycle Theme (System / Light / Dark / High Contrast)", "alias": "theme dark high contrast", "cli": "fart doctor", "kind": "theme", "page": -1, "arg": -1},
	]
	for pi in range(1, USER_PRESETS.size()):
		var p: Dictionary = USER_PRESETS[pi]
		palette_actions.append({
			"ws": "Settings",
			"title": "Preset: " + str(p.label),
			"alias": "preset " + str(p.id),
			"cli": "fart catalog --format json",
			"kind": "preset",
			"page": -1,
			"arg": pi,
		})

func _on_palette_search_changed(new_text: String) -> void:
	_rebuild_palette_items(new_text)

func _rebuild_palette_items(query: String) -> void:
	palette_list.clear()
	palette_filtered.clear()
	var q: String = query.strip_edges().to_lower()
	for idx in palette_actions.size():
		var item: Dictionary = palette_actions[idx]
		var hay := (str(item.ws) + " " + str(item.title) + " " + str(item.alias) + " " + str(item.cli)).to_lower()
		if q.is_empty() or hay.contains(q):
			palette_filtered.append(item)
			palette_list.add_item("[%s]  %s   ·   CLI: %s" % [item.ws, item.title, item.cli])
	if palette_list.get_item_count() > 0:
		palette_list.select(0, true)

func _selected_palette_entry() -> Dictionary:
	if palette_filtered.is_empty():
		return {}
	var sel := palette_list.get_selected_items()
	var row_i: int = int(sel[0]) if sel.size() > 0 else 0
	if row_i >= 0 and row_i < palette_filtered.size():
		return palette_filtered[row_i]
	return {}

func _run_selected_palette() -> void:
	var sel := palette_list.get_selected_items()
	var row_i: int = int(sel[0]) if sel.size() > 0 else 0
	_run_palette_item(row_i)

func _run_palette_item(row_idx: int) -> void:
	if row_idx < 0 or row_idx >= palette_filtered.size():
		return
	var item: Dictionary = palette_filtered[row_idx]
	_close_palette()
	match str(item.kind):
		"page":
			_page(int(item.page))
		"enc":
			enclosure.select_subtab(int(item.arg))
			_page(8)
		"mission":
			_page(0)
			_mission()
		"map":
			_page(0)
			if not map_mode:
				_map()
		"research":
			depth_mode = 2
			_page(0)
			_populate_sample_table()
			_preferences()
			_sync()
		"live_nozzle":
			enclosure.select_subtab(2)
			enclosure.select_nozzle_view(0)
			_page(8)
			enclosure.run_live_nozzle_offatlas(1.125)
		"live_bench":
			_page(0)
			_trigger_live_bench()
		"units":
			_units_toggle()
		"humor":
			_jokes()
		"theme":
			_theme_next()
		"preset":
			_apply_preset(int(item.arg))

func _copy_palette_cli() -> void:
	var item: Dictionary = _selected_palette_entry()
	if item.is_empty():
		return
	var cli: String = str(item.cli)
	DisplayServer.clipboard_set(cli)
	status = cli + "   copied"
	palette_status.text = "Copied: " + cli
	queue_redraw()

func _gear_icon(col: Color) -> ImageTexture:
	# Procedural anti-aliased 8-tooth vector gear icon (zero Unicode font dependency across OSes).
	var sz: int = 24
	var img := Image.create_empty(sz, sz, false, Image.FORMAT_RGBA8)
	var center := Vector2(11.5, 11.5)
	for y in sz:
		for x in sz:
			var p := Vector2(float(x), float(y)) - center
			var r: float = p.length()
			var ang: float = atan2(p.y, p.x)
			var tooth: float = 0.5 + 0.5 * cos(ang * 8.0)
			var outer_r: float = 7.4 + 2.4 * clampf((tooth - 0.35) * 2.8, 0.0, 1.0)
			var outer_cov: float = clampf(outer_r - r + 0.6, 0.0, 1.0)
			var hole_cov: float = clampf(r - 3.3 + 0.6, 0.0, 1.0)
			var alpha: float = outer_cov * hole_cov
			if alpha > 0.01:
				img.set_pixel(x, y, Color(col.r, col.g, col.b, col.a * alpha))
	return ImageTexture.create_from_image(img)

func _settings_btn(id: String, title: String, box: Rect2, action: Callable, tip: String) -> void:
	var b := Button.new()
	b.text = title
	b.position = box.position
	b.size = box.size
	b.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	b.add_theme_font_size_override("font_size", 14)
	b.tooltip_text = tip
	b.accessibility_name = title if not title.is_empty() else tip
	b.pressed.connect(action)
	settings_controls[id] = b
	settings_panel.add_child(b)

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

func _style(bg: Color, border: Color, radius := 9, border_w := 1) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(border_w)
	s.set_corner_radius_all(radius)
	return s

func _palette() -> void:
	var hc: bool = scheme == 3
	dark = hc or scheme == 2 or (scheme == 0 and DisplayServer.is_dark_mode())
	if hc:
		paper = Color("000000")
		panel = Color("0c0c0c")
		faint = Color("5c5c5c")
		soft = Color("1f1f1f")
		ink = Color("ffffff")
		muted = Color("d4d4d4")
		accent = Color("ffd54f")
	else:
		paper = Color("161616" if dark else "f8f8f7")
		panel = Color("1d1d1d" if dark else "ffffff")
		faint = Color("363636" if dark else "dededb")
		soft = Color("303030" if dark else "ebebe9")
		ink = Color("f3f3f2" if dark else "1a1a19")
		muted = Color("ababaa" if dark else "61615f")
		accent = Color("ffb473" if dark else "a33e0e")
	gear_icon = _gear_icon(ink)
	library.apply_palette(paper, panel, faint, ink, muted, soft, accent)
	settings_panel.add_theme_stylebox_override("panel", _style(panel, muted, 12, 1))
	settings_title.add_theme_color_override("font_color", ink)
	settings_sub.add_theme_color_override("font_color", muted)
	palette_panel.add_theme_stylebox_override("panel", _style(panel, accent, 12, 2))
	palette_title.add_theme_color_override("font_color", ink)
	palette_status.add_theme_color_override("font_color", muted)
	palette_search.add_theme_stylebox_override("normal", _style(paper, faint, 8, 1))
	palette_search.add_theme_stylebox_override("focus", _style(paper, accent, 8, 2))
	palette_search.add_theme_color_override("font_color", ink)
	palette_search.add_theme_color_override("font_placeholder_color", muted)
	palette_list.add_theme_stylebox_override("panel", _style(paper, faint, 8, 1))
	palette_list.add_theme_stylebox_override("selected", _style(soft, accent, 6, 1))
	palette_list.add_theme_stylebox_override("selected_focus", _style(soft, accent, 6, 2))
	palette_list.add_theme_color_override("font_color", ink)
	palette_list.add_theme_color_override("font_selected_color", ink)
	sample_table.add_theme_stylebox_override("panel", _style(paper, faint, 8, 1))
	sample_table.add_theme_stylebox_override("selected", _style(soft, accent, 6, 1))
	sample_table.add_theme_stylebox_override("selected_focus", _style(soft, accent, 6, 2))
	sample_table.add_theme_color_override("font_color", ink)
	sample_table.add_theme_color_override("font_selected_color", ink)
	for slider in knobs + designer.sliders + enclosure.sliders:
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
		slider.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, accent, 4, 2))
	if not current.is_empty():
		_sync()

func _toggle_settings() -> void:
	if settings_open:
		_close_settings()
		return
	_capture_modal_return(controls.get("settings", null))
	palette_open = false
	settings_open = true
	_announce("Settings drawer opened")
	_sync()
	if DisplayServer.get_name() != "headless" and settings_controls.has("set_theme"):
		settings_controls.set_theme.grab_focus()

func _close_settings() -> void:
	if settings_open:
		settings_open = false
		_announce("Settings drawer closed")
		_sync()
		_restore_modal_focus(controls.get("settings", null))

func _theme_next() -> void:
	scheme = (scheme + 1) % THEMES.size()
	_palette()
	_preferences()

func _text_scale_toggle() -> void:
	large_text = not large_text
	_preferences()
	_sync()

func _cmap_next() -> void:
	cmap_index = (cmap_index + 1) % ResponseMap.CMAP_NAMES.size()
	response.rebuild(cmap_index, data.axes)
	if not current.is_empty():
		_rebuild_spectrum_texture()
	_preferences()
	_sync()

func _motion_toggle() -> void:
	reduced_motion = not reduced_motion
	library.chamber.reduced_motion = reduced_motion
	library.chamber.queue_redraw()
	_preferences()
	_sync()

func _depth_next() -> void:
	# Switching Explorer <-> Lab <-> Research preserves pick, pin, phase, and record_sha256 identically.
	depth_mode = (depth_mode + 1) % DEPTHS.size()
	if depth_mode == 2:
		_populate_sample_table()
	_preferences()
	_sync()

func _populate_sample_table() -> void:
	sample_table.clear()
	if current.is_empty() or not current.has("trace"):
		return
	var trace: Array = current.trace
	var pin_p_pa: float = float(reference.get("overpressure_pa", current.get("overpressure_pa", 0.0)))
	for idx in trace.size():
		var pt: Array = trace[idx]
		if pt.size() < 4:
			continue
		var p_pa: float = float(pt[1])
		var p_str: String = _fmt_bench_value(3, p_pa)
		var dp_pa: float = p_pa - pin_p_pa
		var dp_str: String = "%+.3f psi" % (dp_pa * (1290320000.0 / 8896443230521.0)) if use_imperial else "%+.2f Pa" % dp_pa
		var row_idx := sample_table.add_item(
			"#%02d  |  t = %7.3f ms  |  gauge = %s (pin Δ %s)  |  flow = %7.3f mg/s  |  thrust = %6.3f mN"
			% [idx, float(pt[0]) * 1000.0, p_str, dp_str, float(pt[2]) * 1e6, float(pt[3]) * 1000.0]
		)
		sample_table.set_item_metadata(row_idx, idx)
	_sync_sample_table_selection()

func _sync_sample_table_selection() -> void:
	if current.is_empty() or not current.has("trace") or sample_table.get_item_count() == 0:
		return
	var target_s := phase * duration
	var best_item := 0
	var best_diff := INF
	for item_idx in sample_table.get_item_count():
		var trace_idx := int(sample_table.get_item_metadata(item_idx))
		if trace_idx >= 0 and trace_idx < current.trace.size():
			var d := absf(float(current.trace[trace_idx][0]) - target_s)
			if d < best_diff:
				best_diff = d
				best_item = item_idx
	sample_table.select(best_item, true)

func _table_select(index: int) -> void:
	if current.is_empty() or not current.has("trace") or index < 0 or index >= sample_table.get_item_count():
		return
	var trace_idx := int(sample_table.get_item_metadata(index))
	if trace_idx < 0 or trace_idx >= current.trace.size():
		return
	var t_s := float(current.trace[trace_idx][0])
	if duration > 0.0:
		_seek(t_s / duration)

func _preferences() -> void:
	if check:
		return
	var config := ConfigFile.new()
	config.set_value("lab", "theme", scheme)
	config.set_value("lab", "humor", humor)
	config.set_value("lab", "colormap", cmap_index)
	config.set_value("lab", "reduced_motion", reduced_motion)
	config.set_value("lab", "large_text", large_text)
	config.set_value("lab", "depth", depth_mode)
	config.set_value("lab", "imperial_units", use_imperial)
	config.set_value("lab", "preset", user_preset)
	config.save(PROFILE)

func _jokes() -> void:
	humor = not humor
	_preferences()
	_sync()

func _units_toggle() -> void:
	use_imperial = not use_imperial
	_update_knob_labels()
	if depth_mode == 2:
		_populate_sample_table()
	_announce("Display units set to " + ("Imperial" if use_imperial else "SI"))
	_preferences()
	_sync()

func _preset_next() -> void:
	var next_i: int = (user_preset + 1) % USER_PRESETS.size()
	if next_i == 0:
		next_i = 1
	_apply_preset(next_i)

func _apply_preset(idx: int) -> void:
	var p_idx: int = clampi(idx, 0, USER_PRESETS.size() - 1)
	user_preset = p_idx
	var p: Dictionary = USER_PRESETS[p_idx]
	# Never override theme, reduced_motion, or large_text (accessibility settings preserved).
	if int(p.depth) >= 0:
		depth_mode = clampi(int(p.depth), 0, 2)
		if depth_mode == 2:
			_populate_sample_table()
	if int(p.humor) >= 0:
		humor = int(p.humor) == 1
	if int(p.imperial) >= 0:
		use_imperial = int(p.imperial) == 1
	_update_knob_labels()
	if int(p.page) >= 0:
		if int(p.enc_sub) >= 0:
			enclosure.select_subtab(int(p.enc_sub))
		_page(int(p.page))
	else:
		_sync()
	status = "Preset %s applied (workspace, depth, humor, units only; physics digest unchanged)." % str(p.label)
	_announce("Preset %s applied" % str(p.label))
	_preferences()
	_sync()

func _active_workspace() -> int:
	if page in [1, 2, 4, 9]:
		return 0
	if page in [0, 7] or (page == 8 and enclosure.subtab < 3):
		return 1
	if page in [3, 6, 10]:
		return 2
	if page == 5 or (page == 8 and enclosure.subtab == 3):
		return 3
	return 1

func _active_dest_index() -> int:
	for di in DESTINATIONS.size():
		var d: Dictionary = DESTINATIONS[di]
		if int(d.page) != page:
			continue
		if int(d.enc_sub) == -1:
			return di
		if int(d.enc_sub) == 3 and enclosure.subtab == 3:
			return di
		if int(d.enc_sub) == 0 and enclosure.subtab < 3:
			return di
	return 0

func _activate_dest(d: Dictionary) -> void:
	if int(d.page) == 8:
		if int(d.enc_sub) == 3:
			enclosure.select_subtab(3)
		elif enclosure.subtab >= 3:
			enclosure.select_subtab(0)
	_page(int(d.page))

func _f6_step(delta: int) -> void:
	var cur_i: int = _active_dest_index()
	var next_i: int = posmod(cur_i + delta, DESTINATIONS.size())
	_activate_dest(DESTINATIONS[next_i])

func _cycle_workspace(delta: int) -> void:
	var cur_ws: int = _active_workspace()
	var next_ws: int = posmod(cur_ws + delta, 4)
	_select_workspace(next_ws)

func _select_workspace(ws_idx: int) -> void:
	if ws_idx == 4:
		_toggle_settings()
		return
	var pages_arr: Array = WORKSPACES[clampi(ws_idx, 0, 3)].pages
	if pages_arr.is_empty():
		return
	# If already in this workspace, keep current page; otherwise open first page of workspace.
	if _active_workspace() != ws_idx:
		_activate_dest(pages_arr[0])

func _select_subpage(sub_idx: int) -> void:
	var pages_arr: Array = WORKSPACES[_active_workspace()].pages
	if sub_idx >= 0 and sub_idx < pages_arr.size():
		_activate_dest(pages_arr[sub_idx])

func _page(next: int) -> void:
	settings_open = false
	palette_open = false
	speaker.stop()
	_cancel_pair()
	library.speaker.stop()
	library.playing = false
	library._sync()
	if page == 7 or page == 8:
		designer.active = false
		enclosure.fun_anim_active = false
		_render_audio()
	page = next
	library.visible = page == 5
	library.set_process_input(library.visible)
	running = false
	dragging = false
	scored = false
	status = ""
	phase = 0.0 if page == 1 else 0.43
	_announce("Opened %s" % WORKSPACES[_active_workspace()].label)
	_sync()

func _chain_linear(nodes: Array[Control], closed_ring: bool) -> void:
	for ci in nodes.size():
		var cur_c: Control = nodes[ci]
		if ci + 1 < nodes.size():
			cur_c.focus_next = nodes[ci + 1].get_path()
		elif closed_ring and nodes.size() > 1:
			cur_c.focus_next = nodes[0].get_path()
		else:
			cur_c.focus_next = NodePath()
		if ci > 0:
			cur_c.focus_previous = nodes[ci - 1].get_path()
		elif closed_ring and nodes.size() > 1:
			cur_c.focus_previous = nodes[nodes.size() - 1].get_path()
		else:
			cur_c.focus_previous = NodePath()

func _set_group_focus_mode(nodes: Array, mode: int) -> void:
	for n in nodes:
		if n is Control:
			(n as Control).focus_mode = mode

func _sync_focus_order() -> void:
	var bg_controls := []
	bg_controls.append_array(controls.values())
	bg_controls.append_array(knobs)
	bg_controls.append_array(designer.sliders)
	bg_controls.append_array(enclosure.sliders)
	bg_controls.append(sample_table)
	bg_controls.append_array(library.buttons.values())
	var pal_all := [palette_search, palette_list]
	pal_all.append_array(palette_controls.values())
	var set_all := settings_controls.values()

	if palette_open:
		_set_group_focus_mode(bg_controls, Control.FOCUS_NONE)
		_set_group_focus_mode(set_all, Control.FOCUS_NONE)
		_set_group_focus_mode(pal_all, Control.FOCUS_ALL)
		var pal_chain: Array[Control] = [palette_search, palette_list]
		for pid in ["pal_go", "pal_copy", "pal_close"]:
			if palette_controls.has(pid):
				pal_chain.append(palette_controls[pid])
		_chain_linear(pal_chain, true)
		return

	if settings_open:
		_set_group_focus_mode(bg_controls, Control.FOCUS_NONE)
		_set_group_focus_mode(pal_all, Control.FOCUS_NONE)
		_set_group_focus_mode(set_all, Control.FOCUS_ALL)
		var set_chain: Array[Control] = []
		for sid in ["set_theme", "set_humor", "set_cmap", "set_motion", "set_text", "set_depth", "set_units", "set_preset", "set_keys", "set_close"]:
			if settings_controls.has(sid):
				set_chain.append(settings_controls[sid])
		_chain_linear(set_chain, true)
		return

	_set_group_focus_mode(bg_controls, Control.FOCUS_ALL)
	_set_group_focus_mode(pal_all, Control.FOCUS_NONE)
	_set_group_focus_mode(set_all, Control.FOCUS_NONE)

	var chain: Array[Control] = []
	var header_ids := ["ws0", "ws1", "ws2", "ws3", "ws4", "palette", "depth", "settings", "sub0", "sub1", "sub2", "sub3"]
	for id in header_ids:
		if controls.has(id) and controls[id].visible:
			chain.append(controls[id])

	var body: Array[Control] = []
	for id in controls:
		if header_ids.has(id):
			continue
		var c: Control = controls[id]
		if c.visible:
			body.append(c)
	for sl in knobs + designer.sliders + enclosure.sliders:
		if sl is Control and sl.visible:
			body.append(sl)
	if sample_table.visible:
		body.append(sample_table)
	if page == 5:
		for lb in library.buttons.values():
			if lb is Control and lb.visible:
				body.append(lb)
	body.sort_custom(func(a: Control, b: Control) -> bool:
		var ya := roundi(a.position.y / 16.0)
		var yb := roundi(b.position.y / 16.0)
		if ya != yb:
			return ya < yb
		return a.position.x < b.position.x
	)
	chain.append_array(body)
	_chain_linear(chain, false)

func _sync() -> void:
	controls.pulse.text = "Stop" if designer.active else "Pulse"
	for slider in designer.sliders:
		slider.visible = page == 7
	for si in enclosure.sliders.size():
		enclosure.sliders[si].visible = page == 8 and enclosure.slider_visible()
	controls.map.text = "Map: traces" if map_mode else "Response map"
	if controls.has("live_bench"):
		controls.live_bench.text = "Solving..." if live_bench_busy else "Live Solve"
		controls.live_bench.accessibility_name = (
			"Off-grid Discharge solve running in background Rust thread"
			if live_bench_busy
			else "Solve off-grid Discharge bench condition asynchronously via background Rust thread"
		)
	controls.assist.text = "Engine   +5 mm/s" if assisted else "Engine   Off"
	controls.settings.text = "×" if settings_open else ""
	controls.settings.icon = null if settings_open else gear_icon
	controls.depth.text = "Depth: " + DEPTHS[depth_mode]
	settings_panel.visible = settings_open
	palette_panel.visible = palette_open
	sample_table.visible = page == 0 and depth_mode == 2 and not map_mode
	settings_controls.set_theme.text = "Theme:   " + THEMES[scheme]
	settings_controls.set_humor.text = "Humor & Fun Mode:   " + ("On" if humor else "Off")
	settings_controls.set_cmap.text = "Scientific colormap:   " + ResponseMap.CMAP_NAMES[cmap_index]
	settings_controls.set_motion.text = "Reduced motion:   " + ("On" if reduced_motion else "Off")
	settings_controls.set_text.text = "Large text (+12%):   " + ("On" if large_text else "Off")
	settings_controls.set_depth.text = "Workbench depth:   " + DEPTHS[depth_mode]
	settings_controls.set_units.text = "Units:   " + ("Imperial (exports SI)" if use_imperial else "SI (mL, mm², Pa)")
	settings_controls.set_preset.text = "Preset:   " + str(USER_PRESETS[user_preset].label)
	for sid in ["set_theme", "set_humor", "set_cmap", "set_motion", "set_text", "set_depth", "set_units", "set_preset"]:
		if settings_controls.has(sid):
			settings_controls[sid].accessibility_name = settings_controls[sid].text
	if controls.has("settings"):
		controls.settings.accessibility_name = "Close Settings" if settings_open else "Settings"
	library.set_process_input(library.visible and not palette_open and not settings_open)
	library.humor_on = humor
	library.reduced_motion = reduced_motion
	library.large_text = large_text
	library.chamber.reduced_motion = reduced_motion
	library._sync()
	for sid in settings_controls:
		var sb: Button = settings_controls[sid]
		var is_close: bool = sid == "set_close"
		var s_fill := ink if is_close else soft
		var s_text := paper if is_close else ink
		sb.add_theme_font_size_override("font_size", _eff_px(13))
		sb.add_theme_stylebox_override("normal", _style(s_fill, s_fill if is_close else faint))
		sb.add_theme_stylebox_override("hover", _style(s_fill, muted))
		sb.add_theme_stylebox_override("pressed", _style(s_fill, ink))
		sb.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, accent, 9, 2))
		for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			sb.add_theme_color_override(state, s_text)
	for pid in palette_controls:
		var pb: Button = palette_controls[pid]
		var is_go: bool = pid == "pal_go"
		var p_fill := ink if is_go else soft
		var p_text := paper if is_go else ink
		pb.add_theme_font_size_override("font_size", _eff_px(13))
		pb.add_theme_stylebox_override("normal", _style(p_fill, p_fill if is_go else faint))
		pb.add_theme_stylebox_override("hover", _style(p_fill, muted))
		pb.add_theme_stylebox_override("pressed", _style(p_fill, ink))
		pb.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, accent, 8, 2))
		for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			pb.add_theme_color_override(state, p_text)
	var cur_ws: int = _active_workspace()
	var ws_pages: Array = WORKSPACES[cur_ws].pages
	for si in 4:
		var sub_btn: Button = controls["sub" + str(si)]
		if si < ws_pages.size():
			var d: Dictionary = ws_pages[si]
			sub_btn.text = str(d.label)
			sub_btn.accessibility_name = "%s -> %s" % [WORKSPACES[cur_ws].label, d.label]
			sub_btn.visible = true
		else:
			sub_btn.visible = false
	enclosure.sync_controls(self)
	designer.sync_controls(self)
	missions_panel.sync_controls(self)
	analyze_panel.sync_controls(self)
	controls.play.text = "Pause" if running else ("Resume" if scored and phase < 1 else ("Launch" if page == 1 else ("Run" if mission == 0 else "Test")))
	controls.play.accessibility_name = controls.play.text + " simulation"
	controls.sound.text = "Sound   " + ("on" if sound else "off")
	controls.sound.accessibility_name = "Bench audio output: " + ("on" if sound else "off")
	controls.task.text = TASKS[mission] + "    ›"
	controls.task.accessibility_name = "Bench mission: " + TASKS[mission]
	controls.hint.text = ("Hide" if hint else "Hint") if reachable else "Repin"
	controls.hint.accessibility_name = "Replace unreachable pin with solvable starter" if not reachable else ("Hide mission hint" if hint else "Show mission hint")
	controls.hint.tooltip_text = "" if reachable else "Replace the pin with a solvable starting run. Keep the current run."
	controls.map.accessibility_name = "Show pressure and flow traces" if map_mode else "Show equitime contour response map"
	controls.assist.accessibility_name = "Orbital engine assist: +5 mm/s active" if assisted else "Orbital engine assist: off"
	controls.study.text = (["Fixed coefficient", "One changed run", "Hidden bias"][study] if revealed else ["Case A", "Case B", "Case C"][study]) + "    ›"
	controls.study.accessibility_name = "Inference study selector: " + controls.study.text
	controls.reveal.text = "Hide fourth reading" if revealed else "Reveal fourth reading"
	controls.reveal.accessibility_name = controls.reveal.text
	var obs: Dictionary = data.dock[dock_key]
	for i in 3:
		controls["switch" + str(i)].text = "Phase %d    +1" % (i + 1)
		controls["switch" + str(i)].accessibility_name = "Increment relay phase %d (currently %d modulo 5)" % [i + 1, pattern[i]]
	for i in 2:
		var ch_txt := str(obs.choices[i]).capitalize() if obs.choices.size() else ""
		controls[["left", "right"][i]].text = ch_txt
		if not ch_txt.is_empty():
			controls[["left", "right"][i]].accessibility_name = "Pier 9 action: " + ch_txt
	for slider in knobs:
		slider.visible = page < 2
	for id in controls:
		var b: Button = controls[id]
		var top_nav: bool = id.begins_with("ws") or id in ["palette", "depth", "settings"]
		var sub_nav: bool = id.begins_with("sub") and b.visible
		if not sub_nav and not id.begins_with("sub"):
			b.visible = (
				top_nav
				or (page == 7 and (id.begins_with("form") or id in ["pulse", "designcopy", "sound", "evidence"]))
				or (page == 8 and id.begins_with("enc_") and enclosure.control_visible(id))
				or (page == 9 and id.begins_with("mis_") and missions_panel.control_visible(id))
				or (page == 10 and id.begins_with("ana_") and analyze_panel.control_visible(id))
				or (page < 2 and id in ["pin", "restore", "undo", "reset", "copy", "csv", "play", "sound"])
				or (page == 0 and id in ["task", "hint", "map", "pair", "live_bench"])
				or (page == 0 and depth_mode == 2 and not map_mode and id == "worksheet")
				or (page == 1 and id in ["lighter", "heavier", "assist"])
				or (page == 2 and id in ["left", "right"] and obs.choices.size() > 0)
				or (page in [2, 4] and id == "again")
				or (page == 3 and id in ["study", "reveal"])
				or (page == 4 and id.begins_with("switch"))
			)
		if not b.visible:
			continue
		var is_preset: bool = id.begins_with("form") and designer.pick == designer.PRESETS[int(id.substr(4))]
		var is_enc_active: bool = page == 8 and id.begins_with("enc_") and enclosure.control_active(id)
		var is_mis_active: bool = page == 9 and id.begins_with("mis_") and missions_panel.control_active(id)
		var is_ana_active: bool = page == 10 and id.begins_with("ana_") and analyze_panel.control_active(id)
		var is_sub_active: bool = false
		if sub_nav:
			var d_sub: Dictionary = ws_pages[int(str(id).substr(3))]
			is_sub_active = (int(d_sub.page) == page) and (int(d_sub.enc_sub) == -1 or (int(d_sub.enc_sub) == 3 and enclosure.subtab == 3) or (int(d_sub.enc_sub) == 0 and enclosure.subtab < 3))
		var is_ws_active: bool = (id == "ws" + str(cur_ws)) or (id == "ws4" and settings_open)
		var active: bool = is_ws_active or is_sub_active or (id == "settings" and settings_open) or (id == "palette" and palette_open) or is_preset or is_enc_active or is_mis_active or is_ana_active
		var primary: bool = id in ["play", "reveal", "pulse"]
		var fill := ink if primary else (soft if active else (paper if (top_nav or sub_nav) else panel))
		var text := paper if primary else ink
		b.add_theme_stylebox_override("normal", _style(fill, fill if (top_nav and not active) or primary else (accent if is_sub_active or is_ws_active else faint)))
		b.add_theme_stylebox_override("hover", _style(fill, muted))
		b.add_theme_stylebox_override("pressed", _style(fill, ink))
		b.add_theme_stylebox_override("focus", _style(Color.TRANSPARENT, accent, 9, 2))
		for state in ["font_color", "font_hover_color", "font_pressed_color", "font_focus_color"]:
			b.add_theme_color_override(state, text)
	_sync_focus_order()
	queue_redraw()

func _record(indices: Array) -> Dictionary:
	var offset := 0
	for i in 4:
		offset = offset * data.axes[i].size() + int(indices[i])
	return data.runs[offset]

func _fmt_bench_value(i: int, val: float) -> String:
	if not use_imperial:
		if i == 3:
			return "%.0f Pa (gauge)" % val
		return UNITS[i] % val
	match i:
		0: return "%.2f fl oz" % (val * (16000000.0 / 473176473.0))
		1: return "%.5f in²" % (val / 645.16)
		2: return "%.2f Cd" % val
		_: return "%.3f psi (g)" % (val * (1290320000.0 / 8896443230521.0))

func _fmt_axis_bound(i: int, val: float) -> String:
	if not use_imperial:
		return str(val)
	match i:
		0: return "%.1f fl oz" % (val * (16000000.0 / 473176473.0))
		1: return "%.4f in²" % (val / 645.16)
		2: return "%.2f" % val
		_: return "%.3f psi" % (val * (1290320000.0 / 8896443230521.0))

func _update_knob_labels() -> void:
	if data.is_empty():
		return
	for i in 4:
		knobs[i].tooltip_text = LABELS[i] + ": " + _fmt_bench_value(i, float(data.axes[i][pick[i]]))
		knobs[i].accessibility_name = knobs[i].tooltip_text

func _refresh() -> void:
	current = _record(pick)
	reference = _record(pin)
	_check_mission()
	for i in 4:
		knobs[i].set_value_no_signal(pick[i])
	_update_knob_labels()
	duration = maxf(maxf(current.elapsed_s, reference.elapsed_s), current.samples / 48000.0)
	_populate_sample_table()
	_render_audio()
	_announce("Run selected: %s, t99 %.2f ms" % [_fmt_bench_value(1, float(current.area_mm2)), float(current.t99_s) * 1000.0])
	_stop()

const MAX_INFLIGHT_LIVE_THREADS := 2

func _is_hex64(s: String) -> bool:
	if s.length() != 64:
		return false
	for i in 64:
		var ch: String = s.substr(i, 1)
		if not ("0123456789abcdefABCDEF".contains(ch)):
			return false
	return true

func _trigger_live_bench() -> void:
	if current.is_empty():
		return
	_reap_live_threads()
	if live_threads.size() >= MAX_INFLIGHT_LIVE_THREADS:
		status = "Live solver busy; waiting for in-flight solve."
		_sync()
		return
	var bin_path: String = enclosure._find_rust_binary()
	if bin_path.is_empty():
		live_bench_busy = false
		live_bench_error = "Live Rust binary (`fart`) not found beside app or via FART_BIN."
		status = live_bench_error
		queue_redraw()
		return
	var v_ml: float = clampf(float(current.get("volume_ml", 100.0)) + 7.5, 55.0, 195.0)
	var a_mm2: float = clampf(float(current.get("area_mm2", 1.0)) + 0.07, 0.55, 1.95)
	var cd_val: float = clampf(float(current.get("cd", 0.8)) + 0.02, 0.62, 0.88)
	var pa_val: float = clampf(float(current.get("overpressure_pa", 930.0)) + 115.0, 400.0, 4100.0)
	live_bench_seq += 1
	var seq: int = live_bench_seq
	live_bench_busy = true
	live_bench_error = ""
	status = "Solving off-grid (%.1f mL, %.2f mm², %.2f, %.0f Pa) off UI thread..." % [v_ml, a_mm2, cd_val, pa_val]
	var t := Thread.new()
	live_threads.append(t)
	var err: Error = t.start(_live_bench_worker.bind(seq, bin_path, v_ml, a_mm2, cd_val, pa_val))
	if err != OK:
		live_threads.erase(t)
		live_bench_busy = false
		live_bench_error = "Failed to spawn background solver thread (%d)." % err
		status = live_bench_error
	_sync()

func _live_bench_worker(seq: int, bin_path: String, v_ml: float, a_mm2: float, cd_val: float, pa_val: float) -> void:
	var t0_us: int = Time.get_ticks_usec()
	var output: Array = []
	var rc: int = OS.execute(
		bin_path,
		PackedStringArray(["bench", "%.2f" % v_ml, "%.3f" % a_mm2, "%.3f" % cd_val, "%.1f" % pa_val]),
		output,
		false
	)
	var elapsed_ms: float = float(Time.get_ticks_usec() - t0_us) / 1000.0
	var res: Dictionary = {}
	if rc != 0 or output.is_empty():
		res = {"_error": "Live Rust bench exited %d." % rc}
	else:
		var raw_text: String = str(output[0]).strip_edges()
		if raw_text.is_empty() or raw_text.length() > 2_097_152:
			res = {"_error": "Live Rust bench response empty or oversized."}
		else:
			var parsed: Variant = JSON.parse_string(raw_text)
			if parsed is Dictionary:
				var d: Dictionary = parsed
				var t99_val: float = float(d.get("t99_s", NAN))
				if _is_hex64(str(d.get("record_sha256", ""))) and is_finite(t99_val):
					res = d
				else:
					res = {"_error": "Malformed live Rust bench digest or metrics."}
			else:
				res = {"_error": "Malformed live Rust bench response."}
	call_deferred("_on_live_bench_done", seq, res, elapsed_ms)

func _reap_live_threads() -> void:
	var still_active: Array[Thread] = []
	for t in live_threads:
		if not t.is_started():
			continue
		if not t.is_alive():
			t.wait_to_finish()
		else:
			still_active.append(t)
	live_threads = still_active

func _on_live_bench_done(seq: int, res: Dictionary, elapsed_ms: float) -> void:
	_reap_live_threads()
	if seq != live_bench_seq:
		return
	live_bench_busy = false
	live_bench_ms = elapsed_ms
	if res.has("_error"):
		live_bench_error = str(res._error)
		status = live_bench_error
		_sync()
		return
	live_bench_error = ""
	live_bench_eval = res
	var t99_ms: float = float(res.get("t99_s", 0.0)) * 1000.0
	var sha_short: String = str(res.get("record_sha256", "")).left(12)
	status = "Live off-grid solve (%.1f ms UI-free): t99 = %.2f ms · SHA %s" % [elapsed_ms, t99_ms, sha_short]
	_announce("Live off-grid solve finished: t99 %.2f ms" % t99_ms)
	_sync()

func _exit_tree() -> void:
	for t in live_threads:
		if t.is_started():
			t.wait_to_finish()
	live_threads.clear()

func _rebuild_spectrum_texture() -> void:
	if spectrum_bins.size() < 96 * 64:
		return
	var img := Image.create_empty(96, 64, false, Image.FORMAT_RGB8)
	for x in 96:
		for y in 64:
			img.set_pixel(x, 63 - y, _heat(float(spectrum_bins[x * 64 + y]) / 80.0))
	spectrum = ImageTexture.create_from_image(img)

func _render_audio() -> void:
	spectrum_bins = Marshalls.base64_to_raw(current.spectrum)
	_rebuild_spectrum_texture()
	var pcm := Marshalls.base64_to_raw(current.pcm)
	var clip := AudioStreamWAV.new()
	clip.format = AudioStreamWAV.FORMAT_16_BITS
	clip.mix_rate = 48000
	clip.data = pcm
	speaker.stream = clip
	peaks.clear()
	var total_samples := mini(int(current.samples), pcm.size() / 2)
	for i in 512:
		var limits := Vector2(0.0, 0.0)
		var lo := int(i * total_samples / 512)
		var hi := maxi(lo + 1, int((i + 1) * total_samples / 512))
		for j in range(lo, mini(hi, total_samples)):
			var v := float(pcm.decode_s16(2 * j)) / 32768.0
			limits.x = minf(limits.x, v)
			limits.y = maxf(limits.y, v)
		peaks.append(limits)

func _heat(v: float) -> Color:
	return ResponseMap.sample_cmap(cmap_index, v)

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
		pin = [2, 2, 2, 1] if mission == 3 else DEFAULT.duplicate()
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
	study = (study + 1) % 3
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
		pattern = [0, 0, 0]
	_sync()

func _shift(i: int) -> void:
	pattern[i] = (pattern[i] + 1) % 5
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
	var was_map := map_mode
	if page == 0 and map_mode:
		map_mode = false
	if running:
		running = false
		speaker.stop()
		_cancel_pair()
	else:
		if phase >= 1.0 or not scored or was_map:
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
	if page == 7:
		designer.tick(delta)
		return
	if page == 8:
		enclosure.tick(delta)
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
	var step_scale := 0.55 if reduced_motion else 1.0
	phase = minf(1.0, phase + delta * step_scale / (4.0 if page == 1 else 2.4))
	if phase == 1.0:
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
	if library.save_dialog.visible or file.visible:
		return
	if palette_open and event is InputEventMouseButton and event.pressed:
		if not palette_panel.get_rect().has_point(event.position) and not controls.palette.get_rect().has_point(event.position):
			_close_palette()
			get_viewport().set_input_as_handled()
		return
	if settings_open and event is InputEventMouseButton and event.pressed:
		if not settings_panel.get_rect().has_point(event.position) and not controls.settings.get_rect().has_point(event.position):
			_close_settings()
			get_viewport().set_input_as_handled()
		return
	if not (event is InputEventKey) or not event.pressed or event.echo:
		return
	if (event.ctrl_pressed or event.meta_pressed) and not event.alt_pressed:
		match event.keycode:
			KEY_K:
				_toggle_palette()
				get_viewport().set_input_as_handled()
			KEY_PAGEDOWN:
				_cycle_workspace(1)
				get_viewport().set_input_as_handled()
			KEY_PAGEUP:
				_cycle_workspace(-1)
				get_viewport().set_input_as_handled()
		return
	if event.ctrl_pressed or event.meta_pressed or event.alt_pressed:
		return
	if palette_open:
		match event.keycode:
			KEY_ESCAPE:
				_close_palette()
				get_viewport().set_input_as_handled()
			KEY_UP:
				var sel := palette_list.get_selected_items()
				var cur_row: int = int(sel[0]) if sel.size() > 0 else 0
				if palette_list.get_item_count() > 0:
					palette_list.select(maxi(0, cur_row - 1), true)
				get_viewport().set_input_as_handled()
			KEY_DOWN:
				var sel := palette_list.get_selected_items()
				var cur_row: int = int(sel[0]) if sel.size() > 0 else -1
				if palette_list.get_item_count() > 0:
					palette_list.select(mini(palette_list.get_item_count() - 1, cur_row + 1), true)
				get_viewport().set_input_as_handled()
			KEY_ENTER, KEY_KP_ENTER:
				_run_selected_palette()
				get_viewport().set_input_as_handled()
		return
	if settings_open:
		if event.keycode == KEY_ESCAPE:
			_close_settings()
			get_viewport().set_input_as_handled()
		return
	var focus := get_viewport().gui_get_focus_owner()
	if event.keycode == KEY_SPACE and (focus is BaseButton or focus is ItemList):
		return
	if event.keycode == KEY_D and focus is ItemList:
		return
	if event.keycode == KEY_F6:
		_f6_step(-1 if event.shift_pressed else 1)
	elif page == 7:
		match event.keycode:
			KEY_SPACE: designer.play()
			KEY_M: _audio()
			KEY_COMMA, KEY_PERIOD: designer.seek(designer.elapsed * 48000.0 / float(designer.row.samples) + (0.005 if event.keycode == KEY_PERIOD else -0.005))
			_: return
	elif page == 8:
		match event.keycode:
			KEY_M: _audio()
			KEY_1: enclosure.select_subtab(0)
			KEY_2: enclosure.select_subtab(1)
			KEY_3: enclosure.select_subtab(2)
			KEY_4: enclosure.select_subtab(3)
			KEY_SPACE:
				if enclosure.subtab == 1:
					enclosure.play_active_sound()
				else:
					return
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
			KEY_MINUS:
				if page == 1:
					_load_mass(-1)
				else:
					return
			KEY_EQUAL:
				if page == 1:
					_load_mass(1)
				else:
					return
			KEY_E:
				if page == 1:
					_assist()
				else:
					return
			KEY_D:
				if page == 0:
					_depth_next()
				else:
					return
			_: return
	else:
		return
	get_viewport().set_input_as_handled()

func _gui_input(event: InputEvent) -> void:
	if settings_open and event is InputEventMouseButton and event.pressed:
		if not settings_panel.get_rect().has_point(event.position):
			_close_settings()
			return
	if page == 7:
		if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
			dragging = event.pressed and designer.GRAPH.has_point(event.position)
		if dragging and (event is InputEventMouseMotion or event is InputEventMouseButton):
			designer.seek((event.position.x - designer.GRAPH.position.x) / designer.GRAPH.size.x)
		return
	if page != 0:
		return
	if not map_mode and depth_mode == 2:
		return
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		var scrub_box: Rect2 = response.PLOT if map_mode else (Rect2(468, 250, 620, 150) if depth_mode == 0 else Rect2(400, 220, 820, 440))
		dragging = event.pressed and scrub_box.has_point(event.position)
	if dragging and (event is InputEventMouseMotion or event is InputEventMouseButton):
		if map_mode:
			var next := response.select(event.position, data.axes, pick)
			if pick != next:
				_set_run(next)
			return
		var bar_x: float = 468.0 if depth_mode == 0 else chart.position.x
		var bar_w: float = 620.0 if depth_mode == 0 else chart.size.x
		_seek((event.position.x - bar_x) / bar_w)

func _seek(position_fraction: float) -> void:
	phase = clampf(position_fraction, 0, 1)
	running = false
	scored = false
	status = ""
	speaker.stop()
	_cancel_pair()
	_sync_sample_table_selection()
	_sync()

func _command() -> String:
	return "fart bench %d %.2f %.2f %d" % [current.volume_ml, current.area_mm2, current.cd, current.overpressure_pa]

func _copy() -> void:
	DisplayServer.clipboard_set(_command())
	status = _command() + "   copied"
	queue_redraw()

func _worksheet_json() -> String:
	var doc := {
		"schema": "fart.worksheet/v1",
		"title": "desktop-lab-export",
		"cells": [
			{
				"id": "current",
				"kind": "bench",
				"volume_ml": float(current.volume_ml),
				"area_mm2": float(current.area_mm2),
				"cd": float(current.cd),
				"overpressure_pa": float(current.overpressure_pa)
			},
			{
				"id": "pinned",
				"kind": "bench",
				"volume_ml": float(reference.volume_ml),
				"area_mm2": float(reference.area_mm2),
				"cd": float(reference.cd),
				"overpressure_pa": float(reference.overpressure_pa)
			}
		]
	}
	return JSON.stringify(doc, "  ")

func _copy_worksheet() -> void:
	DisplayServer.clipboard_set(_worksheet_json())
	status = "fart.worksheet/v1 JSON copied — run via `fart bench worksheet`"
	queue_redraw()

func _csv() -> String:
	var rows := "record_sha256,volume_ml,area_mm2,cd,overpressure_pa,time_s,gauge_pa,flow_kg_s,thrust_n\n"
	for point in current.trace:
		rows += current.record_sha256 + "," + ",".join([current.volume_ml, current.area_mm2, current.cd, current.overpressure_pa]) + "," + JSON.stringify(point, "", true, true).trim_prefix("[").trim_suffix("]") + "\n"
	return rows

func _export() -> void:
	pending_csv = _csv()
	file.current_file = "vent-" + current.record_sha256.left(12) + ".csv"
	file.popup_centered_ratio(0.7)

func _save(path: String) -> void:
	if pending_csv.is_empty() or not Library.export_allowed(path, "csv"):
		pending_csv = ""
		status = "Choose a local .csv file without a symbolic link."
		queue_redraw()
		return
	var out := FileAccess.open(path, FileAccess.WRITE)
	status = "Could not save data."
	if out:
		out.store_string(pending_csv)
		out.flush()
		if out.get_error() == OK:
			status = "Trace exported (metadata mL/mm², trace in SI units)."
		out.close()
	pending_csv = ""
	queue_redraw()

func _eff_px(px: int) -> int:
	return roundi(float(px) * 1.12) if (large_text and px <= 16) else px

func _text(x: float, y: float, s: String, px := 15, color := Color.TRANSPARENT, heavy := false) -> void:
	var eff_px: int = _eff_px(px)
	draw_string(bold if heavy else font, Vector2(x, y), s, HORIZONTAL_ALIGNMENT_LEFT, -1, eff_px, ink if color == Color.TRANSPARENT else color)

func _box(x: float, y: float, w: float, h: float) -> void:
	draw_style_box(_style(panel, faint, 14), Rect2(x, y, w, h))

func _line(x: float, y: float, end: float) -> void:
	draw_line(Vector2(x, y), Vector2(end, y), faint, 1)

func _draw() -> void:
	if current.is_empty():
		return
	if page == 5:
		draw_rect(Rect2(0, 0, 1280, 78), paper)
		draw_texture_rect(logo, Rect2(35, 14, 48, 48), false)
		_text(94, 44, "F.A.R.T. Lab", 21, ink, true)
		_line(0, 78, 1280)
		return
	draw_rect(Rect2(0, 0, 1280, 800), paper)
	draw_texture_rect(logo, Rect2(35, 14, 48, 48), false)
	_text(94, 44, "F.A.R.T. Lab", 21, ink, true)
	_line(0, 78, 1280)
	if page == 7:
		designer.draw(self)
		return
	if page == 8:
		enclosure.draw(self)
		_text(42, 779, status if status else "Worlds & Multiverse Lab   /   M Sound   Space Play   F6 View", 13, muted)
		return
	if page == 9:
		missions_panel.draw(self)
		_text(42, 779, status if status else "Escape Earth & What-If Missions   /   F6 View   Ctrl+K Search", 13, muted)
		return
	if page == 10:
		analyze_panel.draw(self)
		_text(42, 779, status if status else "Analyze Lab Visuals   /   Schlieren   Mic Array   NASA-STD-7009B   Sobol UQ", 13, muted)
		return
	if page < 2:
		_sidebar()
		_text(352, 136, "Discharge" if page == 0 else "Transfer orbit", 29, ink, true)
		match page:
			0: _lab()
			1: _flight()
		_text(42, 779, status if status else "Run   " + current.record_sha256.left(16) + "     /     Simulated air at 293.15 K", 13, muted)
		_text(745, 779, "Space Run   M Sound   D Depth   P Pin   R Restore   Z Undo   F6 View", 13, muted)
	else:
		match page:
			2: _dock()
			3: _analysis()
			4: _relay()
			6: _scale_view()
		_text(42, 779, "Offline   /   F6 cycles views", 13, muted)

func _sidebar() -> void:
	draw_line(Vector2(324, 78), Vector2(324, 750), faint)
	_text(42, 135, "Conditions", 22, ink, true)
	for i in 4:
		var y := 188 + i * 86
		_text(44, y, LABELS[i], 15, muted)
		var label: String = _fmt_bench_value(i, float(data.axes[i][pick[i]]))
		_text(290 - bold.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, _eff_px(16)).x, y, label, 16, ink, true)
		_text(44, y + 54, _fmt_axis_bound(i, float(data.axes[i][0])), 12, muted)
		var high := _fmt_axis_bound(i, float(data.axes[i][-1]))
		_text(290 - font.get_string_size(high, HORIZONTAL_ALIGNMENT_LEFT, -1, _eff_px(12)).x, y + 54, high, 12, muted)
	_line(42, 520, 294)
	var pin_txt: String = (
		"Pin %s · %s · %s" % [_fmt_bench_value(0, float(reference.volume_ml)), _fmt_bench_value(1, float(reference.area_mm2)), _fmt_bench_value(3, float(reference.overpressure_pa))]
		if use_imperial else
		("Pin %d mL · %.2f mm² · %.2f · %d Pa" % [reference.volume_ml, reference.area_mm2, reference.cd, reference.overpressure_pa]
		if large_text
		else "Pin   %d mL  /  %.2f mm²  /  %.2f  /  %d Pa" % [reference.volume_ml, reference.area_mm2, reference.cd, reference.overpressure_pa])
	)
	_text(43, 545, pin_txt, 11 if large_text else 13, muted)
	_line(42, 670, 294)

func _spectrogram_probe_text(audio_dur: float) -> String:
	if spectrum_bins.size() < 96 * 64 or audio_dur <= 0.0:
		return ""
	var t_cur := phase * duration
	if t_cur > audio_dur:
		return "Cursor after audio clip"
	var frame_idx := clampi(roundi((t_cur / audio_dur) * 95.0), 0, 95)
	var best_bin := 0
	var best_val := 0
	var base_off := frame_idx * 64
	for k in 64:
		var v := int(spectrum_bins[base_off + k])
		if v > best_val:
			best_val = v
			best_bin = k
	var hz := float(best_bin + 1) * (48000.0 / 1536.0)
	var db := float(best_val) - 80.0
	var tp_part := ""
	if current.has("intersample_true_peak_dbfs"):
		tp_part = " · TP %.1f" % float(current.intersample_true_peak_dbfs)
	return "%.0f Hz (%.0f dBFS)%s" % [hz, db, tp_part]

func _lab() -> void:
	if map_mode:
		response.paint(self)
		_mission_card()
		return
	if depth_mode == 0:
		_lab_explorer()
		return
	if depth_mode == 2:
		_lab_research()
		return
	_box(350, 165, 888, 289)
	var cur_flow0 := float(current.trace[0][2]) * 1e6 if current.trace.size() > 0 else 0.0
	_text(374, 200, "Initial flow", 14, muted)
	_text(462, 200, "%.2f mg/s" % cur_flow0, 16, ink, true)
	_text(610, 200, "Excess mass", 14, muted)
	_text(710, 200, "%.3f mg" % (current.excess_kg * 1e6), 16, ink, true)
	_text(829, 200, "99% released", 14, muted)
	_text(940, 200, "%.2f ms" % (current.t99_s * 1000), 16, ink, true)
	_text(1071, 200, "Pin  %.2f ms" % (reference.t99_s * 1000), 14, muted)
	_line(373, 217, 1215)
	_plot(1, "Gauge pressure", "Pa", 1, 250, 55)
	_plot(2, "Mass flow", "mg/s", 1e6, 339, 55)
	var cursor := 417.0 + phase * 796.0
	draw_line(Vector2(cursor, 247), Vector2(cursor, 397), accent, 1.5)
	_text(clampf(cursor - 24, 630, 960), 240, "%.2f ms" % (phase * duration * 1000.0), 13, accent, true)
	for i in 5:
		_text(minf(411 + i * 199, 1153), 419, "%.1f" % (i * duration * 250.0), 12, muted)
	_text(1199, 419, "ms", 12, muted)
	_text(376, 441, "Solid   Current     /     Dashed   Pin     /     Points   Solver samples", 13, muted)
	var gap: float = (current.t99_s - reference.t99_s) * 1000.0
	_text(966, 441, "99% clocks tied" if absf(gap) < 0.001 else "99%% gap    %+.3f ms" % gap, 14, ink, true)
	_box(350, 467, 888, 190)
	var audio_dur := float(current.samples) / 48000.0
	_text(374, 495, "Synthesized sound", 16, ink, true)
	_text(548, 495, "48 kHz · %s" % _spectrogram_probe_text(audio_dur), 12, muted)
	_text(960, 495, "−80", 12, muted)
	for i in 95:
		draw_line(Vector2(991 + i, 490), Vector2(991 + i, 483), _heat(float(i) / 94.0))
	_text(1095, 495, "0 dBFS", 12, muted)
	_text(364, 521, "2 kHz", 12, muted)
	_text(364, 551, "1 kHz", 12, muted)
	_text(362, 582, "31 Hz", 12, muted)
	var width: float = 796.0 * audio_dur / maxf(duration, 1e-9)
	# Half-cell centered alignment so column 0 aligns with t=0 and column 95 with t=audio_dur.
	var cell := width / 95.0
	if spectrum != null:
		draw_texture_rect(spectrum, Rect2(417.0 - 0.5 * cell, 509.0, width + cell, 77.0), false)
	_text(373, 623, "PCM", 13, muted)
	_line(417, 616, 417 + width)
	var upper := PackedVector2Array()
	var lower := PackedVector2Array()
	for i in peaks.size():
		var x := 417.0 + width * float(i) / 511.0
		upper.append(Vector2(x, 616.0 - 26.0 * peaks[i].y))
		lower.append(Vector2(x, 616.0 - 26.0 * peaks[i].x))
		draw_line(lower[-1], upper[-1], ink, 1.1, true)
	if upper.size() > 1:
		draw_polyline(upper, ink, 1.05, true)
		draw_polyline(lower, ink, 1.05, true)
	var sx := 417.0 + phase * 796.0
	draw_line(Vector2(sx, 508), Vector2(sx, 642), accent, 1.4)
	_text(1060, 648, "Time   %.1f ms" % (phase * duration * 1000.0), 12, muted)
	_text(418, 648, "32 ms Hann · %s · Drag to inspect · Sound 1×" % ResponseMap.CMAP_NAMES[cmap_index], 12, muted)
	_mission_card()

func _lab_explorer() -> void:
	_box(350, 165, 888, 289)
	_text(376, 200, "Explorer race   /   Square (Pin) vs Circle (Current)", 18, ink, true)
	_text(376, 224, "Both chambers race to 99% emptied · Faster chamber crosses Finish first · Same verified digest", 13, muted)
	var t_cur := float(current.t99_s) * 1000.0
	var t_ref := float(reference.t99_s) * 1000.0
	var t_now_ms := phase * duration * 1000.0
	var track_x := 468.0
	var track_w := 620.0
	# Shared start and Finish line — faster chamber reaches Finish first!
	draw_line(Vector2(track_x, 260), Vector2(track_x, 386), faint, 1.5)
	draw_line(Vector2(track_x + track_w, 260), Vector2(track_x + track_w, 386), accent, 2.0)
	_text(track_x + track_w - 42, 252, "Finish", 12, accent, true)
	# Square (Pinned) lane
	var ref_prog := clampf(t_now_ms / maxf(t_ref, 1e-3), 0.0, 1.0)
	var ref_now := track_x + track_w * ref_prog
	_text(376, 302, "Square", 15, muted, true)
	draw_line(Vector2(track_x, 297), Vector2(track_x + track_w, 297), faint, 2.0)
	draw_line(Vector2(track_x, 297), Vector2(ref_now, 297), muted, 4.5)
	draw_rect(Rect2(ref_now - 9, 288, 18, 18), muted, false, 2.5)
	_text(track_x + track_w + 16, 302, "%.1f ms" % t_ref, 14, muted)
	# Circle (Current) lane
	var cur_prog := clampf(t_now_ms / maxf(t_cur, 1e-3), 0.0, 1.0)
	var cur_now := track_x + track_w * cur_prog
	_text(376, 360, "Circle", 15, ink, true)
	draw_line(Vector2(track_x, 355), Vector2(track_x + track_w, 355), faint, 2.0)
	draw_line(Vector2(track_x, 355), Vector2(cur_now, 355), ink, 5.0)
	draw_circle(Vector2(cur_now, 355), 10.0, accent)
	_text(track_x + track_w + 16, 360, "%.1f ms" % t_cur, 14, ink, true)
	var gap := t_cur - t_ref
	var q_cur := float(current.trace[0][2]) * 1e6 if current.trace.size() > 0 else 0.0
	var q_ref := float(reference.trace[0][2]) * 1e6 if reference.trace.size() > 0 else 0.0
	var flow_ratio := q_cur / maxf(q_ref, 1e-9)
	var summary := (
		"Photo finish! Both clocks tied — look below at how much gas each chamber moved."
		if absf(gap) <= 1.0 and absf(flow_ratio - 1.0) >= 0.25 else
		("Clock tie within 1 ms." if absf(gap) <= 1.0 else
		("Circle finished %.1f ms earlier than Square." % absf(gap) if gap < 0.0 else
		"Square finished %.1f ms earlier than Circle." % absf(gap)))
	)
	_text(376, 428, summary, 15, accent if absf(gap) <= 1.0 else ink, true)

	# Bottom card: common-scale initial flow bars
	_box(350, 467, 888, 190)
	_text(376, 500, "Flow meter   /   Gas leaving at start (common scale)", 16, ink, true)
	var q_max := maxf(maxf(q_cur, q_ref), 1.0)
	var bar_w := 620.0
	_text(376, 548, "Square", 14, muted, true)
	draw_rect(Rect2(468, 533, bar_w * clampf(q_ref / q_max, 0.02, 1.0), 22), muted)
	_text(1104, 549, "%.1f mg/s" % q_ref, 14, muted)
	_text(376, 596, "Circle", 14, ink, true)
	draw_rect(Rect2(468, 581, bar_w * clampf(q_cur / q_max, 0.02, 1.0), 22), accent)
	_text(1104, 597, "%.1f mg/s" % q_cur, 14, ink, true)
	_text(376, 642, "Press D or Depth in the top bar for Lab traces or Research residuals & sample table.", 13, muted)
	_mission_card()

func _lab_research() -> void:
	_box(350, 165, 888, 178)
	_text(374, 196, "Research telemetry   /   continuum.rigid-isothermal-blowdown/v1", 16, ink, true)
	var cd_a := float(current.area_mm2) * float(current.cd)
	var ref_cd_a := float(reference.area_mm2) * float(reference.cd)
	var res_kg := float(current.get("mass_residual_kg", 0.0))
	var err_s := float(current.get("elapsed_error_estimate_s", 0.0))
	_text(374, 228, "Solver: adaptive 7/15 Gauss-Kronrod (DQK15, rtol = 1e-8)   ·   Mass residual: %s kg   ·   Err est: %s s" % [String.num_scientific(res_kg), String.num_scientific(err_s)], 13, muted)
	_text(374, 254, "Identifiable conductance Cd·A: %.4f mm² (Pin: %.4f mm²)   ·   Δt99: %+.4f ms   ·   Cursor: %.2f ms" % [cd_a, ref_cd_a, (float(current.t99_s) - float(reference.t99_s)) * 1000.0, phase * duration * 1000.0], 13, ink)
	_text(374, 280, "Current SHA-256:  %s" % str(current.record_sha256), 12, muted)
	_text(374, 302, "Pinned  SHA-256:  %s" % str(reference.record_sha256), 12, muted)
	_text(374, 326, "CLI replay:  %s" % _command(), 13, accent, true)
	_box(350, 355, 888, 302)
	_text(368, 383, "Navigable sample data table (%d rows · Arrow keys / Tab to inspect · Click row to scrub)" % current.trace.size(), 14, ink, true)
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
	return pow(lerpf(sqrt(left), sqrt(right), inverse_lerp(lo, hi, time)), 2)

func _plot(col: int, name: String, unit: String, scale: float, top: float, height: float) -> void:
	if current.trace.is_empty() or reference.trace.is_empty():
		return
	var peak := maxf(maxf(current.trace[0][col], reference.trace[0][col]), 1e-12)
	var readout := "After release"
	var t := duration * phase
	for i in range(1, current.trace.size()):
		var a: Array = current.trace[i - 1]
		var b: Array = current.trace[i]
		if t <= b[0]:
			readout = "≈ %.2f %s" % [_estimate(current, a, b, col, t) * scale, unit]
			break
	_text(1042, top - 9, readout, 13, muted)
	for i in 5:
		draw_line(Vector2(417 + 199 * i, top), Vector2(417 + 199 * i, top + height), faint)
	_line(417, top + height, 1213)
	_line(417, top, 1213)
	_text(365, top + 6, "%.1f" % (peak * scale) if col == 2 else "%.0f" % peak, 12, muted)
	_text(376, top + height, "0", 12, muted)
	_text(418, top - 9, name + "  (" + unit + ")", 13, muted)
	for row in [reference, current] if pick != pin else [current]:
		var pts := PackedVector2Array()
		var samples := PackedVector2Array()
		var previous: Array = []
		for p in row.trace:
			if col == 1 and not previous.is_empty():
				for k in range(1, 8):
					var when := lerpf(previous[0], p[0], k / 8.0)
					var value := _estimate(row, previous, p, col, when)
					pts.append(Vector2(417.0 + 796.0 * when / duration, top + height - height * value / peak))
			var dot := Vector2(417.0 + 796.0 * p[0] / duration, top + height - height * p[col] / peak)
			samples.append(dot)
			pts.append(dot)
			previous = p
		if pts.size() > 1:
			if is_same(row, current):
				var polygon := pts.duplicate()
				polygon.append(Vector2(417, top + height))
				draw_colored_polygon(polygon, Color(ink, 0.05))
				draw_polyline(pts, ink, 1.8, true)
				for point in samples:
					draw_circle(point, 2.3, ink, true, -1, true)
				var marker: float = 417 + 796 * row.t99_s / duration
				draw_line(Vector2(marker, top), Vector2(marker, top + height), Color(muted, 0.42), 1.1)
				draw_circle(Vector2(marker, top), 2.6, muted, true, -1, true)
			else:
				var line := Curve2D.new()
				line.bake_interval = 2
				for pt in pts:
					line.add_point(pt)
				var length := line.get_baked_length()
				for dx in range(0, ceili(length), 10):
					draw_line(line.sample_baked(dx), line.sample_baked(minf(dx + 5, length)), muted, 1.4, true)

func _mission_card() -> void:
	var goals := ["Try a mission or change any input to explore.", "Release 99% of excess gas in 78–80 ms.", "Same pressure. Time within 1 ms. Change initial flow by at least 25%.", "Change opening and Cd. Match pressure, time and initial flow."]
	var tips := ["Change only volume. Which reading stays put?", "Increase the tank volume first. Keep pressure fixed.", "Keep pressure fixed. Scale volume and opening together.", "Keep pressure fixed. Look at the product Cd × area."]
	var jokes := ["", "The committee regrets that you are on time.", "The stopwatch has requested legal representation.", "Both vents passed the identity check."]
	var detail := "Cycle challenges at left.   %d / 3 solved" % wins.size()
	if not reachable:
		detail = "No match on this grid. Repin for a starter or choose your own pin."
	elif mission:
		if mission == 1:
			var ms: float = current.t99_s * 1000
			detail = "Inside the target window." if _won() else ("%.3f ms early" % (78 - ms) if ms < 78 else "%.3f ms late" % (ms - 80))
		else:
			var cur_q := float(current.trace[0][2]) if current.trace.size() > 0 else 0.0
			var ref_q := float(reference.trace[0][2]) if reference.trace.size() > 0 else 0.0
			var flow_pct := 100.0 * (cur_q / maxf(ref_q, 1e-18) - 1.0)
			detail = "Gap %+.3f ms     Flow %+.1f%%     Pressure %+.0f Pa" % [(current.t99_s - reference.t99_s) * 1000, flow_pct, current.overpressure_pa - reference.overpressure_pa]
		if scored and _won():
			detail = "Solved.  " + (jokes[mission] if humor else "All target conditions met.")
		elif scored:
			detail = "Retry.  " + detail
	_text(566, 697, goals[mission], 15, ink, true)
	_text(566, 721, tips[mission] if hint else detail, 14, muted)

func _flight() -> void:
	var flight: Dictionary = current.fictional_orbit.assisted[mass] if assisted else current.fictional_orbit.cases[mass]
	var q: float = flight.q
	_box(350, 165, 888, 565)
	var sky := Rect2(369, 186, 563, 520)
	draw_style_box(_style(Color("111117"), Color("111117"), 10), sky)
	for i in 202:
		var p := Vector2(380 + fposmod(i * 177.97 + sin(i * 24.2) * 69, 540), 196 + fposmod(i * 31.17 + cos(i * 9.1) * 63, 498))
		draw_circle(p, 0.3 + fposmod(i * 0.7, 0.82), Color(1, 1, 1, 0.22 + fposmod(i * 0.13, 0.53)))
	var center := Vector2(650, 443)
	for i in range(0, 360, 6):
		draw_arc(center, 146, deg_to_rad(i), deg_to_rad(i + 3), 5, Color("85858b"), 1, true)
	# Conic through a tangential launch point. Anomaly is a geometric coordinate.
	var pts := PackedVector2Array()
	var dist := 20.0
	var path_phase := 1.0
	for i in 1441:
		var a := TAU * i / 1440
		var denom := 1.0 + (q - 1.0) * cos(a)
		if denom <= 0:
			break
		dist = 20 * q / denom
		var pt := center + Vector2(cos(a), -sin(a)) * dist * 7.3
		if dist < 10 or not sky.grow(-5).has_point(pt):
			break
		pts.append(pt)
	if pts.size() > 1:
		draw_polyline(pts, Color("bfa680"), 1.6, true)
		path_phase = phase * (pts.size() - 1)
		var probe_i: int = clampi(int(path_phase), 0, pts.size() - 1)
		var probe := pts[probe_i]
		if path_phase >= 1:
			draw_polyline(pts.slice(0, probe_i + 1), Color("fff0c7"), 2.8, true)
		# KSP-style periapsis (Pe) and apoapsis (Ap) orbit markers for bound conics (q < 2.0)
		if q > 0.0 and q < 1.98:
			var r_pe_m: float = 20.0 if q >= 1.0 else (20.0 * q / maxf(2.0 - q, 0.05))
			var r_ap_m: float = (20.0 * q / maxf(2.0 - q, 0.05)) if q >= 1.0 else 20.0
			var pe_ang: float = 0.0 if q >= 1.0 else PI
			var ap_ang: float = PI if q >= 1.0 else 0.0
			var pe_pt := center + Vector2(cos(pe_ang), -sin(pe_ang)) * r_pe_m * 7.3
			var ap_pt := center + Vector2(cos(ap_ang), -sin(ap_ang)) * r_ap_m * 7.3
			if sky.grow(-16).has_point(pe_pt) and r_pe_m >= 10.0:
				draw_circle(pe_pt, 4.0, Color("6ec6ff"))
				var pe_lbl_x: float = clampf(pe_pt.x + 8.0, center.x + 80.0, sky.end.x - 68.0) if pe_pt.x >= center.x else clampf(pe_pt.x - 66.0, sky.position.x + 10.0, center.x - 144.0)
				_text(pe_lbl_x, pe_pt.y + 4.0, "Pe %.1fm" % r_pe_m, 11, Color("9ad8ff"), true)
			if sky.grow(-16).has_point(ap_pt) and r_ap_m >= 10.0 and absf(r_ap_m - r_pe_m) > 0.8:
				draw_circle(ap_pt, 4.0, Color("ff9e64"))
				var ap_lbl_x: float = (
					clampf(ap_pt.x + 8.0, center.x + 80.0, sky.end.x - 68.0)
					if ap_pt.x >= center.x
					else (ap_pt.x + 8.0 if ap_pt.x - 66.0 < sky.position.x + 10.0 else ap_pt.x - 66.0)
				)
				var ap_near_launch: bool = q < 1.0 and ap_pt.x >= center.x
				var ap_lbl_y: float = ap_pt.y - 14.0 if (ap_near_launch or (ap_pt.x < center.x and ap_pt.x - 66.0 < sky.position.x + 10.0)) else (ap_pt.y + 4.0)
				_text(ap_lbl_x, ap_lbl_y, "Ap %.1fm" % r_ap_m, 11, Color("ffc299"), true)
		# Velocity tangent vector arrow & launch recoil exhaust plume (persists at phase == 1.0 via backward difference)
		var vel_raw := (pts[probe_i + 1] - probe) if (probe_i + 1 < pts.size()) else ((probe - pts[probe_i - 1]) if probe_i > 0 else Vector2.ZERO)
		var vel_dir := vel_raw.normalized()
		if vel_dir.length_squared() > 0.5:
			var tip := probe + vel_dir * 26.0
			draw_line(probe, tip, Color("86efac"), 2.0, true)
			var perp := Vector2(-vel_dir.y, vel_dir.x)
			draw_polyline(PackedVector2Array([tip - vel_dir * 6.0 + perp * 3.5, tip, tip - vel_dir * 6.0 - perp * 3.5]), Color("86efac"), 1.8, true)
			if scored and phase < 0.14 and not reduced_motion:
				var plume_fade: float = clampf(1.0 - phase / 0.14, 0.0, 1.0)
				for pk in 3:
					var p_off: float = 10.0 + float(pk) * 9.0 + phase * 85.0
					draw_circle(probe - vel_dir * p_off, 3.0 + float(pk) * 2.2, Color(Color("9ad98c"), 0.55 * plume_fade))
		draw_circle(probe, 9, Color(1, 0.77, 0.45, 0.35))
		draw_circle(probe, 4.5, Color("ffdc96"))
	draw_texture_rect(body, Rect2(center - Vector2(74, 74), Vector2(148, 148)), false)
	_text(392, 221, "Silt   /   Seed courier", 17, Color.WHITE, true)
	var orb_ecc: float = absf(q - 1.0)
	_text(392, 661, "Eccentricity e = %.3f   ·   %s" % [orb_ecc, "Hyperbolic escape" if q >= 2.0 else ("Near-circular ring" if orb_ecc <= 0.10 else "Keplerian ellipse")], 12, Color("d8e6f5"))
	_text(392, 681, "Orbit guide · 20 m radius      Pe/Ap markers     /     View cropped", 13, Color("c4c4ca"))
	_text(959, 216, "Hold the ring", 21, ink, true)
	_text(959, 247, "Match circular speed squared", 14, muted)
	_text(959, 267, "within 10% on a fictional moon.", 14, muted)
	var info := [
		["Vent impulse", "%.2f µN·s" % (current.impulse_ns * 1e6)],
		["Speed", "%.2f mm/s" % (flight.speed_m_s * 1000.0)],
		["Circular", "%.2f mm/s" % (flight.circular_m_s * 1000.0)],
		["Escape", "%.2f mm/s" % (flight.escape_m_s * 1000.0)],
		["Speed² ratio", "%.3f" % q]
	]
	for i in info.size():
		_line(960, 296 + i * 42, 1217)
		_text(960, 323 + i * 42, info[i][0], 14, muted)
		_text(1081, 323 + i * 42, info[i][1], 15, ink, true)
	_text(959, 529, "Courier mass", 14, muted)
	_text(1073, 575, "%d g" % flight.mass_g, 18, ink, true)
	var states := {"escape": "Escape", "bound": "Elliptic orbit", "contact": "Surface contact", "ring": "Ring achieved"}
	var quips := {"escape": "Delivery address no longer local.", "bound": "Scenic route approved.", "contact": "The moon has signed for it.", "ring": "Parcel filed under satellite."}
	_text(959, 626, states[flight.state] if scored else "Ready", 19, ink, true)
	_text(959, 651, quips[flight.state] if humor and scored else ("Kick = impulse / mass + assist" if assisted else "Kick = impulse / courier mass"), 14, muted)
	_text(959, 682, "Equivalent kick in vacuum.", 13, muted)
	_text(959, 701, "Any audio is from the lab run.", 13, muted)

func _dock() -> void:
	var obs: Dictionary = data.dock[dock_key]
	var steps := ["predict", "inspect", "explain", "vary", "transfer", "review"]
	_text(62, 155, "Pier 9", 32, ink, true)
	_text(62, 188, "A missing docking signal", 16, muted)
	for i in 6:
		var selected: bool = steps[i] == obs.stage
		_text(67, 270 + 48 * i, "0%d     %s" % [i + 1, steps[i].capitalize()], 17, ink if selected else muted, selected)
		if selected:
			draw_circle(Vector2(49, 264 + i * 48), 4, accent)
	_text(66, 604, "Light signal only", 15, ink, true)
	_text(66, 629, "No microphone or audio.", 14, muted)
	_box(331, 115, 895, 612)
	var lines := str(obs.text).split("\n")
	var row_i := 0
	for i in lines.size():
		var final: bool = i == lines.size() - 1
		var line_text := lines[i]
		if not humor and line_text.begins_with("The tug has"):
			if final:
				line_text = "Docking assessment complete. Compare the recorded evidence above."
			else:
				continue
		_text(379, 168 + 26 * row_i, line_text, 19 if row_i == 0 else 16, ink if row_i == 0 or final else muted, row_i == 0 or final)
		row_i += 1
	_text(380, 608, "Evidence    " + obs.evidence_sha256, 13, muted)

func _analysis() -> void:
	_text(67, 149, "Can the instruments agree and still mislead you?", 29, ink, true)
	_text(68, 183, "Infer the opening from three 99% release times. Test a fourth run against the prediction.", 17, muted)
	var sample: Dictionary = data.crossed[["control", "interaction", "confounded"][study]]
	_box(65, 217, 538, 370)
	_box(625, 217, 589, 370)
	_text(94, 261, "Intervention", 17, ink, true)
	_text(433, 261, "Time   /   ms", 15, muted)
	for i in 4:
		_line(93, 280 + 50 * i, 569)
		_text(94, 314 + 50 * i, ["Baseline", "Add 100 mL", "Add 1 mm²", "Both additions"][i], 16)
		_text(433, 314 + 50 * i, "%.5f" % (1000 * sample.time_s[i]) if i < 3 or revealed else "Held out", 16, ink, true)
	_text(94, 519, "Prediction    t₁₀ × t₀₁ / t₀₀", 16, muted)
	_text(433, 519, "%.5f" % (1000 * sample.prediction_s), 16, ink, true)
	_text(94, 556, "All readings are simulated.", 14, muted)
	_text(657, 261, "Fit assuming constant Cd", 19, ink, true)
	_text(657, 301, "%.1f mL      %.3f mm²      Cd %.3f" % sample.inferred_ml_mm2_cd, 21, ink, true)
	_text(657, 338, "Assumed timing scatter 0.1%, independent of other runs.", 14, muted)
	_text(657, 366, "Area uncertainty ≈ %.3f%%  (linearized, 1σ)" % (100 * sqrt(sample.log_covariance[1][1])), 15)
	_line(657, 391, 1185)
	if revealed:
		_text(657, 427, "Log interaction    %+.6f" % sample.log_residual, 18, ink, true)
		_text(657, 464, ["Timing agrees. The true area was 1 mm².", "The fourth run alone used Cd 0.72.", "Timing agrees. The true area was 1 mm²."][study], 16)
		_text(657, 495, ["All runs used Cd 0.80.", "A common coefficient misses the fourth reading.", "Both wider openings used Cd 0.72. The fit is biased."][study], 16)
		_text(657, 547, "An independent area measurement tests the assumption.", 15, muted)
	else:
		_text(657, 438, "Would an exact prediction prove the geometry?", 17, ink, true)
		_text(657, 475, "Try all three coefficient scenarios.", 16, muted)
	_text(734, 662, "Batch check    %d model runs" % int(data.audit.count), 15, ink, true)
	_text(734, 687, "Largest 99% clock error   " + String.num_scientific(data.audit.max_abs.t99_s) + " s", 14, muted)

func _relay() -> void:
	_text(68, 152, "The silent relay", 32, ink, true)
	_text(68, 191, "A fictional rule system without space, gas, time or a listener. Match a relation using only five symbols.", 17, muted)
	_box(65, 237, 704, 356)
	_box(795, 237, 420, 356)
	for i in 3:
		var origin := Vector2(196 + 200 * i, 363)
		for j in 5:
			var p := origin + Vector2.UP.rotated(j * TAU / 5) * 62
			draw_circle(p, 10, ink if j == pattern[i] else faint, true, -1, true)
		_text(origin.x - 10, origin.y + 11, str(pattern[i]), 30, ink, true)
	var one: int = (pattern[0] + pattern[1]) % 5
	var two: int = (pattern[1] + pattern[2]) % 5
	var won := one == 4 and two == 2
	_text(827, 291, "Match both sums", 21, ink, true)
	_text(827, 330, "Each symbol wraps after 4.", 15, muted)
	_text(827, 378, "First + second   mod 5      %d / 4" % one, 17)
	_text(827, 419, "Second + third   mod 5    %d / 2" % two, 17)
	_line(827, 452, 1181)
	_text(827, 495, "Match" if won else "Unmatched", 18, ink, true)
	_text(827, 532, "Existence acknowledged." if humor and won else "How many solutions are there?", 15, muted)
	_text(67, 663, "The display is a diagram. No source has emitted sound.", 16, muted)
	_text(67, 691, "The three controls act on values in ℤ / 5ℤ.", 15, muted)

func _capture(name: String) -> void:
	await get_tree().process_frame
	if DisplayServer.get_name() != "headless" and OS.has_environment("LAB_SCREEN_DIR"):
		var dest := OS.get_environment("LAB_SCREEN_DIR").path_join(name + ".png")
		if Library.export_allowed(dest, "png"):
			await RenderingServer.frame_post_draw
			var tex := get_viewport().get_texture()
			var img: Image = tex.get_image() if tex != null else null
			if img != null:
				img.save_png(dest)

func _expect(cond: bool, msg: String) -> void:
	if not cond:
		push_error("SMOKE FAIL: " + msg)
		smoke_ok = false

func _smoke() -> void:
	smoke_ok = true
	_expect(_csv().split("\n").size() == current.trace.size() + 2, "CSV row count mismatch")
	for row in data.runs:
		for j in range(1, row.trace.size()):
			if row.trace[j][0] >= row.t99_s:
				var value := _estimate(row, row.trace[j - 1], row.trace[j], 1, row.t99_s)
				_expect(absf(value - row.overpressure_pa * 0.01) < 0.00001, "t99 interpolation drift")
				break
	_expect(not Library.export_allowed("res://bench.json", "csv"), "res:// export must be blocked")
	_expect(not Library.export_allowed("/tmp/../escape.csv", "csv"), "traversal export must be blocked")
	# Exercise Settings drawer cleanly (humor default ON, theme/colormap/reduced motion toggles).
	_expect(humor and not settings_open and not settings_panel.visible, "initial settings defaults")
	_toggle_settings()
	_expect(settings_open and settings_panel.visible, "settings drawer opens")
	_jokes()
	_expect(not humor, "humor toggles off in settings")
	_jokes()
	_expect(humor, "humor toggles back on in settings")
	_cmap_next()
	_expect(cmap_index == 1, "colormap advances to Viridis")
	_cmap_next()
	_cmap_next()
	_expect(cmap_index == 0, "colormap wraps back to Cividis")
	_motion_toggle()
	_expect(reduced_motion, "reduced motion toggles on")
	_motion_toggle()
	_expect(not reduced_motion, "reduced motion toggles off")
	_text_scale_toggle()
	_expect(large_text, "large text toggles on")
	_text_scale_toggle()
	_expect(not large_text, "large text toggles off")
	scheme = 3
	_palette()
	_expect(paper == Color("000000") and ink == Color("ffffff"), "high contrast theme applies WCAG AAA palette")
	scheme = 0
	_palette()
	_close_settings()
	_expect(not settings_open and not settings_panel.visible, "settings drawer closes")
	var start: String = current.record_sha256
	_pin()
	_mission()
	_expect(reachable and not _won(), "mission 1 initial state")
	_adjust(4, 0)
	_expect(_won(), "mission 1 solved")
	_hint()
	_play()
	_expect(not hint and wins.has(1), "mission 1 play clears hint and records win")
	_adjust(5, 1)
	_mission()
	_expect(_won(), "mission 2 solved")
	_audio()
	_pair()
	_expect(pair_delay > 0, "A/B pair delay positive")
	_process(2)
	_expect(pair_delay <= 0, "A/B pair delay completes")
	_play()
	_expect(speaker.stream.get_length() > 0, "speaker audio stream populated")
	_process(3)
	_expect(not running and phase == 1, "playback completes at phase 1")
	_audio()
	# Verify Explorer <-> Lab <-> Research depth invariance, sample table, worksheet export, and Settings drawer.
	var inv_sha: String = current.record_sha256
	var inv_phase := phase
	_depth_next() # Lab -> Research
	await get_tree().process_frame
	_expect(depth_mode == 2 and current.record_sha256 == inv_sha and phase == inv_phase, "research depth preserves digest and phase")
	_expect(sample_table.get_item_count() == current.trace.size(), "navigable sample table matches trace rows")
	if sample_table.get_item_count() > 2:
		_table_select(2)
	var ws_parsed: Variant = JSON.parse_string(_worksheet_json())
	_expect(ws_parsed is Dictionary and ws_parsed.get("schema", "") == "fart.worksheet/v1", "worksheet export valid JSON")
	_depth_next() # Research -> Explorer
	await get_tree().process_frame
	_expect(depth_mode == 0 and current.record_sha256 == inv_sha, "explorer depth preserves digest")
	_depth_next() # Explorer -> Lab
	await get_tree().process_frame
	_expect(depth_mode == 1 and current.record_sha256 == inv_sha, "lab depth roundtrip preserves digest")
	_toggle_settings()
	_expect(settings_open and settings_panel.visible, "settings drawer opens")
	_cmap_next()
	_motion_toggle()
	_motion_toggle()
	_cmap_next()
	_cmap_next()
	_close_settings()
	_expect(not settings_open and not settings_panel.visible, "settings drawer closes cleanly")
	_restore()
	_expect(current.record_sha256 == start, "restore returns to start digest")
	_set_run([0, 6, 3, 1])
	_pin()
	_expect(not reachable and controls.hint.text == "Repin", "unreachable pin shows Repin")
	var before_repin: String = current.record_sha256
	_hint()
	_expect(reachable and pin == DEFAULT and current.record_sha256 == before_repin, "Repin keeps current run")
	_mission()
	_expect(not reachable and pin == DEFAULT, "mission 3 unreachable from DEFAULT")
	_hint()
	_expect(reachable and current.record_sha256 == before_repin, "mission 3 Repin keeps current run")
	_set_run([2, 4, 0, 1])
	_expect(_won(), "mission 3 solved")
	_mission()
	_set_run(DEFAULT)
	_pin()
	_set_run([4, 3, 2, 1])
	scheme = 1
	_palette()
	await _capture("Lab")
	_map()
	_expect(response.select(response.pos(150, 1), data.axes, pick) == pick, "response map select roundtrip")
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
	_expect(data.dock[dock_key].stage == "review", "dock reaches review stage")
	await _capture("Review")
	_page(3)
	_study()
	_study()
	_reveal()
	await _capture("Inference")
	_page(4)
	for i in [0, 0, 1, 1]:
		_shift(i)
	await _capture("Relay")
	_restart()
	_expect(pattern == [0, 0, 0] and data.dock[dock_key].stage == "review", "relay restart isolated from dock")
	_shift(0)
	_page(2)
	_restart()
	_expect(pattern == [1, 0, 0] and dock_key.is_empty(), "dock restart isolated from relay")
	_page(7)
	_expect(designer.atlas.runs.size() == 972 and absf(designer.row.drive_hz - 106.935) < 0.001, "designer atlas baseline")
	designer.play()
	designer.tick(0.27)
	designer.active = false
	_sync()
	await _capture("Designer")
	designer.preset(1)
	await _capture("DesignerRobot")
	designer.preset(2)
	await _capture("DesignerAlien")
	designer.preset(0)
	designer.toggle_view()
	await _capture("Chamber")
	designer.toggle_view()
	designer.preset(3)
	designer.play()
	designer.tick(0.18)
	designer.active = false
	_sync()
	await _capture("Rocket")
	designer.preset(0)
	designer.compare()
	await _capture("Anatomy")
	designer.compare()
	designer.seek(0.15)
	designer.adjust(2, 6)
	designer.adjust(2, 1)
	designer.adjust(2, 4)
	_expect(designer.row.summit_goal, "designer summit goal reached")
	scheme = 1
	_palette()
	await _capture("Summit")
	for i in 4:
		designer.preset(i)
		_expect(designer.motion.size() > 0, "designer preset %d motion non-empty" % i)
	# Verify Gear Settings icon & Page 8: Multiverse Constants (Earth SI default), Playable Soundboard (Humor ON/OFF), and Native Enclosure.
	_expect(controls.settings.icon != null and controls.settings.text == "", "settings uses gear icon without top-row humor button")
	# Verify #110: 5 workspaces in fixed order, internal label renamed, Replays keeps nav visible, F6 matches visual order, Command Palette, Units & Presets invariance.
	_expect(enclosure.SUBTAB_LABELS == ["Constants", "Sounds", "Nozzle", "Enclosure"], "enclosure subtabs renamed without milestone 3.0 label")
	_expect(not settings_controls.has("set_worlds") and settings_controls.has("set_units") and settings_controls.has("set_preset"), "settings removes duplicate Worlds jump and includes units + presets")
	for wi in 5:
		_expect(controls["ws" + str(wi)].visible, "workspace ws%d visible on page %d" % [wi, page])
	_page(5)
	for wi in 5:
		_expect(controls["ws" + str(wi)].visible, "workspace ws%d stays visible on Replays page" % wi)
	var nav_order := []
	var cur_focus: Control = controls.ws0
	for _step in 12:
		nav_order.append(cur_focus)
		if cur_focus.focus_next.is_empty():
			break
		var next_node := cur_focus.get_node_or_null(cur_focus.focus_next)
		if next_node is Control and controls.values().has(next_node):
			cur_focus = next_node
		else:
			break
	_expect(nav_order.size() >= 8 and nav_order[0] == controls.ws0 and nav_order[4] == controls.ws4 and nav_order[7] == controls.settings, "Tab focus chain matches left-to-right visual header order")
	var f6_pages := []
	_activate_dest(DESTINATIONS[0])
	for _fi in DESTINATIONS.size():
		f6_pages.append(page)
		_f6_step(1)
	_expect(f6_pages == [1, 2, 4, 9, 0, 7, 8, 3, 6, 10, 5, 8], "F6 cycles workspaces/pages in exact left-to-right visual order")
	_expect(_active_dest_index() == 0, "F6 returns to starting destination after full visual cycle")
	_toggle_palette()
	_expect(palette_open and palette_panel.visible, "command palette opens")
	_rebuild_palette_items("nozzle")
	_expect(palette_filtered.size() >= 2, "command palette filters nozzle actions")
	_close_palette()
	_expect(not palette_open and not palette_panel.visible, "command palette closes")
	# Units & Presets invariance check: SI vs Imperial and User Presets never alter digest, CLI, CSV, or accessibility settings.
	_page(0)
	var si_sha: String = current.record_sha256
	var si_csv: String = _csv()
	var si_cmd: String = _command()
	_units_toggle()
	_expect(use_imperial and current.record_sha256 == si_sha and _csv() == si_csv and _command() == si_cmd, "imperial display toggle preserves digest, CSV samples, and SI CLI")
	_expect(_fmt_bench_value(0, 100.0).contains("fl oz") and _fmt_bench_value(3, 930.0).contains("psi"), "imperial display explicitly labels fl oz and psi")
	_units_toggle()
	_expect(not use_imperial, "imperial toggles back to SI")
	large_text = true
	reduced_motion = true
	_apply_preset(4) # propulsion: Lab & Bench -> Nozzle, Research depth, Humor off
	_expect(large_text and reduced_motion and current.record_sha256 == si_sha, "preset never overrides accessibility preferences or solver digest")
	_expect(depth_mode == 2 and not humor and page == 8 and enclosure.subtab == 2, "propulsion preset sets workspace, nozzle, research depth, and humor off")
	large_text = false
	reduced_motion = false
	humor = true
	depth_mode = 1
	user_preset = 0
	_page(8)
	await get_tree().process_frame
	_expect(enclosure.modes.size() == 7 and enclosure.worlds.size() == 7 and enclosure.universes.size() >= 8 and enclosure.soundboard_presets.size() == 6 and enclosure.voices.size() == 5 and enclosure.gases.size() == 5 and enclosure.escape_missions.size() == 5 and enclosure.what_if_missions.size() == 3 and enclosure.nozzles.size() == 8, "enclosure bundle loaded modes, worlds, universes, soundboard, voices, gases, missions, and nozzles")
	# Sub-tab 0: Multiverse Lab (defaults to Earth CODATA SI)
	_expect(str(enclosure.active_universe().get("universe", {}).get("id", "")) == "earth-standard", "multiverse defaults to earth-standard CODATA SI")
	_expect(bool(enclosure.active_universe().get("validity", {}).get("continuum_solver_valid", false)), "earth-standard universe continuum valid")
	enclosure.select_universe(4) # CERN LHC Cryo-He UHV
	await get_tree().process_frame
	_expect(not bool(enclosure.active_universe().get("validity", {}).get("continuum_solver_valid", true)), "cern lhc uhv withholds continuum blowdown")
	enclosure.select_universe(5) # Slow Light c (relativistic warning)
	await get_tree().process_frame
	_expect(str(enclosure.active_universe().get("dimensionless_groups", {}).get("relativistic_regime", "")) == "relativistic-correction-required", "gamow-low-c flags relativistic-correction-required")
	enclosure.select_universe(8) # c=200 causality violation
	await get_tree().process_frame
	_expect(str(enclosure.active_universe().get("dimensionless_groups", {}).get("relativistic_regime", "")) == "causality-violation", "c=200 flags causality-violation")
	enclosure.select_universe(11) # Quantum degenerate h
	await get_tree().process_frame
	_expect(not bool(enclosure.active_universe().get("validity", {}).get("continuum_solver_valid", true)), "quantum degeneracy withholds continuum blowdown")
	enclosure.select_universe(0) # Reset to Earth SI
	# Sub-tab 1: Playable real-physics soundboard + 5 planetary voices (Humor changes the caption; the schematic stays).
	enclosure.select_subtab(1)
	await get_tree().process_frame
	await _capture("SoundsValves")
	_expect(controls.enc_snd0.text.contains("Squeaker"), "humor on shows the squeaker bench name")
	_expect(controls.enc_snd_play.text == "Audition", "humor on auditions the same clip")
	_expect(controls.enc_snd_stage.visible and controls.enc_snd_stage.text == "Stage: Layered", "soundboard stage toggle defaults to layered")
	var humor_caption := str(enclosure.active_sound().get("fun_caption", "")).to_lower()
	_expect(not humor_caption.contains("cartoon") and not humor_caption.contains("pffft") and not humor_caption.contains("buddy"), "humor caption stays on the measurement")
	# Issue #143: Truthful replay clock & layered-vs-plain parity on quiet (stealth-poot), loud (rocket-pfft), and vacuum presets.
	enclosure.play_soundboard(5) # quiet preset (stealth-poot) while muted -> viewer-preview
	await get_tree().process_frame
	_expect(enclosure.replay_clock_mode() == "viewer-preview", "muted audition labels clock as viewer-preview, never live audio")
	var quiet_layered: Dictionary = enclosure.soundboard_parity_snapshot()
	enclosure.toggle_soundboard_stage() # Switch to plain schematic fallback
	await get_tree().process_frame
	var quiet_plain: Dictionary = enclosure.soundboard_parity_snapshot()
	_expect(quiet_layered == quiet_plain and controls.enc_snd_stage.text == "Stage: Plain", "layered vs plain stage keeps identical digest, peaks, numbers, and captions")
	_expect(not enclosure.toggle_stage_layer("nonexistent-layer"), "invalid stage layer name is rejected without mutating state")
	enclosure.toggle_soundboard_stage() # Restore layered stage
	enclosure.play_soundboard(4) # loud preset (rocket-pfft) creates decorative ghost from quiet preset
	await get_tree().process_frame
	_expect(not enclosure.prev_sound_peaks.is_empty(), "switching presets records previous peaks for restrained decorative ghost trace")
	# Reduced motion halts decorative animation and never slows an audio cursor.
	_motion_toggle()
	enclosure.play_active_sound()
	await get_tree().process_frame
	_expect(enclosure.replay_clock_mode() == "static-reduced-motion" and not enclosure.fun_anim_active, "reduced motion enforces static comparison without slowed cursor")
	_motion_toggle()
	# High Contrast (scheme == 3) enforces clean unshaded plain fallback automatically.
	var prev_scheme := scheme
	scheme = 3
	_palette()
	var hc_layers: Dictionary = enclosure.effective_stage_layers(self)
	_expect(bool(hc_layers.get("plain_fallback", false)) and not bool(hc_layers.get("layered", true)), "high contrast disables decorative shading layers")
	scheme = prev_scheme
	_palette()
	_audio() # Enable sound to verify real PCM16 soundboard stream synthesis
	enclosure.play_soundboard(1) # whoopee, the soft-membrane preset
	await get_tree().process_frame
	_expect(speaker.stream != null and speaker.stream.get_length() > 0.0, "soundboard decodes and loads real 48 kHz PCM16 clip")
	_expect(enclosure.replay_clock_mode() == "audio-est", "unmuted soundboard audition enters est. audio clock mode")
	enclosure.toggle_sound_bank() # Switch to 5 Planetary Voices
	await get_tree().process_frame
	await _capture("SoundsVoices")
	enclosure.play_soundboard(4) # Moon Vacuum (exact silence)
	await get_tree().process_frame
	_expect(bool(enclosure.active_sound().get("vacuum_silence", false)), "moon vacuum voice enforces exact digital silence")
	_expect(enclosure.replay_clock_mode() == "silent-vacuum" and not enclosure.fun_anim_active, "moon vacuum halts animation and reports silent-vacuum clock state")
	enclosure.toggle_sound_bank() # Switch to 5 Real-Gas Voices
	await get_tree().process_frame
	enclosure.play_soundboard(1) # Helium-4 voice
	await get_tree().process_frame
	_expect(str(enclosure.active_sound().get("id", "")) == "helium-he" and speaker.stream != null and speaker.stream.get_length() > 0.0, "5-gas bank plays real Helium-4 synthesis")
	enclosure.play_soundboard(4) # SF6 voice
	await get_tree().process_frame
	_expect(str(enclosure.active_sound().get("id", "")) == "sf6", "5-gas bank selects heavy SF6")
	enclosure.toggle_sound_bank() # Restore 6 Fun Presets
	_audio() # Restore sound off
	_jokes() # Flip Humor OFF via Settings toggle
	_expect(not humor and not controls.enc_snd0.text.contains("Squeaker") and not controls.enc_snd0.accessibility_name.contains("Squeaker"), "humor off switches soundboard titles and a11y labels to the scientific names")
	_expect(controls.enc_snd_play.text == "Synthesize", "humor off synthesizes the same clip")
	_jokes() # Restore Humor ON
	# Sub-tab 2: De Laval Aerospace Nozzle & Real-Gas Cutaway Lab
	enclosure.select_subtab(2)
	await get_tree().process_frame
	_expect(controls.enc_noz_live.visible, "Live 1.125x P0 button visible on Nozzle Cutaway view")
	enclosure.select_nozzle(1) # Standing normal shock inside bell
	await get_tree().process_frame
	_expect(str(enclosure.active_nozzle().get("regime", {}).get("id", "")) == "shock-inside-nozzle", "de laval shock-inside-bell solves normal shock regime")
	enclosure.compose_nozzle_status()
	_expect(enclosure.nozzle_status.contains("Not a second-law proof") and not enclosure.nozzle_status.contains("2nd Law") and not enclosure.nozzle_status.to_lower().contains("satisfied"), "nozzle plate reports the shock jump without claiming a second-law proof")
	await _capture("Nozzle")
	enclosure.select_nozzle(3) # Vacuum Methalox upper stage
	await get_tree().process_frame
	_expect(float(enclosure.active_nozzle().get("performance", {}).get("specific_impulse_s", 0.0)) > 350.0, "vacuum methalox Isp > 350 s")
	enclosure._on_sweep_slider(8.0) # Scrub P0/Pb sweep to underexpanded Prandtl-Meyer
	await get_tree().process_frame
	_expect(enclosure.sweep_active and str(enclosure.active_nozzle().get("regime", {}).get("id", "")) == "underexpanded-prandtl-meyer", "P0/Pb sweep slider reaches underexpanded Prandtl-Meyer")
	enclosure.select_nozzle_view(1) # Multi-Stage Ascent
	await get_tree().process_frame
	_expect(not controls.enc_noz_live.visible, "Live P0 button hidden on Multi-Stage Ascent view")
	_expect(bool(enclosure.active_launch().get("orbit", {}).get("orbit_achieved", false)), "multi-stage ascent vehicle achieves orbit")
	await _capture("Ascent")
	enclosure.select_nozzle_view(2) # Interplanetary Porkchop
	await get_tree().process_frame
	_expect(enclosure.active_transfer().get("porkchop", {}).get("cells", []).size() == 81, "interplanetary porkchop has 81 grid cells")
	await _capture("Porkchop")
	enclosure.select_nozzle_view(0)
	enclosure.select_nozzle(0)
	# Sub-tab 3: 3.0 Native Enclosure, No-Occurrence conformance, Chill comfort controls, and Off-Grid validation.
	enclosure.select_subtab(3)
	await get_tree().process_frame
	_expect(enclosure.active_frame().get("captions", []).size() > 0, "reference enclosure has source-linked captions")
	_expect(enclosure.active_frame().get("accessibility_tree", []).size() > 0, "reference enclosure exposes accessibility tree nodes")
	enclosure.select_mode(1) # Tiled Chamber
	await get_tree().process_frame
	_expect(bool(enclosure.active_frame().get("spatial_room_active", false)), "tiled chamber room active")
	enclosure.select_mode(2) # No-Occurrence Conformance
	await get_tree().process_frame
	_expect(not bool(enclosure.active_frame().get("spatial_room_active", true)) and not bool(enclosure.active_frame().get("audio_active", true)), "no-occurrence refuses room and audio fabrication")
	enclosure.select_mode(3) # Chill Mode
	enclosure.toggle_no_flashing()
	enclosure.toggle_no_flashing()
	enclosure.toggle_chill_mute()
	enclosure.toggle_chill_mute()
	enclosure.select_mode(4) # Broadcast staging
	await get_tree().process_frame
	var b_stg: Variant = enclosure.active_frame().get("staging", null)
	_expect(b_stg is Dictionary and not bool(b_stg.get("native_only_narrative_truth", true)), "broadcast staging preserves provenance without native-only truth")
	enclosure.run_offgrid_valid()
	_expect(not enclosure.worker_is_error, "valid off-grid request accepted")
	enclosure.run_offgrid_invalid()
	_expect(enclosure.worker_is_error and enclosure.worker_detail.contains("volume_ml"), "invalid off-grid request produces field explanation")
	# Verify #94: Live off-atlas solve on the Nozzle plate through the Rust solver binary.
	var rust_bin: String = enclosure._find_rust_binary()
	_expect(not rust_bin.is_empty(), "live Rust binary (`fart`) found for #94 off-atlas solve")
	if not rust_bin.is_empty():
		enclosure.select_subtab(2)
		enclosure.select_nozzle(1)
		await get_tree().process_frame
		var prebaked_sha: String = str(enclosure.active_nozzle().get("record_sha256", ""))
		var prebaked_mdot: float = enclosure._num(enclosure.active_nozzle().get("performance", {}), "mass_flow_kg_s", 0.0)
		var live_ok: bool = enclosure.run_live_nozzle_offatlas(1.125)
		await get_tree().process_frame
		_expect(live_ok and enclosure.live_nozzle_active, "live off-atlas nozzle solve succeeded through Rust core")
		var live_sha: String = str(enclosure.active_nozzle().get("record_sha256", ""))
		var live_mdot: float = enclosure._num(enclosure.active_nozzle().get("performance", {}), "mass_flow_kg_s", 0.0)
		_expect(live_sha.length() == 64 and live_sha != prebaked_sha, "live off-atlas nozzle solve produced distinct Rust digest")
		_expect(absf(live_mdot - prebaked_mdot) > 1e-6, "live off-atlas nozzle solve updated mass flow from Rust solver")
		_expect(enclosure.nozzle_scope_line().contains("simulation only"), "live nozzle plate keeps simulation-only scope line")
		enclosure.reset_live_nozzle()
		_expect(not enclosure.live_nozzle_active, "nozzle resets back to prebaked atlas cleanly")
	enclosure.select_subtab(0)
	await _capture("Enclosure")
	_page(9)
	await get_tree().process_frame
	missions_panel.select_escape(1) # Earth Methalox
	_expect(bool(missions_panel.active_escape().get("ascent_orbit_achieved", false)) and missions_panel.safe_cli().contains("--variant methalox"), "missions panel loads orbital Earth Methalox")
	await _capture("Missions")
	missions_panel.select_mode(1)
	missions_panel.select_what_if(1) # 15kt What-If
	_expect(missions_panel.safe_cli() == "fart mission run 15kt", "missions panel selects What-If 15kt")
	missions_panel.select_mode(0)
	_page(10)
	await get_tree().process_frame
	_expect(analyze_panel.sch_textures.size() == 2 and analyze_panel.sch_textures[0].get_width() > 0 and analyze_panel.array_texture != null and analyze_panel.array_texture.get_width() > 0, "analyze visuals decoded Schlieren and Mic Array PNG textures")
	analyze_panel.select_schlieren(1)
	await get_tree().process_frame
	_expect(analyze_panel.safe_cli().contains("--flux rusanov"), "analyze panel toggles Schlieren flux to Rusanov")
	analyze_panel.select_schlieren(0)
	await get_tree().process_frame
	await _capture("Schlieren")
	for atab in [1, 2, 3]:
		analyze_panel.select_tab(atab)
		await get_tree().process_frame
		_expect(analyze_panel.tab == atab and analyze_panel.safe_cli().begins_with("fart "), "analyze panel renders tab %d cleanly" % atab)
	analyze_panel.select_tab(0)
	_page(0)
	await get_tree().process_frame
	if not rust_bin.is_empty():
		var pre_sha: String = str(current.record_sha256)
		_trigger_live_bench()
		var live_waits := 0
		while live_bench_busy and live_waits < 400:
			await get_tree().process_frame
			live_waits += 1
		_expect(not live_bench_busy and live_bench_error.is_empty(), "async off-grid live bench thread finished cleanly")
		_expect(str(live_bench_eval.get("record_sha256", "")).length() == 64 and str(live_bench_eval.get("record_sha256", "")) != pre_sha, "async off-grid live bench produced distinct 64-hex Rust SHA-256")
	_page(5)
	_toggle_palette()
	_expect(palette_open and not library.is_processing_input(), "command palette disables Replays _input behind modal on Page 5")
	_expect(controls.ws0.focus_mode == Control.FOCUS_NONE and palette_search.focus_mode == Control.FOCUS_ALL, "command palette traps focus by disabling background focus")
	_close_palette()
	_expect(library.is_processing_input(), "closing command palette re-enables Replays _input on Page 5")
	_expect(controls.ws0.focus_mode == Control.FOCUS_ALL and palette_search.focus_mode == Control.FOCUS_NONE, "closing command palette restores background focus and disables hidden palette focus")
	_toggle_settings()
	_expect(settings_open and controls.ws0.focus_mode == Control.FOCUS_NONE and settings_controls.set_theme.focus_mode == Control.FOCUS_ALL, "settings drawer traps focus inside modal ring")
	_expect(settings_controls.set_close.focus_next == settings_controls.set_theme.get_path(), "settings focus ring wraps cleanly back to set_theme")
	_close_settings()
	_expect(not settings_open and controls.ws0.focus_mode == Control.FOCUS_ALL and settings_controls.set_theme.focus_mode == Control.FOCUS_NONE, "closing settings restores background focus")
	_expect(enclosure._is_valid_env_rust_bin("/abs/path/fart") == (OS.get_name() != "Windows"), "env binary path guard accepts valid non-Windows binary")
	_expect(enclosure._is_valid_env_rust_bin("C:/bin/fart.exe") == (OS.get_name() == "Windows"), "env binary path guard accepts valid Windows binary")
	_expect(not enclosure._is_valid_env_rust_bin("relative/fart") and not enclosure._is_valid_env_rust_bin("/tmp/../fart") and not enclosure._is_valid_env_rust_bin("/usr/bin/bash"), "env binary path guard rejects relative, traversal, and non-fart names")
	# Exhaustive #110 Desktop A11y Matrix across destinations, themes, depths, humor, and Imperial sample table.
	var a11y_checked := 0
	var collect_visible := func(node: Node, out_list: Array[Control], recurse: Callable) -> void:
		for ch in node.get_children():
			if ch is Control and ch.visible:
				if ch is Button or ch is HSlider or ch is ItemList or ch is LineEdit:
					out_list.append(ch)
				recurse.call(ch, out_list, recurse)
	for dest in DESTINATIONS:
		_activate_dest(dest)
		var sub_states: Array = [0, 1, 2] if (int(dest.page) == 8 and int(dest.enc_sub) == 0) else [int(dest.enc_sub)]
		for sub_s in sub_states:
			if sub_s >= 0:
				enclosure.select_subtab(sub_s)
			var inner_variants: Array = [0]
			if int(dest.page) == 8 and (sub_s == 1 or sub_s == 2):
				inner_variants = [0, 1, 2]
			elif int(dest.page) == 9:
				inner_variants = [0, 1]
			elif int(dest.page) == 10:
				inner_variants = [0, 1, 2, 3]
			for iv in inner_variants:
				if int(dest.page) == 8 and sub_s == 1:
					while enclosure.sound_bank != iv:
						enclosure.toggle_sound_bank()
				elif int(dest.page) == 8 and sub_s == 2:
					enclosure.select_nozzle_view(iv)
				elif int(dest.page) == 9:
					missions_panel.select_mode(iv)
				elif int(dest.page) == 10:
					analyze_panel.select_tab(iv)
				for dm in ([0, 1, 2] if int(dest.page) == 0 else [1]):
					depth_mode = dm
					_sync()
					var vis_ctrls: Array[Control] = []
					collect_visible.call(self, vis_ctrls, collect_visible)
					_expect(vis_ctrls.size() >= 8, "destination %s exposes visible navigation and page controls" % str(dest))
					for c in vis_ctrls:
						_expect(not c.accessibility_name.strip_edges().is_empty(), "visible control missing accessibility_name on %s (text='%s')" % [str(dest), str(c.get("text"))])
						a11y_checked += 1
			if int(dest.page) == 8 and sub_s == 1:
				while enclosure.sound_bank != 0:
					enclosure.toggle_sound_bank()
			elif int(dest.page) == 8 and sub_s == 2:
				enclosure.select_nozzle_view(0)
			elif int(dest.page) == 9:
				missions_panel.select_mode(0)
			elif int(dest.page) == 10:
				analyze_panel.select_tab(0)
	for th in THEMES.size():
		scheme = th
		_palette()
		for hm in [false, true]:
			humor = hm
			_sync()
			_expect(controls.settings.accessibility_name == "Settings" and palette_search.accessibility_name.length() > 0, "accessibility labels intact across theme %d humor %s" % [th, str(hm)])
	scheme = 0
	humor = true
	_palette()
	# Imperial sample table invariance check + live announcement quietness check.
	_page(0)
	depth_mode = 2
	_set_run(DEFAULT)
	var imp_sha: String = current.record_sha256
	var imp_csv: String = _csv()
	_units_toggle()
	_expect(use_imperial and current.record_sha256 == imp_sha and _csv() == imp_csv, "imperial toggle preserves digest and CSV while updating sample table")
	_expect(sample_table.get_item_count() > 0 and sample_table.get_item_text(0).contains("psi (g)"), "research sample table labels Imperial psi (g) units explicitly")
	_units_toggle()
	depth_mode = 1
	var seq_before_anim: int = announcement_seq
	running = true
	_process(0.1)
	_process(0.1)
	running = false
	_sync()
	_expect(announcement_seq == seq_before_anim, "animation frames never emit screen-reader announcements")
	_page(1)
	_expect(announcement_seq == seq_before_anim + 1, "committed page change emits exactly one announcement")
	print("A11y matrix passed: checked %d visible control states" % a11y_checked)
	await library._smoke()
	first.stream = null
	library.speaker.stream = null
	speaker.stream = null
	await get_tree().process_frame
	if smoke_ok:
		print("Desktop smoke passed")
	get_tree().quit(0 if smoke_ok else 9)

# A decorative moon texture. The radius guide and trajectory carry the data.
func _moon() -> ImageTexture:
	var tex := Image.create_empty(256, 256, false, Image.FORMAT_RGBA8)
	var noise := FastNoiseLite.new()
	noise.seed = 81
	noise.frequency = 0.037
	var sun := Vector3(-0.78, -0.48, 0.25).normalized()
	for j in 256:
		for i in 256:
			var xy := (Vector2(i, j) - Vector2(127.5, 127.5)) / 126
			if xy.length_squared() >= 1:
				continue
			var z := sqrt(1 - xy.length_squared())
			var surface := Vector3(xy.x, xy.y, z)
			var rock := noise.get_noise_3dv(surface * 128)
			var light := maxf(0.0, sun.dot(surface) + rock * 0.15)
			var color := Color("272834").lerp(Color("e7d9be"), sqrt(light) * (0.82 + 0.32 * rock))
			tex.set_pixel(i, j, color.lerp(Color("a5a4ae"), pow(1 - z, 6) * 0.52))
	return ImageTexture.create_from_image(tex)

func _scale_view() -> void:
	_text(65, 146, "The scale of the incident", 29, ink, true)
	_text(66, 183, "Logarithmic energy comparison   /   One division is a factor of 100 in joules.", 16, muted)
	_box(63, 217, 1151, 411)
	var energies: Dictionary = current.scale_j
	var ids := ["kick_4g", "escape_4g", "jet", "lift_1kg_1m", "moon_binding", "planet_binding"]
	var labels := ["4 g courier kick", "4 g escape from 20 m", "Modeled jet energy", "Raise 1 kg by 1 m", "Bind a uniform tiny moon", "Bind a uniform planet"]
	for tick in 23:
		var x := 353 + 31 * tick
		draw_line(Vector2(x, 247), Vector2(x, 573), faint)
		if tick % 2 == 0:
			_text(x - 10, 598, "1e%d" % (2 * tick - 10), 12, muted)
	for i in 6:
		var y := 278 + i * 53
		var value := maxf(float(energies[ids[i]]), 1e-30)
		var exponent := log(value) / log(10.0)
		var exp_i := floori(exponent)
		var mantissa := value / pow(10.0, float(exp_i))
		if mantissa >= 9.995:
			mantissa /= 10.0
			exp_i += 1
		var x := clampf(353.0 + (exponent + 10.0) * 15.5, 353.0, 1035.0)
		var tone := accent if i == 2 else ink
		_text(88, y, labels[i], 16, tone, i == 2)
		draw_line(Vector2(353, y - 6), Vector2(x, y - 6), tone, 1.5)
		draw_circle(Vector2(x, y - 6), 4, tone, true, -1, true)
		_text(1063, y, "%.2fe%d J" % [mantissa, exp_i], 15, tone, true)
	_text(67, 670, "A scale comparison only. Energy alone cannot predict damage or extinction.", 17, ink, true)
	_text(67, 704, "Courier values use the equivalent vent impulse without engine assist. Change the lab inputs to compare.", 15, muted)
	if humor:
		_text(67, 736, "The planetary emergency committee has returned to lunch.", 15, muted)
