extends Control
## Reduced analytical starting-jet / Gharib vortex-ring projection driven by
## the retained acoustic envelope and physical run scalars (not 3D CFD).

var trace_color := Color.WHITE
var highlight := Color.WHITE
var muted_color := Color("888888")
var phase := 0.61
var strength := 3
var envelope: Array = []
var exit_diameter_mm := 1.13
var stroke_ratio_l_d := 12.0
var ring_fraction := 0.33
var reynolds_d := 2500.0
var initial_mach := 0.12
var reduced_motion := false
var tilt := 0.0
var dragging := false
var font := ThemeDB.fallback_font

func _ready() -> void:
	clip_contents = true
	mouse_default_cursor_shape = Control.CURSOR_DRAG
	tooltip_text = "Drag to adjust viewing elevation of the reduced starting-jet projection."

func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		dragging = event.pressed
	if dragging and event is InputEventMouseMotion:
		tilt = clampf(tilt + event.relative.y * 0.012 + event.relative.x * 0.004, -1.2, 1.2)
		queue_redraw()

func _draw() -> void:
	if envelope.is_empty():
		return
	var origin := Vector2(72.0, size.y * 0.50)
	var reach := maxf(120.0, size.x - 160.0)
	# Self-similar turbulent round jet spreading half-angle (b_1/2 = 0.094 * x)
	# plus leading Gharib vortex ring pinch-off at formation number L/D ~ 4.
	var l_d_eff := maxf(stroke_ratio_l_d, 1.0)
	var span_d := clampf(l_d_eff * 1.15, 8.0, 48.0)
	var px_per_d := reach / span_d
	var front_frac := clampf(phase, 0.02, 1.0)
	var front_x := reach * front_frac
	var pinch_frac := clampf(4.0 / l_d_eff, 0.08, 1.0)
	var ring_center_x := front_x * (0.94 if front_frac <= pinch_frac else (0.92 - 0.04 * (front_frac - pinch_frac)))
	var motion_amp := 0.15 if reduced_motion else 1.0
	var angle := (phase * 1.8 * motion_amp) + tilt

	# Subtle self-similar half-width cone boundaries: r_1/2(x) = r0 + 0.094 * x (scaled visually).
	var r0 := clampf(px_per_d * 0.55, 8.0, 22.0)
	var spread := 0.145
	var top_cone := PackedVector2Array()
	var bot_cone := PackedVector2Array()
	for s_i in 33:
		var f := float(s_i) / 32.0
		var x := reach * f
		var half_w := r0 + spread * x
		top_cone.append(origin + Vector2(x, -half_w))
		bot_cone.append(origin + Vector2(x, half_w))
	draw_polyline(top_cone, Color(muted_color, 0.34), 1.0, true)
	draw_polyline(bot_cone, Color(muted_color, 0.34), 1.0, true)
	draw_dashed_line(origin, origin + Vector2(reach, 0.0), Color(muted_color, 0.25), 1.0, 6.0)

	# Streamwise shear-layer ribbons modulated by the retained acoustic PCM envelope.
	var n := 96
	var tracks := 48
	var rings: Array[PackedVector2Array] = []
	for _k in 12:
		rings.append(PackedVector2Array())
	var env_last := envelope.size() - 1
	for j in tracks:
		var phi := TAU * float(j) / float(tracks)
		var line := PackedVector2Array()
		var colors := PackedColorArray()
		for i in n + 1:
			var t := float(i) / float(n)
			var x_rel := front_x * t
			var env_idx := clampi(int(t * front_frac * float(env_last)), 0, env_last)
			var level: float = clampf(float(envelope[env_idx]), 0.0, 1.0)
			# Self-similar jet radius + leading vortex ring roll-up near t ~ 0.92.
			var ring_bump := exp(-pow((t - 0.90) / 0.11, 2.0)) * (0.42 + 0.45 * ring_fraction)
			var base_r := (r0 + spread * x_rel) * (0.72 + 0.38 * level + ring_bump)
			var swirl := phi + 1.8 * t * motion_amp + angle
			var curl_x := -ring_bump * 14.0 * cos(swirl)
			var x := x_rel + curl_x + base_r * cos(swirl) * 0.22
			var y := sin(swirl) * base_r
			var point := origin + Vector2(x, y)
			line.append(point)
			if i % 8 == 0 and (i / 8) < rings.size():
				rings[i / 8].append(point)
			var tint := trace_color.lerp(highlight, clampf(ring_bump * 1.4 + level * 0.35, 0.0, 1.0))
			tint.a = (0.14 + 0.42 * pow(absf(sin(swirl)), 2.4)) * (1.0 - smoothstep(0.92, 1.0, t))
			colors.append(tint)
		draw_polyline_colors(line, colors, 1.15, true)
	for ring in rings:
		if ring.size() > 2:
			ring.append(ring[0])
			draw_polyline(ring, Color(trace_color, 0.16), 1.0, true)

	# Highlight leading Gharib vortex-ring core torus at ring_center_x.
	var r_core := (r0 + spread * ring_center_x) * (1.05 + 0.25 * ring_fraction)
	for side in [-1.0, 1.0]:
		var core_pt := origin + Vector2(ring_center_x, side * r_core * 0.72)
		draw_arc(core_pt, maxf(5.0, r_core * 0.22), 0.0, TAU, 24, Color(highlight, 0.72), 1.6, true)

	# Projected exit nozzle orifice at x = 0.
	for layer in [0, 1, 2]:
		var edge := PackedVector2Array()
		for step in 65:
			var a := TAU * float(step) / 64.0
			edge.append(origin + Vector2(-18.0 + 8.0 * float(layer) + 5.0 * cos(a), (r0 + 8.0 - float(layer) * 3.0) * sin(a)))
		draw_polyline(edge, Color(trace_color, 0.38 + 0.22 * float(layer)), 1.6, true)

	# Scale bar (exact D multiples matching drawn pixel length) and regime telemetry strip.
	var bar_d := 2.0
	for cand in [1.0, 2.0, 4.0, 8.0]:
		var px: float = cand * px_per_d
		if px >= 36.0 and px <= 145.0:
			bar_d = cand
	var bar_px := clampf(bar_d * px_per_d, 28.0, 145.0)
	var shown_d := bar_px / maxf(px_per_d, 1e-6)
	var bar_y := size.y - 16.0
	draw_line(Vector2(origin.x, bar_y), Vector2(origin.x + bar_px, bar_y), highlight, 2.0)
	draw_line(Vector2(origin.x, bar_y - 4.0), Vector2(origin.x, bar_y + 4.0), highlight, 1.5)
	draw_line(Vector2(origin.x + bar_px, bar_y - 4.0), Vector2(origin.x + bar_px, bar_y + 4.0), highlight, 1.5)
	draw_string(font, Vector2(origin.x + bar_px + 8.0, bar_y + 4.0), "%.1f D (%.2f mm) · Re %.0f · Ma %.2f · L/D %.1f · ring %.0f%%" % [
		shown_d, shown_d * exit_diameter_mm, reynolds_d, initial_mach, stroke_ratio_l_d, ring_fraction * 100.0
	], HORIZONTAL_ALIGNMENT_LEFT, -1, 12, muted_color)
