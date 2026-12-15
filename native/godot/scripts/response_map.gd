extends RefCounted
## The exact similarity shape V/A for one fixed-pressure, fixed-Cd slice.
## Only markers are independently solved. Colors use a perceptually uniform log-time scale.
const PLOT := Rect2(436, 246, 754, 312)
const CMAP_NAMES := ["Cividis", "Viridis", "Magma"]
const CMAP_STOPS := [
	# Cividis (Nunez et al. 2018): perceptually uniform and CVD-safe.
	[Color("00204d"), Color("00336f"), Color("39486b"), Color("575c6d"), Color("707173"), Color("8a8779"), Color("a69d75"), Color("c4b56c"), Color("ffea46")],
	# Viridis: perceptually uniform blue-green-yellow scale.
	[Color("440154"), Color("482878"), Color("3e4989"), Color("31688e"), Color("26828e"), Color("1f9e89"), Color("35b779"), Color("6ece58"), Color("fde725")],
	# Magma: perceptually uniform high-contrast acoustic scale.
	[Color("000004"), Color("180f3d"), Color("440f76"), Color("721f81"), Color("9e2f7f"), Color("cd4071"), Color("f1605d"), Color("fd9668"), Color("fcfdbf")],
]

var field: ImageTexture
var cmap_index := 0
var v_min := 50.0
var v_max := 200.0
var a_min := 0.5
var a_max := 2.0

static func sample_cmap(cmap_idx: int, v: float) -> Color:
	var stops: Array = CMAP_STOPS[clampi(cmap_idx, 0, CMAP_STOPS.size() - 1)]
	var last := stops.size() - 1
	var scaled := clampf(v * float(last), 0.0, float(last))
	var i := mini(last - 1, int(scaled))
	return stops[i].lerp(stops[i + 1], scaled - float(i))

static func ramp(v: float) -> Color:
	return sample_cmap(0, v)

func _init() -> void:
	rebuild(0, [[50.0, 200.0], [0.5, 2.0]])

func rebuild(cmap_idx: int, axes: Array) -> void:
	cmap_index = clampi(cmap_idx, 0, CMAP_STOPS.size() - 1)
	if axes.size() >= 2 and axes[0].size() >= 2 and axes[1].size() >= 2:
		v_min = float(axes[0][0])
		v_max = float(axes[0][-1])
		a_min = float(axes[1][0])
		a_max = float(axes[1][-1])
	var ratio_min := v_min / maxf(a_max, 1e-6)
	var ratio_max := v_max / maxf(a_min, 1e-6)
	var log_span := maxf(log(ratio_max / maxf(ratio_min, 1e-9)), 1e-6)
	var image := Image.create_empty(754, 312, false, Image.FORMAT_RGB8)
	for i in 754:
		var a := a_min + (a_max - a_min) * float(i) / 753.0
		for j in 312:
			var v := v_max - (v_max - v_min) * float(j) / 311.0
			var norm := log((v / maxf(a, 1e-6)) / maxf(ratio_min, 1e-9)) / log_span
			image.set_pixel(i, j, sample_cmap(cmap_index, norm))
	field = ImageTexture.create_from_image(image)

static func pos(v: float, a: float) -> Vector2:
	return PLOT.position + PLOT.size * Vector2((a - 0.5) / 1.5, (200.0 - v) / 150.0)

func pos_dynamic(v: float, a: float) -> Vector2:
	var a_span := maxf(a_max - a_min, 1e-6)
	var v_span := maxf(v_max - v_min, 1e-6)
	return PLOT.position + PLOT.size * Vector2((a - a_min) / a_span, (v_max - v) / v_span)

static func nearest(values: Array, target: float) -> int:
	var best := 0
	for i in values.size():
		if absf(float(values[i]) - target) < absf(float(values[best]) - target):
			best = i
	return best

func select(coords: Vector2, axes: Array, pick: Array) -> Array:
	var unit := (coords - PLOT.position) / PLOT.size
	var target_v := v_max - (v_max - v_min) * clampf(unit.y, 0.0, 1.0)
	var target_a := a_min + (a_max - a_min) * clampf(unit.x, 0.0, 1.0)
	return [nearest(axes[0], target_v), nearest(axes[1], target_a), pick[2], pick[3]]

func paint(s) -> void:
	var axes: Array = s.data.axes
	var mid_v := clampi(axes[0].size() / 2, 0, axes[0].size() - 1)
	var mid_a := clampi(axes[1].size() / 2, 0, axes[1].size() - 1)
	var t: float = s._record([mid_v, mid_a, s.pick[2], s.pick[3]]).t99_s * 1000.0
	var v_ref := float(axes[0][mid_v])
	var a_ref := float(axes[1][mid_a])
	s._box(350, 165, 888, 492)
	s._text(378, 201, "Time to release 99% of excess mass", 18, s.ink, true)
	s._text(870, 201, "%.2f ms     /     %.2f mg/s initially" % [s.current.t99_s * 1000.0, s.current.trace[0][2] * 1e6], 16, s.ink, true)
	s._text(378, 231, "Volume (mL)", 13, s.muted)
	s._text(790, 231, "Fixed slice     Cd %.2f     /     %d Pa above ambient" % [s.current.cd, s.current.overpressure_pa], 14, s.muted)
	s.draw_texture_rect(field, PLOT, false)
	var base_ratio := v_ref / maxf(a_ref, 1e-6)
	for factor in [0.375, 0.5, 0.75, 1.0, 1.5, 2.0, 3.0]:
		var slope: float = base_ratio * factor
		var lo := maxf(a_min, v_min / slope)
		var hi := minf(a_max, v_max / slope)
		if hi > lo:
			s.draw_line(pos_dynamic(slope * lo, lo), pos_dynamic(slope * hi, hi), Color(1, 1, 1, 0.42), 1.25, true)
	for v in axes[0]:
		s._text(388, pos_dynamic(float(v), a_ref).y + 5.0, "%d" % int(v), 13, s.muted)
		for a in axes[1]:
			var p := pos_dynamic(float(v), float(a))
			s.draw_circle(p, 4.2, Color("0f1014"), true, -1, true)
			s.draw_circle(p, 2.3, Color.WHITE, true, -1, true)
	for a in axes[1]:
		s._text(pos_dynamic(v_ref, float(a)).x - 13.0, 583, "%.2f" % float(a), 12, s.muted)
	var selected := pos_dynamic(float(s.current.volume_ml), float(s.current.area_mm2))
	if s.pick[2] == s.pin[2] and s.pick[3] == s.pin[3]:
		var base := pos_dynamic(float(s.reference.volume_ml), float(s.reference.area_mm2))
		s.draw_rect(Rect2(base - Vector2(7, 7), Vector2(14, 14)), Color.BLACK, false, 4.5)
		s.draw_rect(Rect2(base - Vector2(7, 7), Vector2(14, 14)), Color.WHITE, false, 2.0)
	s.draw_arc(selected, 12.0, 0.0, TAU, 64, Color("0e0e12"), 5.5, true)
	s.draw_arc(selected, 12.0, 0.0, TAU, 64, Color.WHITE, 2.2, true)
	s._text(378, 616, "Opening (mm²)    /    Drag to choose a solved point. Lines join equal times.", 14, s.ink)
	s._text(378, 640, "Circle   Current       Square   Pin on this slice       Ramp   %s" % CMAP_NAMES[cmap_index], 13, s.muted)
	for i in 201:
		s.draw_line(Vector2(904 + i, 620), Vector2(904 + i, 608), sample_cmap(cmap_index, float(i) / 200.0))
	var ratio_min := v_min / maxf(a_max, 1e-6)
	var ratio_max := v_max / maxf(a_min, 1e-6)
	var t_min := t * (ratio_min / maxf(base_ratio, 1e-6))
	var t_max := t * (ratio_max / maxf(base_ratio, 1e-6))
	for i in 5:
		var tick_t := t_min * pow(maxf(t_max / maxf(t_min, 1e-9), 1.0), float(i) / 4.0)
		s._text(894 + 50 * i, 640, "%.1f" % tick_t, 12, s.muted)
	s._text(1118, 619, "ms", 14, s.muted)
