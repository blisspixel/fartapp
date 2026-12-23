extends RefCounted
## Page 9 (`Play & Missions -> Missions`): Escape-Earth ascent missions and What-If extreme budgets.
## Strictly renders audited Rust solutions from `enclosure.bundle` (no GUI-side physics).

const ESCAPE_ALLOWED_VARIANTS = ["cold-gas", "methalox", "ntr-h2"]
const ESCAPE_ALLOWED_ORIGINS = ["earth", "moon", "mars"]
const WHAT_IF_ALLOWED = ["containment", "15kt", "planet-binding"]

var host: Control
var mode := 0 # 0 = Escape Earth, 1 = What-If Series
var esc_idx := 1 # Default to Earth Methalox orbital case
var wi_idx := 0
var visited_esc := {}
var visited_wi := {}

func setup(studio: Control) -> bool:
	host = studio
	var enc = host.enclosure
	if enc == null or enc.escape_missions.size() != 5 or enc.what_if_missions.size() != 3:
		push_error("Missing escape_missions / what_if_missions in enclosure.json; rebuild with scripts/prepare_desktop.py")
		return false

	studio._btn("mis_m0", "Escape Earth", Rect2(40, 152, 126, 34), select_mode.bind(0))
	studio.controls.mis_m0.add_theme_font_size_override("font_size", 13)
	studio.controls.mis_m0.accessibility_name = "Switch to Escape Earth propulsion mission deck"

	studio._btn("mis_m1", "What-If Series", Rect2(174, 152, 126, 34), select_mode.bind(1))
	studio.controls.mis_m1.add_theme_font_size_override("font_size", 13)
	studio.controls.mis_m1.accessibility_name = "Switch to What-If physical budget mission deck"

	for i in enc.escape_missions.size():
		var entry: Dictionary = enc.escape_missions[i]
		var lbl := str(entry.get("short_label", "Escape %d" % i))
		studio._btn("mis_esc" + str(i), lbl, Rect2(40, 214 + i * 46, 260, 38), select_escape.bind(i))
		studio.controls["mis_esc" + str(i)].accessibility_name = "Select Escape Earth scenario: " + lbl

	for i in enc.what_if_missions.size():
		var entry: Dictionary = enc.what_if_missions[i]
		var lbl := str(entry.get("short_label", "What-If %d" % i))
		studio._btn("mis_wi" + str(i), lbl, Rect2(40, 214 + i * 52, 260, 42), select_what_if.bind(i))
		studio.controls["mis_wi" + str(i)].accessibility_name = "Select What-If mission: " + lbl

	studio._btn("mis_copy", "Copy CLI", Rect2(40, 494, 260, 38), copy_cli)
	studio.controls.mis_copy.accessibility_name = "Copy selected mission CLI command to clipboard"
	visited_esc[esc_idx] = true
	return true

func select_mode(next_mode: int) -> void:
	mode = clampi(next_mode, 0, 1)
	if mode == 0:
		visited_esc[esc_idx] = true
	else:
		visited_wi[wi_idx] = true
	if host:
		if host.has_method("_announce"):
			host._announce("Missions mode: " + ("Escape Earth" if mode == 0 else "What-If Series"))
		host._sync()

func select_escape(idx: int) -> void:
	var n: int = host.enclosure.escape_missions.size() if host else 0
	if n <= 0:
		return
	esc_idx = clampi(idx, 0, n - 1)
	mode = 0
	visited_esc[esc_idx] = true
	if host:
		var lbl := str(host.enclosure.escape_missions[esc_idx].get("short_label", "Escape Earth"))
		if host.has_method("_announce"):
			host._announce("Selected Escape Earth mission: " + lbl)
		host._sync()

func select_what_if(idx: int) -> void:
	var n: int = host.enclosure.what_if_missions.size() if host else 0
	if n <= 0:
		return
	wi_idx = clampi(idx, 0, n - 1)
	mode = 1
	visited_wi[wi_idx] = true
	if host:
		var lbl := str(host.enclosure.what_if_missions[wi_idx].get("short_label", "What-If"))
		if host.has_method("_announce"):
			host._announce("Selected What-If mission: " + lbl)
		host._sync()

func active_escape() -> Dictionary:
	var arr: Array = host.enclosure.escape_missions if host else []
	if esc_idx >= 0 and esc_idx < arr.size() and arr[esc_idx] is Dictionary:
		return arr[esc_idx]
	return {}

func active_what_if() -> Dictionary:
	var arr: Array = host.enclosure.what_if_missions if host else []
	if wi_idx >= 0 and wi_idx < arr.size() and arr[wi_idx] is Dictionary:
		return arr[wi_idx]
	return {}

func safe_cli() -> String:
	if mode == 0:
		var ev := active_escape()
		var comp := str(ev.get("composition", "cold-gas"))
		var orig := str(ev.get("origin", "earth"))
		if not (comp in ESCAPE_ALLOWED_VARIANTS):
			comp = "cold-gas"
		if not (orig in ESCAPE_ALLOWED_ORIGINS):
			orig = "earth"
		return "fart mission escape-earth --variant %s --origin %s" % [comp, orig]
	var wv := active_what_if()
	var mid := str(wv.get("mission", "containment"))
	if not (mid in WHAT_IF_ALLOWED):
		mid = "containment"
	return "fart mission run %s" % mid

func copy_cli() -> void:
	var cmd := safe_cli()
	DisplayServer.clipboard_set(cmd)
	if host:
		host.status = cmd + "   copied"
		host.queue_redraw()

func control_visible(id: String) -> bool:
	if id in ["mis_m0", "mis_m1", "mis_copy"]:
		return true
	if mode == 0:
		return id.begins_with("mis_esc")
	return id.begins_with("mis_wi")

func control_active(id: String) -> bool:
	if id == "mis_m" + str(mode):
		return true
	if mode == 0:
		return id == "mis_esc" + str(esc_idx)
	return id == "mis_wi" + str(wi_idx)

func sync_controls(s) -> void:
	if s.controls.has("mis_copy"):
		s.controls.mis_copy.accessibility_name = "Copy CLI: " + safe_cli()

func _sci(v: float) -> String:
	var av: float = absf(v)
	if av == 0.0:
		return "0"
	if av >= 10000.0 or av < 0.01:
		var exp_f: float = floor(log(av) / log(10.0))
		var exp_i: int = roundi(exp_f)
		var mant: float = v / pow(10.0, float(exp_i))
		if absf(mant) >= 9.995:
			mant /= 10.0
			exp_i += 1
		return "%.2fe%+d" % [mant, exp_i]
	if av >= 100.0:
		return "%.0f" % v
	return "%.2f" % v

func _bar(s, x: float, y: float, max_w: float, frac: float, h: float, col: Color) -> void:
	s.draw_rect(Rect2(x, y, max_w, h), s.soft)
	s.draw_rect(Rect2(x, y, maxf(4.0, max_w * clampf(frac, 0.0, 1.0)), h), col)

func draw(s) -> void:
	s.draw_line(Vector2(324, 78), Vector2(324, 750), s.faint)
	s._text(42, 130, "Missions Deck", 22, s.ink, true)
	s._text(42, 566, "Local Lab Progress (this session):", 13, s.ink, true)
	var bench_wins := int(s.wins.size())
	var flight_done := 1 if (not s.current.is_empty() and s.assisted) else 0
	var dock_done := 1 if (s.data.has("dock") and not s.dock_key.is_empty()) else 0
	var summit_done := 1 if (s.designer != null and not s.designer.row.is_empty() and bool(s.designer.row.get("summit_goal", false))) else 0
	s._text(42, 592, "Bench missions: %d / 3" % bench_wins, 12, s.muted)
	s._text(42, 612, "Escape Earth viewed: %d / %d" % [visited_esc.size(), s.enclosure.escape_missions.size()], 12, s.muted)
	s._text(42, 632, "What-If viewed: %d / %d" % [visited_wi.size(), s.enclosure.what_if_missions.size()], 12, s.muted)
	s._text(42, 652, "Pier 9 visited: %s · Designer summit: %s" % ["Yes" if dock_done == 1 else "Open", "Yes" if summit_done == 1 else "Open"], 12, s.muted)
	s._text(42, 672, "Orbital assist tested: %s" % ("Yes" if flight_done == 1 else "Open"), 12, s.muted)
	s._text(42, 706, "Zero telemetry. Never locks any solver.", 12, s.muted)

	if mode == 0:
		_draw_escape(s)
	else:
		_draw_what_if(s)

func _draw_escape(s) -> void:
	var ev := active_escape()
	if ev.is_empty():
		return
	var title := str(ev.get("short_label", "Escape Earth"))
	var verdict := str(ev.get("verdict", "unknown"))
	var orbit_ok := bool(ev.get("ascent_orbit_achieved", false))
	var comp := str(ev.get("composition", ""))
	var orig := str(ev.get("origin", "earth"))

	s._box(348, 102, 892, 344)
	s._text(372, 136, "Escape-by-Nozzle Ascent   /   %s" % title, 21, s.ink, true)
	var badge_txt := "ORBIT ACHIEVED" if orbit_ok else verdict.to_upper()
	var badge_col: Color = s.accent if orbit_ok else s.ink
	s.draw_style_box(s._style(s.soft, badge_col, 6, 1), Rect2(990, 114, 224, 28))
	s._text(1004, 133, badge_txt, 12, badge_col, true)

	var p0 := float(ev.get("source_pressure_pa", 0.0))
	var t0 := float(ev.get("source_temperature_k", 0.0))
	var isp := float(ev.get("ideal_isp_s", 0.0))
	var thrust := float(ev.get("nozzle_thrust_n", 0.0))
	var twr := float(ev.get("payload_only_twr", 0.0))
	var stages := int(ev.get("stages", 1))
	var gas_kg := float(ev.get("required_gas_mass_kg", 0.0))
	var dv_nom := float(ev.get("nominal_delta_v_m_s", 0.0))
	var v_gravity = ev.get("ascent_gravity_loss_m_s", null)
	var v_drag = ev.get("ascent_drag_loss_m_s", null)
	var v_maxq = ev.get("ascent_max_q_pa", null)

	s._text(372, 174, "Propellant: %s  ·  Origin: %s  ·  Stages: %d  ·  Chamber: %s Pa at %.1f K" % [comp, orig.capitalize(), stages, _sci(p0), t0], 14, s.ink)
	s._text(372, 202, "Nozzle Isp: %.1f s  ·  Thrust: %s N  ·  Payload-only TWR: %.3f  ·  Gas mass: %s kg" % [isp, _sci(thrust), twr, _sci(gas_kg)], 14, s.accent, true)

	# Δv & loss budget bars
	s._text(372, 240, "Orbital Δv Requirement & Gravity-Turn Loss Accounting", 14, s.ink, true)
	var ref_scale := maxf(dv_nom * 1.1, 1.0)
	s._text(372, 272, "Nominal Orbital Δv", 13, s.muted)
	_bar(s, 548, 259, 440, dv_nom / ref_scale, 16, s.ink)
	s._text(1002, 272, "%.0f m/s" % dv_nom, 13, s.ink, true)

	if v_gravity is float or v_gravity is int:
		var gl := float(v_gravity)
		s._text(372, 302, "Gravity Loss", 13, s.muted)
		_bar(s, 548, 289, 440, gl / ref_scale, 16, s.accent)
		s._text(1002, 302, "%.0f m/s" % gl, 13, s.ink)
	if v_drag is float or v_drag is int:
		var dl := float(v_drag)
		s._text(372, 332, "Atmospheric Drag", 13, s.muted)
		_bar(s, 548, 319, 440, dl / ref_scale, 16, s.muted)
		s._text(1002, 332, "%.0f m/s   (Max-Q: %.1f kPa)" % [dl, float(v_maxq) / 1000.0 if (v_maxq is float or v_maxq is int) else 0.0], 13, s.ink)
	else:
		s._text(372, 310, "Ascent ODE skipped: TWR < 1.0 (insufficient pad thrust or single-stage ratio exceeds 1/structural_eps).", 13, s.accent)

	var caption := str(ev.get("humor_caption", "")) if s.humor else ("Idealized closed-form Tsiolkovsky + RK4 ascent verdict: %s." % verdict)
	s._text(372, 378, caption.left(104), 13, s.ink, true)
	s._text(372, 410, "Assumptions: %s" % str(ev.get("assumptions", "")).left(96), 12, s.muted)
	s._text(372, 430, "SHA-256: %s" % str(ev.get("physics_sha256", "")).left(48), 11, s.muted)

	# Bottom card: Reference comparison ladder
	s._box(348, 464, 892, 286)
	s._text(372, 496, "Scale Comparison Ladder   /   %s Mass Budget" % title, 16, s.ink, true)
	var ladder: Array = ev.get("comparison_ladder", [])
	for ri in mini(ladder.size(), 5):
		var item: Dictionary = ladder[ri]
		var y := 534 + ri * 34
		s._text(372, y, str(item.get("label", "")).left(46), 13, s.ink)
		s._text(756, y, "%s kg" % _sci(float(item.get("value", 0.0))), 13, s.accent, true)
		s._text(876, y, str(item.get("citation", "")).left(46), 12, s.muted)
	s._text(372, 718, "Non-claim: %s" % str(ev.get("nonclaim", "")).left(108), 12, s.muted)
	s._text(372, 738, "CLI: " + safe_cli(), 12, s.accent, true)

func _draw_what_if(s) -> void:
	var wv := active_what_if()
	if wv.is_empty():
		return
	var title := str(wv.get("short_label", "What-If"))
	var verdict := str(wv.get("verdict", ""))
	var mid := str(wv.get("mission", ""))

	s._box(348, 102, 892, 344)
	s._text(372, 136, "What-If Series   /   %s" % title, 21, s.ink, true)
	s.draw_style_box(s._style(s.soft, s.accent, 6, 1), Rect2(950, 114, 264, 28))
	s._text(964, 133, verdict.to_upper(), 12, s.accent, true)

	if mid == "containment":
		var hoop := float(wv.get("hoop_stress_pa", 0.0))
		var axial := float(wv.get("axial_stress_pa", 0.0))
		var burst := float(wv.get("burst_overpressure_pa", 0.0))
		var sf := float(wv.get("safety_factor", 0.0))
		s._text(372, 180, "Thin-wall membrane hoop stress: %s Pa   ·   Axial stress: %s Pa" % [_sci(hoop), _sci(axial)], 14, s.ink)
		s._text(372, 210, "Burst overpressure threshold: %.0f Pa   ·   Safety factor: %.2f×" % [burst, sf], 14, s.accent, true)
		_bar(s, 372, 240, 620, clampf(1.0 / maxf(sf, 1.0), 0.05, 1.0), 18, s.accent)
		s._text(1006, 254, "Load / Limit ratio", 12, s.muted)
	elif mid == "15kt":
		var gap := float(wv.get("gap_decades", 0.0))
		var ew := float(wv.get("expansion_work_j", 0.0))
		var z_val := float(wv.get("redlich_kwong_z", 1.0))
		var v_need := float(wv.get("volume_needed_at_300bar_m3", 0.0))
		s._text(372, 180, "Isothermal work: %s J   ·   Gap to 15 kt TNT (6.276e13 J): %.2f orders of magnitude" % [_sci(ew), gap], 14, s.accent, true)
		s._text(372, 210, "Volume needed at 300 bar (RK Z=%.4f): %.1f m³" % [z_val, v_need], 14, s.ink)
		_bar(s, 372, 240, 620, clampf(1.0 - gap / 20.0, 0.04, 1.0), 18, s.accent)
		s._text(1006, 254, "17.1 decades below 15 kt", 12, s.muted)
	else:
		var u_j := float(wv.get("binding_energy_j", 0.0))
		var ke_j := float(wv.get("ordinary_kinetic_energy_j", 0.0))
		var gap_p := float(wv.get("gap_decades", 0.0))
		var beta_n := float(wv.get("newtonian_beta_ratio", 0.0))
		var lor_g := float(wv.get("required_lorentz_gamma", 1.0))
		s._text(372, 180, "Uniform-sphere binding U: %s J vs 0.12 g puff KE: %.3f J (%.2f decades gap)" % [_sci(u_j), ke_j, gap_p], 14, s.accent, true)
		s._text(372, 210, "Naive Newtonian v/c: %s   ->   Relativistic regime required (Lorentz gamma = %s)" % [_sci(beta_n), _sci(lor_g)], 14, s.ink)
		_bar(s, 372, 240, 620, 0.04, 18, s.accent)
		s._text(1006, 254, "Galilean bound refused cleanly", 12, s.muted)

	var wcap := str(wv.get("humor_caption", "")) if s.humor else ("Model verdict: %s (%s)." % [verdict, str(wv.get("model_id", ""))])
	s._text(372, 314, wcap.left(104), 14, s.ink, true)
	s._text(372, 354, "Schema: %s  ·  Model: %s" % [str(wv.get("schema", "")), str(wv.get("model_id", ""))], 12, s.muted)
	s._text(372, 382, "SHA-256: %s" % str(wv.get("physics_sha256", "")).left(48), 11, s.muted)

	s._box(348, 464, 892, 286)
	s._text(372, 496, "Order-of-Magnitude Reference Ladder", 16, s.ink, true)
	var ladder: Array = wv.get("comparison_ladder", [])
	for ri in mini(ladder.size(), 5):
		var item: Dictionary = ladder[ri]
		var y := 536 + ri * 40
		s._text(372, y, str(item.get("label", "")).left(46), 13, s.ink)
		s._text(764, y, _sci(float(item.get("value", 0.0))), 13, s.accent, true)
		s._text(900, y, str(item.get("citation", "")).left(38), 12, s.muted)
	s._text(372, 718, "Non-claim: %s" % str(wv.get("nonclaim", "")).left(100), 12, s.muted)
	s._text(372, 738, "CLI: " + safe_cli(), 12, s.accent, true)
