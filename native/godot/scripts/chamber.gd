extends Control
## A decorative stream surface driven by the retained acoustic envelope.
## Geometry is illustration only. The measured samples live in the lower strip.

var trace_color := Color.WHITE
var highlight := Color.WHITE
var phase := 0.61
var strength := 3
var envelope: Array = []
var tilt := 0.0
var dragging := false

func _ready() -> void:
	clip_contents = true
	mouse_default_cursor_shape = Control.CURSOR_DRAG
	tooltip_text = "Drag to rotate the illustration. The run is unchanged."

func _gui_input(event: InputEvent) -> void:
	if event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		dragging = event.pressed
	if dragging and event is InputEventMouseMotion:
		tilt += event.relative.y * 0.014 + event.relative.x * 0.005
		queue_redraw()

func _draw() -> void:
	if envelope.is_empty():
		return
	var origin := Vector2(65, size.y * 0.51)
	var reach := size.x - 146.0
	var fraction := 0.56 + 0.44 * (1.0 - pow(1.0 - phase, 2))
	var scale_y := 0.78 + strength * 0.075
	var angle := phase * 2.6 + tilt
	var n := 112
	var tracks := 80
	var rings: Array[PackedVector2Array] = []
	for k in 16:
		rings.append(PackedVector2Array())
	for j in tracks:
		var phi := TAU * j / tracks
		var line := PackedVector2Array()
		var colors := PackedColorArray()
		for i in n + 1:
			var t := float(i) / n
			var level: float = envelope[mini(255, int(t * 255.0))]
			var twist := phi + 3.5 * t + angle
			var pulse := sin(t * 10.0 - angle + 0.65 * sin(phi * 3.0))
			var r := (11.0 + 99.0 * pow(t, 1.15) + 34.0 * sin(t * PI)) * scale_y
			r *= 0.75 + 0.21 * pulse + 0.18 * cos(3.0 * twist - t * 8.0) + 0.17 * level
			var curl := smoothstep(0.56, 1.0, t)
			var a := twist + curl * sin(2.0 * phi + angle)
			var x := reach * fraction * (t - 0.14 * curl * cos(5.0 * t + phi + angle))
			x += r * cos(a) * 0.30
			var y := sin(a) * r - 16.0 * t + sin(9.0 * t - angle) * 24.0 * t
			var point := origin + Vector2(x, y)
			line.append(point)
			if i % 7 == 0 and i < n:
				rings[i / 7].append(point)
			var tint := trace_color.lerp(highlight, smoothstep(0.44, 1.0, t) * 0.9)
			tint = tint.lerp(trace_color, 0.36 * pow(abs(sin(a)), 7.0))
			if j % 13 == 0:
				tint = highlight
			tint.a = (0.12 + 0.38 * pow(abs(sin(a)), 4.0)) * (1.0 - smoothstep(0.78, 1.0, t))
			colors.append(tint)
		draw_polyline_colors(line, colors, 1.1, true)
		if j % 4 == 0:
			var k := 6 + int(fposmod(j * 23.0 + phase * 135.0, 92.0))
			draw_circle(line[k], 2.1, highlight if j % 8 == 0 else trace_color, true, -1, true)
	for ring in rings:
		ring.append(ring[0])
		draw_polyline(ring, Color(trace_color, 0.18), 1.0, true)
	# Projected orifice, with an open cut at the exit.
	for layer in [0, 1, 2]:
		var edge := PackedVector2Array()
		for step in 81:
			var a := TAU * step / 80
			edge.append(origin + Vector2(-23 + 10 * layer + 8 * cos(a), (32 - layer * 5) * sin(a)))
		draw_polyline(edge, Color(trace_color, 0.35 + 0.25 * layer), 1.7, true)
