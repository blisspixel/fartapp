extends RefCounted
## The instrument only displays Rust solutions. No scene node is a physics solver.
const NAMES = ["Human", "Robot", "Alien", "Rocket"]
const PRESETS = [[1, 1, 0, 1, 1, 0, 0], [0, 0, 0, 0, 2, 1, 0], [2, 2, 0, 2, 0, 0, 1], [2, 2, 1, 1, 2, 0, 2]]
const LABELS = ["Chamber", "Opening", "Gauge pressure", "Mass per flap", "Spring 1", "Damping ratio", "Earth elevation"]
const FORMATS = ["%d mL", "%.2f mm²", "%d Pa", "%d mg", "%d N/m", "%.3f", "%d m"]
const GRAPH = Rect2(379, 522, 833, 84)
var host: Control
var sliders := []
var atlas: Dictionary
var pick: Array
var row: Dictionary
var motion := PackedByteArray()
var who := 0
var elapsed := 0.0
var active := false
var copied := false
var evidence := false
var filming := false
var frame := 0
var graph := PackedVector2Array()
var graph2 := PackedVector2Array()

func setup(s) -> bool:
	host = s
	if not FileAccess.file_exists("res://designer.json"):
		push_error("Missing res://designer.json; rebuild with scripts/prepare_desktop.py")
		host.get_tree().quit(3)
		return false
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string("res://designer.json"))
	if not (parsed is Dictionary) or not parsed.has("axes") or not parsed.has("runs"):
		push_error("Corrupt res://designer.json; rebuild with scripts/prepare_desktop.py")
		host.get_tree().quit(3)
		return false
	atlas = parsed
	for i in 4:
		s._btn("form" + str(i), NAMES[i], Rect2(39 + (i % 2) * 130, 156 + floorf(i / 2.0) * 43, 122, 36), preset.bind(i))
	for i in 7:
		var slider := HSlider.new()
		slider.position = Vector2(42, 277 + 68 * i)
		slider.size = Vector2(245, 28)
		slider.max_value = atlas.axes[i].size() - 1
		slider.step = 1
		slider.focus_mode = Control.FOCUS_ALL
		slider.value_changed.connect(adjust.bind(i))
		sliders.append(slider)
		s.add_child(slider)
	s._btn("evidence", "Human data", Rect2(633, 103, 166, 42), compare)
	s._btn("designcopy", "Copy CLI", Rect2(818, 103, 120, 42), copy_run)
	s._btn("pulse", "Pulse", Rect2(1106, 103, 130, 42), play)
	preset(0)
	return true

func preset(idx: int) -> void:
	who = idx
	pick = PRESETS[idx].duplicate()
	refresh()

func adjust(value: float, i: int) -> void:
	pick[i] = int(value)
	for p_i in PRESETS.size():
		if PRESETS[p_i] == pick:
			who = p_i
	refresh()

func refresh() -> void:
	active = false
	copied = false
	elapsed = 0.006
	var offset := 0
	for i in 7:
		offset = offset * atlas.axes[i].size() + int(pick[i])
		sliders[i].set_value_no_signal(pick[i])
		sliders[i].accessibility_name = LABELS[i] + " " + FORMATS[i] % atlas.axes[i][pick[i]]
		sliders[i].tooltip_text = sliders[i].accessibility_name
	row = atlas.runs[offset]
	motion = Marshalls.base64_to_raw(row.motion)
	graph.clear()
	graph2.clear()
	var peak_um := maxf(float(row.get("peak_motion_um", 0.0)), 1e-6)
	var frame_count := motion.size() / 4
	if frame_count > 0:
		for k in frame_count:
			var byte_i := k * 4
			var x := GRAPH.position.x + GRAPH.size.x * float(k) / float(maxi(frame_count - 1, 1))
			graph.append(Vector2(x, 564.0 - float(motion.decode_s16(byte_i)) * 38.0 / peak_um))
			graph2.append(Vector2(x, 564.0 - float(motion.decode_s16(byte_i + 2)) * 38.0 / peak_um))
	host.speaker.stop()
	if host.page == 7:
		host._sync()

func compare() -> void:
	evidence = not evidence
	host.controls.evidence.text = "Back to section" if evidence else "Human data"
	host.queue_redraw()

func copy_run() -> void:
	DisplayServer.clipboard_set(row.replay)
	copied = true
	host.queue_redraw()

func play() -> void:
	active = not active
	host.speaker.stop()
	if active:
		elapsed = 0.0
		if host.sound:
			var clip := AudioStreamWAV.new()
			clip.format = AudioStreamWAV.FORMAT_16_BITS
			clip.mix_rate = 48000
			clip.data = Marshalls.base64_to_raw(row.pcm)
			host.speaker.stream = clip
			host.speaker.play()
	host._sync()

func seek(fraction: float) -> void:
	active = false
	host.speaker.stop()
	elapsed = clampf(fraction, 0.0, 1.0) * float(row.samples) / 48000.0
	host._sync()

func tick(delta: float) -> void:
	if filming:
		frame += 1
		if frame == 19:
			play()
		if frame >= 48 + ceili(float(row.samples) * 1800.0 / 48000.0):
			host.get_tree().quit()
	if active:
		elapsed += delta / 30.0
		if elapsed >= float(row.samples) / 48000.0:
			seek(1.0)
		host.queue_redraw()

func film(args: PackedStringArray) -> void:
	var start := args.find("--film")
	if start < 0 or args.size() < start + 8 or not OS.has_feature("movie"):
		push_error("Use --write-movie FILE.avi --fixed-fps 60 -- --film and seven grid values")
		host.get_tree().quit(2)
		return
	for i in 7:
		var value := args[start + i + 1]
		if not value.is_valid_float() or not atlas.axes[i].has(value.to_float()):
			push_error("Film requires a solved grid point")
			host.get_tree().quit(2)
			return
		pick[i] = atlas.axes[i].find(value.to_float())
	for i in PRESETS.size():
		if PRESETS[i] == pick:
			who = i
	refresh()
	host.sound = true
	host._page(7)
	elapsed = 0.0
	filming = true

func draw(s) -> void:
	s.draw_line(Vector2(324, 78), Vector2(324, 750), s.faint)
	s._text(39, 131, "Butt designer" if s.humor else "Valve designer", 24, s.ink, true)
	for i in 7:
		var y := 269 + i * 68
		var val: String = FORMATS[i] % row.inputs[i]
		s._text(42, y, LABELS[i], 15, s.muted)
		s._text(290 - s.bold.get_string_size(val, HORIZONTAL_ALIGNMENT_LEFT, -1, 16).x, y, val, 16, s.ink, true)
	s._text(40, 746, "Fictional profiles   /   Air model", 14, s.muted)
	s._text(352, 135, "Human evidence" if evidence else "Section A–A", 28, s.ink, true)
	s._box(350, 163, 890, 296)
	if evidence:
		draw_reference(s)
	else:
		draw_section(s)
	s._box(350, 472, 890, 179)
	s._text(378, 505, "Flap travel", 18, s.ink, true)
	s._text(520, 505, "x1    /    %.1f Hz drive" % row.drive_hz, 14, s.accent)
	var tp_str := ""
	if row.has("intersample_true_peak_dbfs"):
		tp_str = "    /    4× TP %.1f dBFS" % float(row.intersample_true_peak_dbfs)
	s._text(695, 505, "x2    /    %.0f µm peak%s" % [row.peak_motion_um, tp_str], 14, s.muted)
	s._text(1110, 505, "%.2f ms" % (elapsed * 1000.0), 15, s.ink, true)
	s._line(379, 564, 1212)
	if graph2.size() > 1:
		s.draw_polyline(graph2, s.muted, 1.6, true)
	if graph.size() > 1:
		s.draw_polyline(graph, s.accent, 1.7, true)
	var tx: float = GRAPH.position.x + GRAPH.size.x * clampf(elapsed * 48000.0 / maxf(float(row.samples), 1.0), 0.0, 1.0)
	s.draw_line(Vector2(tx, 518), Vector2(tx, 610), s.ink, 1.4)
	s._text(379, 634, "0 ms    /    Drag to inspect    /    Motion 1:30    /    Sound 1×    /    Driven RK4 valve", 13, s.muted)
	s._text(1112, 634, "%.1f ms" % (float(row.samples) / 48.0), 13, s.muted)
	s._box(350, 663, 890, 86)
	s._text(378, 699, "Summit permit" if s.humor else "Altitude challenge", 18, s.ink, true)
	s._text(580, 699, "8,849 m     /     104–108 ms     /     Lower mode 145–155 Hz", 15, s.ink)
	s._text(1120, 699, "Passed" if row.summit_goal else "Open", 15, s.ink, true)
	s._text(378, 729, ("Planet remains available.   " if s.humor else "") + "Uniform sphere binding energy is %.1f orders above jet energy." % row.energy_gap_decades, 14, s.muted)
	s._text(40, 781, ("Copied    " if copied else "") + row.replay, 14, s.muted)
	s._text(875, 781, "Simulated   /   No biological calibration", 14, s.muted)

func draw_section(s) -> void:
	for i in 25:
		for j in 10:
			s.draw_circle(Vector2(382 + 22 * i, 210 + 22 * j), 1, s.faint)
	var a := 0
	var b := 0
	var frame_count := motion.size() / 4
	if frame_count > 0:
		var idx := clampi(roundi(elapsed * 4000.0), 0, frame_count - 1) * 4
		a = motion.decode_s16(idx)
		b = motion.decode_s16(idx + 2)
	var center := Vector2(520, 308)
	var radius := 78.0 * pow(float(row.inputs[0]) / 200.0, 1.0 / 3.0)
	s.draw_circle(center, radius + 6, s.soft)
	s.draw_circle(center, radius + 6, s.ink, false, 1.5, true)
	s.draw_circle(center, radius, s.panel)
	s.draw_circle(center, radius, s.muted, false, 1, true)
	s.draw_rect(Rect2(560, 286, 262, 44), s.panel)
	for side in [-1, 1]:
		var y: float = 308 + side * 22
		s.draw_line(Vector2(520 + sqrt(maxf(radius * radius - 484.0, 0.0)), y), Vector2(821, y), s.ink, 2, true)
		s.draw_line(Vector2(525 + radius, y + side * 6), Vector2(672, y + side * 6), s.muted, 1, true)
		for i in 9:
			s.draw_line(Vector2(613 + i * 7, y), Vector2(617 + i * 7, y + side * 6), s.muted)
	s.draw_dashed_line(Vector2(397, 308), Vector2(912, 308), s.muted, 1, 6)
	s._text(483, 300, "%d mL" % row.inputs[0], 17, s.ink, true)
	s._text(482, 333, "+%d Pa" % row.inputs[2], 14, s.muted)
	var gap: float = 8.0 + float(row.rest_gap_mm) * 44.0
	for i in 2:
		var x := 716 + 65 * i
		var tip: float = gap + clampf(float(a if i == 0 else b) * 0.24, -8.0, 25.0)
		var col: Color = s.accent if i == 0 else s.ink
		for side in [-1, 1]:
			var y: float = 308 + side * tip
			var poly := PackedVector2Array([Vector2(x - 25, 308 + side * 77), Vector2(x + 25, 308 + side * 77), Vector2(x + 15, y), Vector2(x - 15, y)])
			s.draw_colored_polygon(poly, Color(col, 0.13))
			poly.append(poly[0])
			s.draw_polyline(poly, col, 2, true)
			s.draw_circle(Vector2(x, y + side * 8), 4, col, true, -1, true)
			s.draw_rect(Rect2(x - 28, 308 + side * 80 - 4, 56, 8), col)
		s._text(x - 17, 209, "x%d" % (i + 1), 15, col, true)
		s._text(x - 27, 419, "%+d µm" % (a if i == 0 else b), 13, col)
	for i in 3:
		var y := 308 + (i - 1) * 12
		s.draw_line(Vector2(823, y), Vector2(894, y), s.muted, 1.3)
		s.draw_polyline(PackedVector2Array([Vector2(886, y - 4), Vector2(894, y), Vector2(886, y + 4)]), s.muted, 1.3)
	s._text(376, 195, "01    /    Chamber", 14, s.muted)
	s._text(815, 195, "Slot", 14, s.muted)
	s.draw_line(Vector2(858, 199), Vector2(858, 271), s.muted)
	s.draw_polyline(PackedVector2Array([Vector2(853, 263), Vector2(858, 271), Vector2(863, 263)]), s.muted, 1.3)
	s.draw_line(Vector2(858, 345), Vector2(858, 403), s.muted)
	s.draw_polyline(PackedVector2Array([Vector2(853, 353), Vector2(858, 345), Vector2(863, 353)]), s.muted, 1.3)
	s._text(376, 437, "Illustrative section   /   Fixed 5 mm slot width   /   Travel exaggerated", 13, s.muted)
	s.draw_line(Vector2(933, 182), Vector2(933, 438), s.faint)
	var mode_arr: Array = row.get("damped_modes_hz", row.modes_hz)
	var info := [
		["Rest gap", "%.3f mm" % row.rest_gap_mm],
		["Earth air", "%.2f kPa" % (float(row.ambient_pa) / 1000.0)],
		["Temperature", "%.2f K" % row.temperature_k],
		["99% out", "%.2f ms" % (float(row.t99_s) * 1000.0)],
		["Damped modes", "%.1f / %.1f Hz" % mode_arr],
		["Jet energy", "%.3f mJ" % (float(row.jet_energy_j) * 1000.0)]
	]
	for i in info.size():
		s._text(955, 205 + i * 44, info[i][0], 14, s.muted)
		s._text(1073, 205 + i * 44, info[i][1], 15, s.ink, true)

func draw_reference(s) -> void:
	s._text(376, 199, "Anatomical section", 18, s.ink, true)
	s._text(376, 221, "Simplified rings, not to scale", 13, s.muted)
	var center := Vector2(453, 317)
	s.draw_circle(center, 73, s.soft, true, -1, true)
	s.draw_circle(center, 73, s.muted, false, 1.5, true)
	s.draw_circle(center, 49, s.panel, true, -1, true)
	s.draw_circle(center, 39, Color(s.accent, 0.22), true, -1, true)
	s.draw_circle(center, 39, s.accent, false, 1.8, true)
	s.draw_circle(center, 16, s.panel, true, -1, true)
	for i in 24:
		var unit := Vector2.from_angle(i * TAU / 24.0)
		s.draw_line(center + 53 * unit, center + 68 * unit, s.muted, 1.0, true)
	for line in [[Vector2(501, 272), 265, "External   /   striated"], [Vector2(479, 307), 307, "Internal    /   smooth"], [center, 355, "Lumen"]]:
		s.draw_polyline(PackedVector2Array([line[0], Vector2(532, line[1]), Vector2(550, line[1])]), s.ink, 1.0, true)
		s._text(558, line[1] + 5, line[2], 14, s.ink)
	s._text(375, 421, "Lateral external length   /   MRI, 100 adults", 14, s.ink, true)
	s._text(375, 442, "Women 27.1 mm    ·    Men 28.6 mm    ·    Means", 13, s.muted)
	s.draw_line(Vector2(725, 182), Vector2(725, 442), s.faint)
	s._text(747, 199, "What actually leaves?", 18, s.ink, true)
	s._text(747, 222, "Equivalent excess at local ambient pressure", 14, s.muted)
	var ref: Dictionary = row.comparison
	for i in 2:
		var y := 253 + 52 * i
		var ml: float = row.ambient_equivalent_ml if i == 0 else ref.passage_mean_ml
		s._text(747, y, "Rigid air model" if i == 0 else "Collected passage mean", 14, s.ink)
		s._text(1078, y, "%.2f mL" % ml, 15, s.ink, true)
		s.draw_rect(Rect2(747, y + 9, 452, 6), s.soft)
		s.draw_rect(Rect2(747, y + 9, 452.0 * clampf(ml / 120.0, 0.0, 1.0), 6), s.accent if i == 0 else s.muted)
	s._text(747, 353, "87 passages from 16 adults    /    SEM 8.1 mL", 14, s.muted)
	s._text(747, 375, "Suarez et al., Gut 1998    /    Different collection conditions", 13, s.muted)
	s._text(747, 409, "A rigid chamber only empties its excess gas.", 15, s.ink, true)
	s._text(747, 433, "Neither flap represents a specific muscle.", 14, s.muted)
