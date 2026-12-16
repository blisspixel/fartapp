extends RefCounted
## The instrument only displays Rust solutions. No scene node is a physics solver.
## Presentation only: switches between playful kid-friendly character views (when Humor
## is on for Human / Robot / Alien) and a precision scientific chamber / rocket engine
## cutaway (always used for Rocket, Chamber view, and when Humor is off in Settings).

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
var chamber_view := false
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
	var fa := FileAccess.open("res://designer.json", FileAccess.READ)
	if fa == null or fa.get_length() > 64 * 1024 * 1024:
		if fa != null:
			fa.close()
		push_error("Unreadable or oversized res://designer.json; rebuild with scripts/prepare_desktop.py")
		host.get_tree().quit(3)
		return false
	var raw_text: String = fa.get_as_text()
	fa.close()
	var parsed: Variant = JSON.parse_string(raw_text)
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
	s._btn("designview", "Chamber view", Rect2(578, 103, 138, 42), toggle_view)
	s.controls.designview.add_theme_font_size_override("font_size", 14)
	s.controls.designview.accessibility_name = "Toggle between funny character view and scientific chamber cutaway"
	s._btn("evidence", "Human data", Rect2(724, 103, 124, 42), compare)
	s.controls.evidence.add_theme_font_size_override("font_size", 14)
	s._btn("designcopy", "Copy CLI", Rect2(856, 103, 108, 42), copy_run)
	s.controls.designcopy.add_theme_font_size_override("font_size", 14)
	s._btn("pulse", "Pulse", Rect2(1106, 103, 130, 42), play)
	preset(0)
	return true

func preset(idx: int) -> void:
	who = clampi(idx, 0, NAMES.size() - 1)
	pick = PRESETS[who].duplicate()
	if who == 3:
		chamber_view = true
	else:
		chamber_view = false
	refresh()

func toggle_view() -> void:
	chamber_view = not chamber_view
	if evidence:
		evidence = false
	if host:
		host._sync()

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
	var peak_um: float = maxf(float(row.get("peak_motion_um", 0.0)), 1e-6)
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
	host._sync()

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
		var rm_scale: float = 0.55 if (host and host.reduced_motion) else 1.0
		elapsed += delta * rm_scale / 30.0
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

func sync_controls(s) -> void:
	if not s.controls.has("designview"):
		return
	s.controls.evidence.text = "Back to view" if evidence else "Human data"
	var show_character: bool = bool(s.humor) and not chamber_view and who != 3
	s.controls.designview.text = "Chamber view" if show_character else "Character view"
	s.controls.designview.accessibility_name = "Switch to scientific chamber cutaway" if show_character else "Switch to funny character view"

func _use_character_view(s) -> bool:
	return bool(s.humor) and not chamber_view and who != 3

func _stage_title(s) -> String:
	if evidence:
		return "Human evidence"
	if _use_character_view(s):
		if who == 0:
			return "Human buddy"
		if who == 1:
			return "Robot rear"
		return "Alien cheeks"
	if who == 3:
		return "Rocket chamber"
	return "Section A–A"

func draw(s) -> void:
	s.draw_line(Vector2(324, 78), Vector2(324, 750), s.faint)
	s._text(39, 131, "Butt designer" if s.humor else "Valve designer", 24, s.ink, true)
	for i in 7:
		var y := 269 + i * 68
		var val: String = FORMATS[i] % row.inputs[i]
		s._text(42, y, LABELS[i], 15, s.muted)
		s._text(290 - s.bold.get_string_size(val, HORIZONTAL_ALIGNMENT_LEFT, -1, s._eff_px(16)).x, y, val, 16, s.ink, true)
	s._text(40, 746, "Fictional profiles   /   Air model", 14, s.muted)
	s._text(352, 135, _stage_title(s), 26, s.ink, true)
	s._box(350, 163, 890, 296)
	if evidence:
		draw_reference(s)
	elif _use_character_view(s):
		draw_character(s)
	elif who == 3:
		draw_rocket_cutaway(s)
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

func _current_displacements() -> Vector2i:
	var a := 0
	var b := 0
	var frame_count := motion.size() / 4
	if frame_count > 0:
		var idx := clampi(roundi(elapsed * 4000.0), 0, frame_count - 1) * 4
		a = motion.decode_s16(idx)
		b = motion.decode_s16(idx + 2)
	return Vector2i(a, b)

func _draw_telemetry_column(s) -> void:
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

func _draw_spring(s, top_pt: Vector2, bot_pt: Vector2, coils: int, width: float, col: Color) -> void:
	var pts := PackedVector2Array()
	pts.append(top_pt)
	var segs: int = coils * 2 + 2
	for k in range(1, segs):
		var t: float = float(k) / float(segs)
		var base := top_pt.lerp(bot_pt, t)
		var side: float = 0.0 if (k == 1 or k == segs - 1) else (width if (k % 2 == 0) else -width)
		pts.append(base + Vector2(side, 0.0))
	pts.append(bot_pt)
	s.draw_polyline(pts, col, 1.7, true)

func _draw_pressure_dial(s, center: Vector2, pressure_pa: float, col: Color) -> void:
	s.draw_circle(center, 18.0, s.panel, true, -1, true)
	s.draw_arc(center, 18.0, 0.0, TAU, 32, s.ink, 1.6, true)
	s.draw_arc(center, 13.0, PI * 0.85, PI * 2.15, 20, s.muted, 1.2, true)
	var frac: float = clampf((pressure_pa - 350.0) / 2050.0, 0.0, 1.0)
	var ang: float = lerpf(PI * 0.85, PI * 2.15, frac)
	s.draw_line(center, center + Vector2(cos(ang), sin(ang)) * 12.5, col, 2.0, true)
	s.draw_circle(center, 2.6, s.ink, true, -1, true)

func _draw_toot_cloud(s, origin: Vector2, scale_v: float, u1: float, u2: float, prog: float, base_col: Color, hi_col: Color, label: String) -> void:
	# Comic flutter lines right beside the nozzle/cheeks
	var jitter: float = 0.0 if s.reduced_motion else (u1 * 5.0)
	for fk in 3:
		var rx: float = 10.0 + float(fk) * 11.0 + absf(jitter)
		s.draw_arc(origin + Vector2(rx * 0.4, 0.0), rx, -0.58, 0.58, 16, s.accent, 2.0 - float(fk) * 0.35, true)
	# Overlapping billowy cartoon puff clouds expanding to the right
	var drift: float = 0.0 if s.reduced_motion else (prog * 22.0)
	var puffs := [
		[Vector2(36.0 + drift * 0.4, -4.0 + u2 * 4.0), 17.0 * scale_v, 0.88],
		[Vector2(70.0 + drift * 0.7, -15.0 - u1 * 5.0), 23.0 * scale_v, 0.82],
		[Vector2(82.0 + drift * 0.8, 12.0 + u2 * 5.0), 21.0 * scale_v, 0.80],
		[Vector2(118.0 + drift, -2.0 + u1 * 4.0), 29.0 * scale_v, 0.76],
		[Vector2(158.0 + drift * 1.15, -14.0 - u2 * 4.0), 24.0 * scale_v, 0.64],
		[Vector2(162.0 + drift * 1.1, 16.0 + u1 * 3.0), 19.0 * scale_v, 0.58],
	]
	for p in puffs:
		var pt: Vector2 = origin + p[0]
		var r: float = clampf(float(p[1]), 10.0, 38.0)
		var al: float = float(p[2])
		s.draw_circle(pt, r, Color(base_col, al), true, -1, true)
		s.draw_circle(pt + Vector2(-r * 0.25, -r * 0.25), r * 0.42, Color(hi_col, al * 0.65), true, -1, true)
		s.draw_arc(pt, r, 0.0, TAU, 28, Color(s.ink, al * 0.55), 1.6, true)
	# Wavy cartoon stink-swirls floating up from the cloud
	for sw in 2:
		var sx: float = origin.x + 102.0 + float(sw) * 46.0
		var sy: float = origin.y - 34.0 - float(sw) * 8.0
		var wpts := PackedVector2Array()
		for k in 10:
			var t: float = float(k) / 9.0
			wpts.append(Vector2(sx + sin(t * TAU * 1.2 + float(sw)) * 6.0, sy - t * 28.0))
		s.draw_polyline(wpts, Color(base_col, 0.9), 2.0, true)
	# Comic-book starburst sound callout bubble above the cloud
	var b_center := Vector2(minf(origin.x + 148.0, 828.0), 218.0)
	var star := PackedVector2Array()
	for sp in 16:
		var ang: float = TAU * float(sp) / 16.0
		var rad_x: float = 64.0 if (sp % 2 == 0) else 50.0
		var rad_y: float = 24.0 if (sp % 2 == 0) else 17.0
		star.append(b_center + Vector2(cos(ang) * rad_x, sin(ang) * rad_y))
	s.draw_colored_polygon(star, Color("ffe066") if not s.dark else Color("f5b700"))
	star.append(star[0])
	s.draw_polyline(star, Color("1a1a19"), 2.0, true)
	var lbl_w: float = s.bold.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, s._eff_px(15)).x
	s._text(b_center.x - lbl_w * 0.5, b_center.y + 6.0, label, 15, Color("1a1a19"), true)

func _draw_heart(s, c: Vector2, sz: float, col: Color) -> void:
	s.draw_circle(c + Vector2(-sz * 0.45, -sz * 0.25), sz * 0.52, col, true, -1, true)
	s.draw_circle(c + Vector2(sz * 0.45, -sz * 0.25), sz * 0.52, col, true, -1, true)
	s.draw_colored_polygon(PackedVector2Array([
		c + Vector2(-sz * 0.92, -sz * 0.1),
		c + Vector2(sz * 0.92, -sz * 0.1),
		c + Vector2(0.0, sz * 1.05),
	]), col)

func draw_character(s) -> void:
	var disp := _current_displacements()
	var a: int = disp.x
	var b: int = disp.y
	var peak_um: float = maxf(float(row.get("peak_motion_um", 50.0)), 1.0)
	var u1: float = clampf(float(a) / peak_um, -1.0, 1.0)
	var u2: float = clampf(float(b) / peak_um, -1.0, 1.0)
	var prog: float = clampf(elapsed * 48000.0 / maxf(float(row.samples), 1.0), 0.0, 1.0)
	var vol_scale: float = clampf(pow(float(row.inputs[0]) / 200.0, 1.0 / 3.0), 0.80, 1.22)
	var p_scale: float = clampf(float(row.inputs[2]) / 930.0, 0.85, 1.35)
	var jx: float = 0.0 if s.reduced_motion else (u1 * 7.5)
	var jy: float = 0.0 if s.reduced_motion else (u2 * 5.5)

	# Playful studio stage backdrop & floor shadow
	var stage_bg := Rect2(368, 178, 548, 242)
	s.draw_style_box(s._style(s.paper, s.faint, 10, 1), stage_bg)
	for gx in 11:
		for gy in 5:
			s.draw_circle(Vector2(394 + gx * 48, 198 + gy * 46), 1.4, Color(s.faint, 0.7))
	# Ground floor line + flat soft ground shadow under sneakers
	s.draw_line(Vector2(386, 396), Vector2(898, 396), s.faint, 1.4)
	s.draw_line(Vector2(442, 396), Vector2(564, 396), Color(s.muted, 0.26), 6.0, true)

	var drive_hz: float = float(row.drive_hz)
	var shout: String = "SQUEEEAK!" if drive_hz > 140.0 else ("BRAAAAP!!" if drive_hz < 80.0 else "PFFFT!!")

	if who == 0:
		# HUMAN BUDDY: hilarious all-ages cartoon character in red-heart boxers leaning forward,
		# bracing on its knee and glancing back with huge googly eyes while cheeks flutter live with RK4!
		var skin := Color("f8c5a8") if not s.dark else Color("e8ad8d")
		var shirt := Color("2a9d8f")
		var boxer := Color("f8fafc")
		var heart_red := Color("ef4444")
		var shoe := Color("e63946")
		var hip := Vector2(552.0 + jx * 0.45, 314.0 + jy * 0.35)
		var cheek_r: float = 31.0 * vol_scale

		# Cartoon bent legs & chunky red-and-white sneakers planted on floor
		s.draw_line(Vector2(506, 344), Vector2(476, 366), skin, 11.0, true)
		s.draw_line(Vector2(476, 366), Vector2(472, 388), skin, 11.0, true)
		s.draw_line(Vector2(536, 346), Vector2(524, 388), skin, 11.0, true)
		for sx_v in [464.0, 516.0]:
			var sx: float = float(sx_v)
			s.draw_circle(Vector2(sx, 388.0), 10.5, shoe, true, -1, true)
			s.draw_rect(Rect2(sx - 18.0, 380.0, 22.0, 15.0), shoe)
			s.draw_circle(Vector2(sx - 16.0, 388.0), 7.5, Color.WHITE, true, -1, true)
			s.draw_line(Vector2(sx - 22.0, 395.0), Vector2(sx + 10.0, 395.0), Color.WHITE, 2.5, true)

		# Smooth rounded hoodie torso leaning forward (capsule + shoulder)
		s.draw_line(Vector2(472, 290), Vector2(536, 308), shirt, 48.0, true)
		s.draw_circle(Vector2(472, 290), 24.0, shirt, true, -1, true)
		s.draw_circle(Vector2(536, 308), 24.0, shirt, true, -1, true)
		s.draw_arc(Vector2(472, 290), 24.0, PI * 0.45, PI * 1.65, 24, s.ink, 2.2, true)
		s.draw_line(Vector2(478, 266), Vector2(540, 284), s.ink, 2.2, true)
		s.draw_line(Vector2(468, 314), Vector2(528, 332), s.ink, 2.2, true)

		# Cute cartoon arm reaching down to brace on knee!
		s.draw_line(Vector2(474, 294), Vector2(458, 332), shirt, 12.0, true)
		s.draw_line(Vector2(458, 332), Vector2(476, 358), skin, 9.0, true)
		s.draw_circle(Vector2(478, 360), 7.0, skin, true, -1, true)
		s.draw_arc(Vector2(478, 360), 7.0, 0.0, TAU, 16, s.ink, 1.6, true)

		# Iconic hilarious white cartoon boxer shorts with red hearts on two bouncy cheeks (LIVE RK4 x1/x2!)
		var top_cheek := hip + Vector2(18.0 + jx, -13.0 + jy * 0.65)
		var bot_cheek := hip + Vector2(16.0 - jx * 0.7, 15.0 - jy * 0.65)
		s.draw_circle(top_cheek, cheek_r, boxer, true, -1, true)
		s.draw_circle(bot_cheek, cheek_r, boxer, true, -1, true)
		s.draw_circle(hip + Vector2(-4.0, 2.0), cheek_r * 0.92, boxer, true, -1, true)
		# Red cartoon hearts printed on the boxer shorts!
		_draw_heart(s, top_cheek + Vector2(-4.0, -4.0), 6.2, heart_red)
		_draw_heart(s, bot_cheek + Vector2(2.0, 4.0), 6.0, heart_red)
		_draw_heart(s, hip + Vector2(-10.0, 4.0), 5.4, heart_red)
		# Striped elastic waistband
		s.draw_line(hip + Vector2(-24.0, -30.0), hip + Vector2(-28.0, 30.0), Color("3b82f6"), 7.0, true)
		s.draw_line(hip + Vector2(-24.0, -30.0), hip + Vector2(-28.0, 30.0), s.ink, 1.8, true)
		# Crisp cartoon cheek outlines + comic wiggle crease
		s.draw_arc(top_cheek, cheek_r, -PI * 0.68, PI * 0.42, 32, s.ink, 2.4, true)
		s.draw_arc(bot_cheek, cheek_r, -PI * 0.42, PI * 0.68, 32, s.ink, 2.4, true)
		s.draw_arc(hip + Vector2(34.0 + jx * 0.8, 1.0), 13.0, PI * 0.65, PI * 1.35, 16, s.ink, 2.2, true)

		# Expressive cartoon head peeking back over shoulder with HUGE googly eyes, button nose & blush!
		var head := Vector2(448.0 - jx * 0.25, 240.0)
		s.draw_circle(head + Vector2(-31.0, 3.0), 7.0, skin, true, -1, true)
		s.draw_arc(head + Vector2(-31.0, 3.0), 7.0, PI * 0.5, PI * 1.5, 12, s.ink, 1.8, true)
		s.draw_circle(head, 33.0, skin, true, -1, true)
		s.draw_arc(head, 33.0, 0.0, TAU, 36, s.ink, 2.3, true)
		# Spiky surprised hair tuft popping up with RK4 amplitude!
		var hair := PackedVector2Array([
			head + Vector2(-20, -24),
			head + Vector2(-15, -45 - absf(u1) * 5.0),
			head + Vector2(-4, -30),
			head + Vector2(5, -47 - absf(u2) * 5.0),
			head + Vector2(13, -28),
			head + Vector2(23, -39),
			head + Vector2(21, -22),
		])
		s.draw_colored_polygon(hair, Color("5c3d2e"))
		s.draw_polyline(hair, s.ink, 1.8, true)
		# Rosy embarrassed blush cheeks
		s.draw_circle(head + Vector2(-14, 10), 6.5, Color(Color("ff6b6b"), 0.58), true, -1, true)
		s.draw_circle(head + Vector2(18, 10), 6.5, Color(Color("ff6b6b"), 0.58), true, -1, true)
		# Huge wide googly eyes glancing backward straight at the puff cloud!
		for ex_v in [-5.0, 13.0]:
			var ex: float = float(ex_v)
			var ec: Vector2 = head + Vector2(ex, -4.0)
			s.draw_circle(ec, 10.5, Color.WHITE, true, -1, true)
			s.draw_arc(ec, 10.5, 0.0, TAU, 24, s.ink, 1.8, true)
			s.draw_circle(ec + Vector2(4.4, 0.5), 3.6, Color("1a1a19"), true, -1, true)
			s.draw_circle(ec + Vector2(5.4, -1.2), 1.4, Color.WHITE, true, -1, true)
		# Cute button nose + raised shocked eyebrows
		s.draw_arc(head + Vector2(6.0, 5.0), 4.0, -PI * 0.4, PI * 0.5, 10, s.ink, 1.7, true)
		s.draw_arc(head + Vector2(-5.0, -17.0), 8.0, PI * 1.1, PI * 1.85, 14, s.ink, 2.0, true)
		s.draw_arc(head + Vector2(13.0, -17.0), 8.0, PI * 1.15, PI * 1.9, 14, s.ink, 2.0, true)
		# Surprised "OOPS!" O-mouth + cartoon sweat drop
		s.draw_circle(head + Vector2(5.0, 17.0), 6.5, Color("1a1a19"), true, -1, true)
		s.draw_circle(head + Vector2(5.0, 18.0), 3.8, Color("e63946"), true, -1, true)
		s.draw_circle(head + Vector2(-23.0, -10.0), 4.4, Color("60a5fa"), true, -1, true)

		# Animated green comic toot cloud shooting out the back!
		_draw_toot_cloud(s, hip + Vector2(cheek_r + 22.0, 2.0), clampf(0.85 * vol_scale * p_scale, 0.75, 1.28), u1, u2, prog, Color("86efac"), Color("dcfce7"), shout)

	elif who == 1:
		# ROBOT REAR: hilarious retro tin-can bot with bolted rear exhaust flaps & sparking antenna!
		var steel := Color("94a3b8") if not s.dark else Color("64748b")
		var steel_hi := Color("cbd5e1") if not s.dark else Color("94a3b8")
		var body_rect := Rect2(468.0 + jx * 0.4, 266.0 + jy * 0.3, 128.0 * vol_scale, 94.0)
		# Spring-coil robot legs + magnetic boots
		_draw_spring(s, Vector2(492, 360), Vector2(492, 386), 3, 6.0, s.ink)
		_draw_spring(s, Vector2(552, 360), Vector2(552, 386), 3, 6.0, s.ink)
		s.draw_rect(Rect2(476, 384, 30, 12), Color("334155"))
		s.draw_rect(Rect2(536, 384, 30, 12), Color("334155"))
		# Bolted chassis with hazard stripe
		s.draw_style_box(s._style(steel, s.ink, 12, 2), body_rect)
		s.draw_rect(Rect2(body_rect.position.x + 8, body_rect.position.y + 8, body_rect.size.x - 16, 16), steel_hi)
		s.draw_rect(Rect2(body_rect.position.x + 6, body_rect.end.y - 20, body_rect.size.x - 12, 12), Color("facc15"))
		for rv in [Vector2(10, 10), Vector2(body_rect.size.x - 10, 10), Vector2(10, body_rect.size.y - 10), Vector2(body_rect.size.x - 10, body_rect.size.y - 10)]:
			s.draw_circle(body_rect.position + rv, 3.0, s.ink, true, -1, true)
		# Swivel CRT head looking back with blinking cyan eyes + sparking antenna
		var hrect := Rect2(436, 200, 66, 56)
		s.draw_style_box(s._style(steel, s.ink, 10, 2), hrect)
		s.draw_rect(Rect2(444, 210, 50, 34), Color("0f172a"))
		s.draw_circle(Vector2(460, 226), 6.0, Color("38bdf8"), true, -1, true)
		s.draw_circle(Vector2(480, 226), 6.0, Color("38bdf8"), true, -1, true)
		s.draw_line(Vector2(468, 200), Vector2(468, 184), s.ink, 2.5, true)
		s.draw_circle(Vector2(468, 182), 5.0, Color("f97316"), true, -1, true)
		# Hinged bronze rear exhaust flaps rattling LIVE with (u1, u2)
		var ex_x: float = body_rect.end.x
		var ex_y: float = body_rect.position.y + 46.0
		var flap_open: float = 14.0 + absf(u1) * 14.0
		s.draw_line(Vector2(ex_x, ex_y - 18.0), Vector2(ex_x + 24.0, ex_y - 18.0 - flap_open * 0.6), Color("f59e0b"), 5.0, true)
		s.draw_line(Vector2(ex_x, ex_y + 18.0), Vector2(ex_x + 24.0, ex_y + 18.0 + flap_open * 0.6), Color("f59e0b"), 5.0, true)
		_draw_toot_cloud(s, Vector2(ex_x + 26.0, ex_y), clampf(0.85 * vol_scale * p_scale, 0.75, 1.25), u1, u2, prog, Color("7dd3fc"), Color("e0f2fe"), "BEEP-PFFT!")

	else:
		# ALIEN CHEEKS: goofy lime-green 3-eyed space alien with wiggly antennae & cosmic bubbles!
		var alien := Color("84cc16")
		var spot := Color("a855f7")
		var hip := Vector2(544.0 + jx * 0.5, 318.0 + jy * 0.4)
		var r_ch: float = 34.0 * vol_scale
		# Little alien legs
		s.draw_line(Vector2(492, 344), Vector2(482, 390), alien, 10.0, true)
		s.draw_line(Vector2(528, 346), Vector2(528, 390), alien, 10.0, true)
		# Squishy spotted alien cheeks
		s.draw_circle(hip + Vector2(16.0 + jx, -14.0 + jy * 0.6), r_ch, alien, true, -1, true)
		s.draw_circle(hip + Vector2(14.0 - jx * 0.7, 15.0 - jy * 0.6), r_ch, alien, true, -1, true)
		s.draw_arc(hip + Vector2(16.0 + jx, -14.0 + jy * 0.6), r_ch, -PI * 0.65, PI * 0.45, 30, s.ink, 2.2, true)
		s.draw_arc(hip + Vector2(14.0 - jx * 0.7, 15.0 - jy * 0.6), r_ch, -PI * 0.45, PI * 0.65, 30, s.ink, 2.2, true)
		s.draw_circle(hip + Vector2(-10.0, -4.0), 34.0, alien, true, -1, true)
		for sp_off in [Vector2(-18, -10), Vector2(16, -22), Vector2(22, 16), Vector2(-6, 18)]:
			s.draw_circle(hip + sp_off, 5.5, spot, true, -1, true)
		# Bulbous alien head with 3 huge googly eyes & twin antennae!
		var head := Vector2(456.0, 240.0)
		s.draw_line(head + Vector2(-12, -28), head + Vector2(-24, -50), alien, 3.5, true)
		s.draw_line(head + Vector2(12, -28), head + Vector2(26, -50), alien, 3.5, true)
		s.draw_circle(head + Vector2(-24, -52), 6.0, Color("facc15"), true, -1, true)
		s.draw_circle(head + Vector2(26, -52), 6.0, Color("facc15"), true, -1, true)
		s.draw_circle(head, 32.0, alien, true, -1, true)
		s.draw_arc(head, 32.0, 0.0, TAU, 36, s.ink, 2.2, true)
		for e_pos_v in [Vector2(-12, -2), Vector2(4, -12), Vector2(16, -1)]:
			var e_pos: Vector2 = e_pos_v
			var ec: Vector2 = head + e_pos
			s.draw_circle(ec, 8.5, Color.WHITE, true, -1, true)
			s.draw_arc(ec, 8.5, 0.0, TAU, 20, s.ink, 1.6, true)
			s.draw_circle(ec + Vector2(3.2, 0.5), 3.2, Color("1a1a19"), true, -1, true)
		s.draw_circle(head + Vector2(4, 14), 6.0, Color("4c1d95"), true, -1, true)
		_draw_toot_cloud(s, hip + Vector2(r_ch + 20.0, 2.0), clampf(0.85 * vol_scale * p_scale, 0.75, 1.28), u1, u2, prog, Color("c084fc"), Color("f3e8ff"), "ZORP-BLOOP!")

	# Live physics readout badge inside stage bottom (kept well left of x = 933 divider)
	s._text(376, 439, "Fun view  /  Live RK4 flutter: x1 %+d µm · x2 %+d µm  (toggle Chamber view above)" % [a, b], 12, s.muted)
	_draw_telemetry_column(s)

func draw_rocket_cutaway(s) -> void:
	# Refined aerospace rocket engine & pressurized chamber cutaway with De Laval bell,
	# helical springs on x1/x2 flaps, pressure gauge dial, and Mach shock-diamond exhaust plume!
	var disp := _current_displacements()
	var a: int = disp.x
	var b: int = disp.y
	var peak_um: float = maxf(float(row.get("peak_motion_um", 50.0)), 1.0)
	var u1: float = clampf(float(a) / peak_um, -1.0, 1.0)
	var p_pa: float = float(row.inputs[2])
	var vol_ml: float = float(row.inputs[0])
	var r_ch: float = clampf(62.0 * pow(vol_ml / 200.0, 1.0 / 3.0), 46.0, 74.0)

	# Blueprint CAD dot grid
	for i in 25:
		for j in 10:
			s.draw_circle(Vector2(382 + 22 * i, 204 + 22 * j), 1.0, s.faint)

	# Pressurized dome + cylindrical combustion/gas chamber (x = 412..588)
	var cy: float = 308.0
	var dome_c := Vector2(468.0, cy)
	s.draw_circle(dome_c, r_ch + 8.0, s.soft, true, -1, true)
	s.draw_rect(Rect2(468.0, cy - r_ch - 8.0, 118.0, (r_ch + 8.0) * 2.0), s.soft)
	# Glowing pressurized gas interior
	var gas_tint := Color(s.accent, 0.14)
	s.draw_circle(dome_c, r_ch, s.panel, true, -1, true)
	s.draw_circle(dome_c, r_ch, gas_tint, true, -1, true)
	s.draw_rect(Rect2(468.0, cy - r_ch, 118.0, r_ch * 2.0), s.panel)
	s.draw_rect(Rect2(468.0, cy - r_ch, 118.0, r_ch * 2.0), gas_tint)
	# Outer & inner pressure vessel outlines
	s.draw_arc(dome_c, r_ch + 8.0, PI * 0.5, PI * 1.5, 32, s.ink, 2.0, true)
	s.draw_arc(dome_c, r_ch, PI * 0.5, PI * 1.5, 32, s.muted, 1.2, true)
	for side in [-1.0, 1.0]:
		s.draw_line(Vector2(468.0, cy + side * (r_ch + 8.0)), Vector2(586.0, cy + side * (r_ch + 8.0)), s.ink, 2.0, true)
		s.draw_line(Vector2(468.0, cy + side * r_ch), Vector2(586.0, cy + side * r_ch), s.muted, 1.2, true)
		# CAD wall cross-hatch
		for hk in 10:
			var hx: float = 474.0 + float(hk) * 11.0
			s.draw_line(Vector2(hx, cy + side * r_ch), Vector2(hx + 5.0, cy + side * (r_ch + 8.0)), s.muted, 1.0, true)

	# Analog Bourdon pressure gauge dial mounted on top of the pressure chamber (clear of top-left label)
	var dial_c := Vector2(552.0, cy - r_ch - 26.0)
	s.draw_line(Vector2(552.0, cy - r_ch - 8.0), dial_c + Vector2(0, 18.0), s.ink, 2.0, true)
	_draw_pressure_dial(s, dial_c, p_pa, s.accent)

	# Converging-diverging De Laval rocket bell contour (x = 586..788)
	var upper_bell := PackedVector2Array([
		Vector2(586, cy - r_ch),
		Vector2(624, cy - 26),
		Vector2(658, cy - 20),
		Vector2(704, cy - 22),
		Vector2(746, cy - 42),
		Vector2(786, cy - 68),
	])
	var lower_bell := PackedVector2Array([
		Vector2(586, cy + r_ch),
		Vector2(624, cy + 26),
		Vector2(658, cy + 20),
		Vector2(704, cy + 22),
		Vector2(746, cy + 42),
		Vector2(786, cy + 68),
	])
	var bell_poly := PackedVector2Array()
	for pt in upper_bell:
		bell_poly.append(pt)
	for ri in range(lower_bell.size() - 1, -1, -1):
		bell_poly.append(lower_bell[ri])
	s.draw_colored_polygon(bell_poly, s.panel)
	s.draw_polyline(upper_bell, s.ink, 2.4, true)
	s.draw_polyline(lower_bell, s.ink, 2.4, true)
	# Regenerative cooling-channel ribs along diverging bell
	for rib in 4:
		var t: float = 0.25 + float(rib) * 0.22
		var rx: float = lerpf(704.0, 780.0, t)
		var ry: float = lerpf(24.0, 65.0, t)
		s.draw_line(Vector2(rx, cy - ry - 5.0), Vector2(rx, cy - ry), s.muted, 2.0, true)
		s.draw_line(Vector2(rx, cy + ry), Vector2(rx, cy + ry + 5.0), s.muted, 2.0, true)

	# Two spring-mounted oscillating valve plates (x1, x2) inside the throat duct
	var gap: float = 7.0 + float(row.rest_gap_mm) * 32.0
	for i in 2:
		var vx: float = 656.0 + float(i) * 44.0
		var tip: float = gap + clampf(float(a if i == 0 else b) * 0.18, -5.0, 18.0)
		var col: Color = s.accent if i == 0 else s.ink
		for side in [-1.0, 1.0]:
			var vy: float = cy + side * tip
			var mount_y: float = cy + side * 66.0
			_draw_spring(s, Vector2(vx, mount_y), Vector2(vx, vy + side * 12.0), 4, 5.5, col)
			s.draw_rect(Rect2(vx - 11.0, vy if side > 0.0 else (vy - 12.0), 22.0, 12.0), Color(col, 0.25))
			s.draw_rect(Rect2(vx - 11.0, vy if side > 0.0 else (vy - 12.0), 22.0, 12.0), col, false, 1.8)
		s._text(vx - 10.0, cy - 78.0, "x%d" % (i + 1), 13, col, true)
		s._text(vx - 20.0, cy + 92.0, "%+d µm" % (a if i == 0 else b), 11, col)

	# Supersonic Mach shock-diamond exhaust plume pulsing live with (a, p_pa)!
	var plume_len: float = clampf(108.0 + (p_pa - 930.0) * 0.014 + u1 * 12.0, 82.0, 126.0)
	var outer_plume := PackedVector2Array([
		Vector2(786, cy - 60),
		Vector2(786 + plume_len, cy - 18),
		Vector2(786 + plume_len + 12.0, cy),
		Vector2(786 + plume_len, cy + 18),
		Vector2(786, cy + 60),
	])
	s.draw_colored_polygon(outer_plume, Color(Color("fb923c"), 0.28))
	var inner_plume := PackedVector2Array([
		Vector2(786, cy - 34),
		Vector2(786 + plume_len * 0.85, cy),
		Vector2(786, cy + 34),
	])
	s.draw_colored_polygon(inner_plume, Color(Color("fde047"), 0.42))
	# Three Mach shock diamonds along exhaust centerline
	for dk in 3:
		var dx: float = 804.0 + float(dk) * (plume_len * 0.27)
		var dw: float = maxf(18.0 - float(dk) * 4.0, 7.0)
		var dh: float = maxf(15.0 - float(dk) * 3.5, 5.0)
		var diamond := PackedVector2Array([
			Vector2(dx - dw * 0.7, cy),
			Vector2(dx, cy - dh),
			Vector2(dx + dw, cy),
			Vector2(dx, cy + dh),
		])
		s.draw_colored_polygon(diamond, Color(Color("ffffff"), 0.78 - float(dk) * 0.16))
		diamond.append(diamond[0])
		s.draw_polyline(diamond, s.accent, 1.4, true)

	# Centerline & callouts
	s.draw_dashed_line(Vector2(388, cy), Vector2(914, cy), Color(s.muted, 0.55), 1.0, 6.0)
	s._text(476, cy - 4.0, "%d mL" % row.inputs[0], 17, s.ink, true)
	s._text(476, cy + 20.0, "+%d Pa" % row.inputs[2], 14, s.accent, true)
	s._text(376, 195, "01  /  Chamber", 13, s.muted)
	s._text(746, 195, "De Laval Bell & Plume", 13, s.accent, true)
	s._text(376, 439, "Aerospace chamber cutaway   /   Helical spring flaps (x1, x2)   /   Mach diamond schematic", 12, s.muted)
	_draw_telemetry_column(s)

func draw_section(s) -> void:
	# Refined scientific engineering cutaway (Section A–A) with helical springs, viscous dashpots,
	# chamber pressure dial, contoured diffuser exit, and live streamlines driven by RK4 (x1, x2).
	for i in 25:
		for j in 10:
			s.draw_circle(Vector2(382 + 22 * i, 210 + 22 * j), 1, s.faint)
	var disp := _current_displacements()
	var a: int = disp.x
	var b: int = disp.y
	var center := Vector2(510, 308)
	var radius := 74.0 * pow(float(row.inputs[0]) / 200.0, 1.0 / 3.0)
	var cy: float = 308.0

	# Pressure vessel shell with subtle pressure tint & CAD hatch
	s.draw_circle(center, radius + 7.0, s.soft, true, -1, true)
	s.draw_circle(center, radius + 7.0, s.ink, false, 1.8, true)
	s.draw_circle(center, radius, s.panel, true, -1, true)
	s.draw_circle(center, radius, Color(s.accent, 0.08), true, -1, true)
	s.draw_circle(center, radius, s.muted, false, 1.1, true)

	# Analog Bourdon pressure dial on top of chamber
	var dial_c := Vector2(510.0, cy - radius - 26.0)
	s.draw_line(Vector2(510.0, cy - radius - 7.0), dial_c + Vector2(0.0, 18.0), s.ink, 1.8, true)
	_draw_pressure_dial(s, dial_c, float(row.inputs[2]), s.accent)

	# Contoured outlet duct + slight bell diffuser
	s.draw_rect(Rect2(552, 286, 268, 44), s.panel)
	for side in [-1.0, 1.0]:
		var y: float = cy + side * 22.0
		var join_x: float = 510.0 + sqrt(maxf(radius * radius - 484.0, 0.0))
		var wall := PackedVector2Array([
			Vector2(join_x, y),
			Vector2(798.0, y),
			Vector2(826.0, y + side * 12.0),
		])
		s.draw_polyline(wall, s.ink, 2.2, true)
		s.draw_line(Vector2(516.0 + radius, y + side * 6.0), Vector2(668.0, y + side * 6.0), s.muted, 1.0, true)
		for i in 9:
			s.draw_line(Vector2(604 + i * 7, y), Vector2(608 + i * 7, y + side * 6.0), s.muted)

	s.draw_dashed_line(Vector2(394, cy), Vector2(912, cy), s.muted, 1.0, 6.0)
	s._text(476, 300, "%d mL" % row.inputs[0], 17, s.ink, true)
	s._text(476, 330, "+%d Pa" % row.inputs[2], 14, s.accent, true)

	# Two coupled spring-damper valve masses (x1, x2) with real helical springs + dashpot stems!
	var gap: float = 8.0 + float(row.rest_gap_mm) * 44.0
	for i in 2:
		var x: float = 706.0 + 64.0 * float(i)
		var tip: float = gap + clampf(float(a if i == 0 else b) * 0.24, -8.0, 24.0)
		var col: Color = s.accent if i == 0 else s.ink
		for side in [-1.0, 1.0]:
			var y: float = cy + side * tip
			var base_y: float = cy + side * 78.0
			# Rigid housing anchor plate
			s.draw_rect(Rect2(x - 24.0, base_y - 3.0, 48.0, 6.0), col)
			# Helical coil spring (left stem) + viscous dashpot damper (right stem)
			_draw_spring(s, Vector2(x - 10.0, base_y), Vector2(x - 10.0, y + side * 16.0), 4, 5.0, col)
			s.draw_line(Vector2(x + 11.0, base_y), Vector2(x + 11.0, (base_y + y) * 0.5), s.muted, 1.4, true)
			s.draw_rect(Rect2(x + 6.0, (base_y + y) * 0.5 - 6.0, 10.0, 12.0), s.muted, false, 1.2)
			s.draw_line(Vector2(x + 11.0, (base_y + y) * 0.5), Vector2(x + 11.0, y + side * 16.0), col, 1.5, true)
			# Profiled oscillating valve mass block
			var poly := PackedVector2Array([
				Vector2(x - 19.0, y + side * 16.0),
				Vector2(x + 19.0, y + side * 16.0),
				Vector2(x + 14.0, y),
				Vector2(x - 14.0, y),
			])
			s.draw_colored_polygon(poly, Color(col, 0.20))
			poly.append(poly[0])
			s.draw_polyline(poly, col, 2.0, true)
			s.draw_circle(Vector2(x, y + side * 8.0), 3.2, col, true, -1, true)
		s._text(x - 20.0, 212, "m%d (x%d)" % [i + 1, i + 1], 13, col, true)
		s._text(x - 24.0, 419, "%+d µm" % (a if i == 0 else b), 13, col)

	# Live streamline exit arrows modulated by gap
	for i in 3:
		var y_off: float = float(i - 1) * 12.0
		var y_end: float = cy + y_off * 1.45
		var s_pts := PackedVector2Array([
			Vector2(822.0, cy + y_off * 0.7),
			Vector2(858.0, cy + y_off * 1.15),
			Vector2(898.0, y_end),
		])
		s.draw_polyline(s_pts, s.accent if i == 1 else s.muted, 1.6 if i == 1 else 1.2, true)
		s.draw_polyline(PackedVector2Array([Vector2(890.0, y_end - 4.0), Vector2(898.0, y_end), Vector2(890.0, y_end + 4.0)]), s.accent if i == 1 else s.muted, 1.4, true)

	s._text(376, 195, "01  /  Plenum", 13, s.muted)
	s._text(812, 195, "Exit Slot", 13, s.muted)
	s.draw_line(Vector2(856, 200), Vector2(856, 266), s.muted)
	s.draw_polyline(PackedVector2Array([Vector2(851, 258), Vector2(856, 266), Vector2(861, 258)]), s.muted, 1.3)
	s.draw_line(Vector2(856, 350), Vector2(856, 404), s.muted)
	s.draw_polyline(PackedVector2Array([Vector2(851, 358), Vector2(856, 350), Vector2(861, 358)]), s.muted, 1.3)
	s._text(376, 439, "Scientific cutaway   /   Helical springs + dashpots   /   Fixed 5 mm slot · travel exaggerated", 12, s.muted)
	_draw_telemetry_column(s)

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
