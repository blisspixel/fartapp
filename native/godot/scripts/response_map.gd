extends RefCounted
## The exact similarity shape V/A for one fixed-pressure, fixed-Cd slice.
## Only markers are independently solved. Colors use a log-time scale.
const PLOT := Rect2(436,246,754,312)
const STOPS := [Color("181625"),Color("3c3152"),Color("833f54"),Color("cc6441"),Color("f5a652"),Color("ffe7a8")]
var field: ImageTexture

static func ramp(v: float) -> Color:
	var scaled := clampf(v*5,0,5)
	var i := mini(4,int(scaled))
	return STOPS[i].lerp(STOPS[i+1],scaled-i)

func _init() -> void:
	var image := Image.create_empty(754,312,false,Image.FORMAT_RGB8)
	for i in 754:
		var a := 0.5 + 1.5*i/753
		for j in 312:
			var v := 200.0 - 150.0*j/311
			image.set_pixel(i,j,ramp(log(v/(25*a))/log(16)))
	field = ImageTexture.create_from_image(image)

static func pos(v: float,a: float) -> Vector2:
	return PLOT.position + PLOT.size * Vector2((a-0.5)/1.5,(200-v)/150)

static func nearest(values: Array,target: float) -> int:
	var best := 0
	for i in values.size():
		if absf(values[i]-target)<absf(values[best]-target):
			best = i
	return best

func select(coords: Vector2, axes: Array, pick: Array) -> Array:
	var unit := (coords-PLOT.position)/PLOT.size
	return [nearest(axes[0],200-150*unit.y),nearest(axes[1],0.5+1.5*unit.x),pick[2],pick[3]]

func paint(s) -> void:
	var axes: Array = s.data.axes
	var t: float = s._record([2,3,s.pick[2],s.pick[3]]).t99_s*1000
	s._box(350,165,888,492)
	s._text(378,201,"Time to release 99% of excess mass",18,s.ink,true)
	s._text(870,201,"%.2f ms     /     %.2f mg/s initially" % [s.current.t99_s*1000,s.current.trace[0][2]*1e6],16,s.ink,true)
	s._text(378,231,"Volume (mL)",13,s.muted)
	s._text(790,231,"Fixed slice     Cd %.2f     /     %d Pa above ambient" % [s.current.cd,s.current.overpressure_pa],14,s.muted)
	s.draw_texture_rect(field,PLOT,false)
	for factor in [0.375,0.5,0.75,1.0,1.5,2.0,3.0]:
		var lo := maxf(0.5,0.5/factor)
		var hi := minf(2,2/factor)
		s.draw_line(pos(100*factor*lo,lo),pos(100*factor*hi,hi),Color(1,1,1,0.38),1.25,true)
	for v in axes[0]:
		s._text(388,pos(v,1).y+5,"%d" % v,13,s.muted)
		for a in axes[1]:
			var p := pos(v,a)
			s.draw_circle(p,4,Color("1e1925"),true,-1,true)
			s.draw_circle(p,2.4,Color.WHITE,true,-1,true)
	for a in axes[1]:
		s._text(pos(100,a).x-13,583,"%.2f" % a,12,s.muted)
	var selected := pos(s.current.volume_ml,s.current.area_mm2)
	if s.pick[2]==s.pin[2] and s.pick[3]==s.pin[3]:
		var base := pos(s.reference.volume_ml,s.reference.area_mm2)
		s.draw_rect(Rect2(base-Vector2(7,7),Vector2(14,14)),Color.BLACK,false,4)
		s.draw_rect(Rect2(base-Vector2(7,7),Vector2(14,14)),Color.WHITE,false,2)
	s.draw_arc(selected,12,0,TAU,64,Color("171617"),5,true)
	s.draw_arc(selected,12,0,TAU,64,Color.WHITE,2,true)
	s._text(378,616,"Opening (mm²)    /    Drag to choose a solved point. Lines join equal times.",14,s.ink)
	s._text(378,640,"Circle   Current       Square   Pin on this slice",13,s.muted)
	for i in 201:
		s.draw_line(Vector2(904+i,620),Vector2(904+i,608),ramp(i/200.0))
	for i in 5:
		s._text(894+50*i,640,"%.1f" % (t*pow(2,i-2)),12,s.muted)
	s._text(1118,619,"ms",14,s.muted)
