extends RefCounted
## The instrument only displays Rust solutions. No scene node is a physics solver.
## Presentation only: a valve-bench section, a nozzle section, or the published comparison.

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
		s.controls["form" + str(i)].accessibility_name = "Valve preset: " + NAMES[i]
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
	s._btn("evidence", "Human data", Rect2(578, 103, 148, 42), compare)
	s.controls.evidence.add_theme_font_size_override("font_size", 14)
	s.controls.evidence.accessibility_name = "Toggle published human passage comparison"
	s._btn("designcopy", "Copy CLI", Rect2(738, 103, 118, 42), copy_run)
	s.controls.designcopy.add_theme_font_size_override("font_size", 14)
	s.controls.designcopy.accessibility_name = "Copy designer CLI command to clipboard"
	s._btn("pulse", "Pulse", Rect2(1106, 103, 130, 42), play)
	s.controls.pulse.accessibility_name = "Play or pause valve flap pulse motion"
	preset(0)
	return true

func preset(idx: int) -> void:
	who = clampi(idx, 0, NAMES.size() - 1)
	pick = PRESETS[who].duplicate()
	refresh()

func toggle_view() -> void:
	if host:
		host.queue_redraw()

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
	if s.controls.has("evidence"):
		s.controls.evidence.text = "Back to view" if evidence else "Human data"
		s.controls.evidence.accessibility_name = "Return to valve section view" if evidence else "Show published human passage comparison"
	if s.controls.has("pulse"):
		s.controls.pulse.accessibility_name = "Pause valve pulse motion" if active else "Play valve pulse motion"
	if s.controls.has("designcopy"):
		s.controls.designcopy.accessibility_name = "Copy designer CLI command to clipboard"

func _stage_title() -> String:
	if evidence:
		return "Published comparison"
	if who == 3:
		return "Nozzle section"
	return "Section A–A"

func draw(s) -> void:
	s.draw_line(Vector2(324, 78), Vector2(324, 750), s.faint)
	s._text(39, 131, "Valve bench", 24, s.ink, true)
	for i in 7:
		var y := 269 + i * 68
		var val: String = FORMATS[i] % row.inputs[i]
		s._text(42, y, LABELS[i], 15, s.muted)
		s._text(290 - s.bold.get_string_size(val, HORIZONTAL_ALIGNMENT_LEFT, -1, s._eff_px(16)).x, y, val, 16, s.ink, true)
	if s.humor:
		s._text(40, 746, "Peak %.0f µm. The name is a label." % row.peak_motion_um, 14, s.muted)
	else:
		s._text(40, 746, "Four operating points    ·    Ideal dry air", 14, s.muted)
	s._text(352, 135, _stage_title(), 26, s.ink, true)
	s._box(350, 163, 890, 296)
	if evidence:
		draw_reference(s)
	elif who == 3:
		draw_rocket_cutaway(s)
	else:
		draw_section(s)
	s._box(350, 472, 890, 179)
	s._text(378, 505, "Flap travel", 18, s.ink, true)
	var mode_kind: String = "FSI" if String(row.get("radiator", "")) == "valve.two-mass-fsi/v1" else "drive"
	s._text(520, 505, "x1    /    %.1f Hz %s" % [row.drive_hz, mode_kind], 14, s.accent)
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
	var valve_label: String = "Coupled FSI valve" if String(row.get("radiator", "")) == "valve.two-mass-fsi/v1" else "Driven RK4 valve"
	s._text(379, 634, "0 ms    /    Drag to inspect    /    Motion 1:30    /    Sound 1×    /    " + valve_label, 13, s.muted)
	s._text(1112, 634, "%.1f ms" % (float(row.samples) / 48.0), 13, s.muted)
	s._box(350, 663, 890, 86)
	s._text(378, 699, "Elevation check", 18, s.ink, true)
	s._text(580, 699, "8,849 m     /     104–108 ms     /     Lower mode 145–155 Hz", 15, s.ink)
	s._text(1120, 699, "Passed" if row.summit_goal else "Open", 15, s.ink, true)
	s._text(378, 729, "Uniform sphere binding energy is %.1f orders above jet energy." % row.energy_gap_decades, 14, s.muted)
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
	s.draw_colored_polygon(outer_plume, Color(s.accent, 0.22))
	var inner_plume := PackedVector2Array([
		Vector2(786, cy - 34),
		Vector2(786 + plume_len * 0.85, cy),
		Vector2(786, cy + 34),
	])
	s.draw_colored_polygon(inner_plume, Color(s.ink, 0.10))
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
		s.draw_colored_polygon(diamond, Color(s.paper, 0.82 - float(dk) * 0.16))
		diamond.append(diamond[0])
		s.draw_polyline(diamond, s.accent, 1.4, true)

	# Centerline & callouts
	s.draw_dashed_line(Vector2(388, cy), Vector2(914, cy), Color(s.muted, 0.55), 1.0, 6.0)
	s._text(476, cy - 4.0, "%d mL" % row.inputs[0], 17, s.ink, true)
	s._text(476, cy + 20.0, "+%d Pa" % row.inputs[2], 14, s.accent, true)
	s._text(376, 195, "Chamber", 13, s.muted)
	s._text(700, 195, "Diverging bell", 13, s.accent, true)
	s._text(376, 439, "Springs on x1 and x2. Shock diamonds are a schematic, not a measured field.", 12, s.muted)
	_draw_telemetry_column(s)

func draw_section(s) -> void:
	# Section through the rigid chamber, throat, and two spring-damper masses.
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

	# Open throat. No opaque fill: on a dark plate a panel rect reads as a plugged duct.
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

	# Keep the callouts left of the Bourdon dial. A large chamber lifts the dial into y=195.
	s._text(376, 182, NAMES[who], 13, s.ink, true)
	s._text(376, 200, "Rigid chamber", 13, s.muted)
	s._text(790, 182, "Exit slot", 13, s.muted)
	s.draw_line(Vector2(856, 200), Vector2(856, 266), s.muted)
	s.draw_polyline(PackedVector2Array([Vector2(851, 258), Vector2(856, 266), Vector2(861, 258)]), s.muted, 1.3)
	s.draw_line(Vector2(856, 350), Vector2(856, 404), s.muted)
	s.draw_polyline(PackedVector2Array([Vector2(851, 358), Vector2(856, 350), Vector2(861, 358)]), s.muted, 1.3)
	s._text(376, 439, "Travel exaggerated. Slot drawn at 5 mm. x1 and x2 are the RK4 displacements.", 12, s.muted)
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
