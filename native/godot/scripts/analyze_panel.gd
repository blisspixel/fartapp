extends RefCounted
## Page 10 (`Analyze -> Lab Visuals`): Numerical Schlieren CFD, Phased Mic Array
## acoustics, NASA-STD-7009B credibility + Sobol sensitivity UQ, and Rarefied /
## Strong-Gravity extreme regimes. Decoded purely from audited Rust CLI outputs.

const TAB_LABELS := ["Schlieren CFD", "Mic Array", "Credibility & UQ", "Extremes"]
const CLI_BY_TAB := [
	"fart field schlieren --case sod-shock-tube --cells 120 --flux hllc --png schlieren.png --force",
	"fart acoustics array --png array.png --force",
	"fart bench sensitivity --samples 64",
	"fart expand pack strong-gravity",
]
const SCHLIEREN_CLIS := [
	"fart field schlieren --case sod-shock-tube --cells 120 --flux hllc --png schlieren.png --force",
	"fart field schlieren --case sod-shock-tube --cells 120 --flux rusanov --png schlieren.png --force",
]

var host: Control
var tab := 0 # 0 = Schlieren CFD, 1 = Mic Array, 2 = Credibility & UQ, 3 = Extremes
var sch_idx := 0 # 0 = HLLC, 1 = Rusanov
var model_idx := 0
var sch_textures: Array[ImageTexture] = []
var array_texture: ImageTexture = null

func _decode_png_texture(b64: String) -> ImageTexture:
	if b64.is_empty():
		return null
	var raw := Marshalls.base64_to_raw(b64)
	if raw.is_empty():
		return null
	var img := Image.new()
	if img.load_png_from_buffer(raw) != OK or img.get_width() <= 0 or img.get_height() <= 0:
		return null
	return ImageTexture.create_from_image(img)

func setup(studio: Control) -> bool:
	host = studio
	var enc = host.enclosure
	if enc == null or enc.schlieren.size() != 2 or enc.acoustics_array.is_empty() or enc.credibility.is_empty() or enc.sensitivity.is_empty() or enc.extremes.is_empty():
		push_error("Missing Wave J analyze visuals in enclosure.json; rebuild with scripts/prepare_desktop.py")
		return false

	sch_textures.clear()
	for entry in enc.schlieren:
		var d: Dictionary = entry if entry is Dictionary else {}
		var tex := _decode_png_texture(str(d.get("png_base64", "")))
		if tex == null:
			push_error("Failed to decode Schlieren PNG from enclosure.json")
			return false
		sch_textures.append(tex)
	array_texture = _decode_png_texture(str(enc.acoustics_array.get("png_base64", "")))
	if array_texture == null:
		push_error("Failed to decode Acoustics Array PNG from enclosure.json")
		return false

	for ti in TAB_LABELS.size():
		studio._btn("ana_t" + str(ti), TAB_LABELS[ti], Rect2(40, 152 + ti * 46, 260, 38), select_tab.bind(ti))
		studio.controls["ana_t" + str(ti)].accessibility_name = "Switch Analyze Lab visual to " + TAB_LABELS[ti]

	studio._btn("ana_sch0", "HLLC Flux", Rect2(40, 360, 126, 36), select_schlieren.bind(0))
	studio.controls.ana_sch0.add_theme_font_size_override("font_size", 13)
	studio.controls.ana_sch0.accessibility_name = "Select HLLC flux Sod shock tube Schlieren"
	studio._btn("ana_sch1", "Rusanov Flux", Rect2(174, 360, 126, 36), select_schlieren.bind(1))
	studio.controls.ana_sch1.add_theme_font_size_override("font_size", 13)
	studio.controls.ana_sch1.accessibility_name = "Select Rusanov flux Sod shock tube Schlieren"

	studio._btn("ana_mod_prev", "< Prev Model", Rect2(40, 360, 126, 36), step_model.bind(-1))
	studio.controls.ana_mod_prev.add_theme_font_size_override("font_size", 12)
	studio.controls.ana_mod_prev.accessibility_name = "Select previous model in NASA-STD-7009B credibility table"
	studio._btn("ana_mod_next", "Next Model >", Rect2(174, 360, 126, 36), step_model.bind(1))
	studio.controls.ana_mod_next.add_theme_font_size_override("font_size", 12)
	studio.controls.ana_mod_next.accessibility_name = "Select next model in NASA-STD-7009B credibility table"

	studio._btn("ana_copy", "Copy CLI", Rect2(40, 494, 260, 38), copy_cli)
	studio.controls.ana_copy.accessibility_name = "Copy CLI command for current Analyze visual"
	return true

func select_tab(next_tab: int) -> void:
	tab = clampi(next_tab, 0, TAB_LABELS.size() - 1)
	if host:
		if host.has_method("_announce"):
			host._announce("Analyze visual: " + TAB_LABELS[tab])
		host._sync()

func select_schlieren(idx: int) -> void:
	var n: int = host.enclosure.schlieren.size() if host else 0
	if n <= 0:
		return
	sch_idx = clampi(idx, 0, n - 1)
	tab = 0
	if host:
		var lbl := str(host.enclosure.schlieren[sch_idx].get("short_label", "Schlieren"))
		if host.has_method("_announce"):
			host._announce("Selected Schlieren flux: " + lbl)
		host._sync()

func step_model(delta: int) -> void:
	var models: Array = host.enclosure.credibility.get("models", []) if host else []
	if models.is_empty():
		return
	model_idx = posmod(model_idx + delta, models.size())
	tab = 2
	if host:
		var mid := str(models[model_idx].get("model_id", "model"))
		if host.has_method("_announce"):
			host._announce("Credibility model: " + mid)
		host._sync()

func safe_cli() -> String:
	if tab == 0:
		return SCHLIEREN_CLIS[clampi(sch_idx, 0, SCHLIEREN_CLIS.size() - 1)]
	return CLI_BY_TAB[clampi(tab, 0, CLI_BY_TAB.size() - 1)]

func copy_cli() -> void:
	var cmd := safe_cli()
	DisplayServer.clipboard_set(cmd)
	if host:
		host.status = cmd + "   copied"
		host.queue_redraw()

func control_visible(id: String) -> bool:
	if id in ["ana_t0", "ana_t1", "ana_t2", "ana_t3", "ana_copy"]:
		return true
	if tab == 0 and id in ["ana_sch0", "ana_sch1"]:
		return true
	if tab == 2 and id in ["ana_mod_prev", "ana_mod_next"]:
		return true
	return false

func control_active(id: String) -> bool:
	if id == "ana_t" + str(tab):
		return true
	if tab == 0 and id == "ana_sch" + str(sch_idx):
		return true
	return false

func sync_controls(s) -> void:
	if s.controls.has("ana_copy"):
		s.controls.ana_copy.accessibility_name = "Copy CLI: " + safe_cli()

func _sci(v: float) -> String:
	return String.num_scientific(v)

func _bar(s, x: float, y: float, max_w: float, frac: float, h: float, col: Color) -> void:
	s.draw_rect(Rect2(x, y, max_w, h), s.soft)
	s.draw_rect(Rect2(x, y, maxf(4.0, max_w * clampf(frac, 0.0, 1.0)), h), col)

func draw(s) -> void:
	s.draw_line(Vector2(324, 78), Vector2(324, 750), s.faint)
	s._text(42, 130, "Analyze Lab", 22, s.ink, true)
	s._text(42, 434, "Mode: " + TAB_LABELS[tab], 13, s.ink, true)
	s._text(42, 566, "Visual Provenance:", 13, s.ink, true)
	s._text(42, 592, "100% pure-Rust solver output.", 12, s.muted)
	s._text(42, 612, "PNGs decoded directly from", 12, s.muted)
	s._text(42, 632, "fart CLI byte streams (Cividis).", 12, s.muted)
	s._text(42, 668, "No empirical claim implied.", 12, s.muted)

	match tab:
		0: _draw_schlieren(s)
		1: _draw_array(s)
		2: _draw_credibility_uq(s)
		3: _draw_extremes(s)

func _draw_schlieren(s) -> void:
	var enc = s.enclosure
	var sev: Dictionary = enc.schlieren[clampi(sch_idx, 0, enc.schlieren.size() - 1)]
	var tex: ImageTexture = sch_textures[clampi(sch_idx, 0, sch_textures.size() - 1)]
	var flux_lbl := str(sev.get("short_label", "HLLC"))
	var nx := int(sev.get("nx", 120))
	var ny := int(sev.get("ny", 48))
	var max_grad := float(sev.get("max_gradient", 0.0))
	var peak_x := float(sev.get("peak_gradient_x", 0.0))
	var peaks_arr: Array = sev.get("detected_peaks", [])
	var time_s := float(sev.get("time_s", 0.2))

	s._box(348, 102, 892, 356)
	s._text(372, 136, "Euler Numerical Schlieren   /   Sod Shock Tube (%s)" % flux_lbl, 20, s.ink, true)
	s._text(372, 160, "Grid %dx%d · t = %.2f s · Max |∇ρ| = %.3f · Peak x/L = %.3f · %d gradient peaks (%s)" % [nx, ny, time_s, max_grad, peak_x, peaks_arr.size(), str(sev.get("colormap", "cividis"))], 13, s.accent, true)
	if tex != null:
		s.draw_texture_rect(tex, Rect2(372, 178, 844, 210), false)
	s._text(372, 412, "Provenance: %s   ·   PNG SHA-256: %s" % [str(sev.get("feature_provenance", "")), str(sev.get("png_sha256", "")).left(32)], 12, s.ink)
	s._text(372, 434, "x=0 (high pressure left) -> x=1 (low pressure right): rarefaction fan, contact discontinuity, right-moving shock.", 12, s.muted)

	s._box(348, 474, 892, 276)
	s._text(372, 506, "Conservative Finite-Volume Solver Benchmarks", 16, s.ink, true)
	var bms: Array = enc.field_benchmarks
	for bi in mini(bms.size(), 2):
		var bm: Dictionary = bms[bi]
		var bx := 372.0 + float(bi) * 430.0
		var name_s := str(bm.get("benchmark", ""))
		var ok := bool(bm.get("passed", false))
		var col_ok: Color = s.accent if ok else s.ink
		s.draw_style_box(s._style(s.paper, s.faint, 10, 1), Rect2(bx, 524, 414, 170))
		s._text(bx + 16, 552, name_s.to_upper(), 14, s.ink, true)
		s._text(bx + 324, 552, "PASSED" if ok else "CHECK", 12, col_ok, true)
		s._text(bx + 16, 580, "Flux: %s  ·  Cells: %d  ·  Steps: %d" % [str(bm.get("flux", "hllc")).to_upper(), int(bm.get("cells", 0)), int(bm.get("time_steps", 0))], 13, s.muted)
		s._text(bx + 16, 608, "L1 density error (%s): %s" % [str(bm.get("error_metric_kind", "")).left(20), _sci(float(bm.get("l1_error", 0.0)))], 13, s.ink)
		s._text(bx + 16, 634, "Mass rel err: %s" % _sci(float(bm.get("mass_conservation_rel_err", 0.0))), 13, s.accent, true)
		s._text(bx + 16, 660, "Energy rel err: %s" % _sci(float(bm.get("energy_conservation_rel_err", 0.0))), 13, s.ink)
	s._text(372, 728, "CLI: " + safe_cli(), 12, s.accent, true)

func _draw_array(s) -> void:
	var aa: Dictionary = s.enclosure.acoustics_array
	s._box(348, 102, 892, 366)
	s._text(372, 136, "Phased Microphone Array   /   DAS & Cross-Spectral Matrix", 20, s.ink, true)
	if array_texture != null:
		s.draw_texture_rect(array_texture, Rect2(372, 158, 286, 286), false)

	var ap := float(aa.get("aperture_diameter_m", 0.8))
	var lam := float(aa.get("wavelength_m", 0.1716))
	var ray := float(aa.get("rayleigh_resolution_m", 0.333))
	var das_e := float(aa.get("das_error_m", 0.0))
	var csm_e := float(aa.get("csm_error_m", 0.0))
	var das_xy: Array = aa.get("das_peak_xy_m", [0.0, 0.0])
	var csm_xy: Array = aa.get("csm_peak_xy_m", [0.0, 0.0])

	s._text(684, 178, "Aperture D = %.2f m   ·   λ = %.4f m" % [ap, lam], 15, s.ink, true)
	s._text(684, 210, "Rayleigh diffraction limit: %.3f m" % ray, 14, s.muted)
	s._text(684, 246, "DAS peak (m): (%.3f, %.3f)   ·   Error: %s m" % [float(das_xy[0]) if das_xy.size() > 0 else 0.0, float(das_xy[1]) if das_xy.size() > 1 else 0.0, _sci(das_e)], 14, s.accent, true)
	s._text(684, 278, "CSM peak (m): (%.3f, %.3f)   ·   Error: %s m" % [float(csm_xy[0]) if csm_xy.size() > 0 else 0.0, float(csm_xy[1]) if csm_xy.size() > 1 else 0.0, _sci(csm_e)], 14, s.accent, true)
	s._text(684, 322, "Array elements: 9 synthetic free-field microphones", 13, s.ink)
	s._text(684, 350, "Schema: %s" % str(aa.get("schema", "")), 12, s.muted)
	s._text(684, 378, "PNG SHA-256: %s" % str(aa.get("png_sha256", "")).left(36), 11, s.muted)

	s._box(348, 484, 892, 266)
	s._text(372, 514, "Per-Microphone Sound Pressure Level & Distance", 16, s.ink, true)
	var readings: Array = aa.get("readings", [])
	for ri in mini(readings.size(), 9):
		var rd: Dictionary = readings[ri]
		var col_i := ri % 3
		var row_i := floori(float(ri) / 3.0)
		var rx := 372.0 + float(col_i) * 286.0
		var ry := 536.0 + float(row_i) * 44.0
		var spl := float(rd.get("spl_db", 68.0))
		s._text(rx, ry + 14, "Mic %d: %.2f dB (r=%.2f m)" % [int(rd.get("index", ri)), spl, float(rd.get("distance_m", 1.5))], 12, s.ink)
		_bar(s, rx, ry + 20, 250.0, (spl - 60.0) / 15.0, 10, s.accent)
	s._text(372, 696, "Non-claim: %s" % str(aa.get("nonclaim", "")).left(102), 12, s.ink, true)
	s._text(372, 728, "CLI: " + safe_cli(), 12, s.accent, true)

func _draw_credibility_uq(s) -> void:
	var cred: Dictionary = s.enclosure.credibility
	var models: Array = cred.get("models", [])
	var mod: Dictionary = models[clampi(model_idx, 0, models.size() - 1)] if not models.is_empty() else {}
	var factors: Array = mod.get("factors", [])

	s._box(348, 102, 892, 356)
	s._text(372, 134, "NASA-STD-7009B Self-Assessment   /   Model %d of %d" % [model_idx + 1, models.size()], 20, s.ink, true)
	s._text(372, 162, "%s  (%s)" % [str(mod.get("model_id", "")), str(mod.get("version", ""))], 14, s.accent, true)
	for fi in mini(factors.size(), 8):
		var fac: Dictionary = factors[fi]
		var col_i := fi % 2
		var row_i := floori(float(fi) / 2.0)
		var fx := 372.0 + float(col_i) * 432.0
		var fy := 196.0 + float(row_i) * 44.0
		var level := str(fac.get("level_claimed", ""))
		var col_l: Color = s.muted if level == "none" else (s.accent if level.begins_with("high") else s.ink)
		s._text(fx, fy, "%s (%s): %s" % [str(fac.get("factor", "")), str(fac.get("side", "")), level], 13, col_l, true)
		s._text(fx, fy + 18, str(fac.get("evidence_pointer", "")).left(54), 11, s.muted)
	s._text(372, 386, "Gap note (Validation): None/synthetic-only until instrumented mechanical/physical data exists.", 12, s.ink)
	s._text(372, 412, "Disclaimer: %s" % str(cred.get("disclaimer", "")).left(104), 12, s.muted)

	var sens: Dictionary = s.enclosure.sensitivity
	var indices: Array = sens.get("indices", [])
	s._box(348, 474, 892, 276)
	s._text(372, 504, "Global Sobol Sensitivity (%s, N=%d, %d evals)" % [str(sens.get("observable", "clock-log")), int(sens.get("base_samples_n", 64)), int(sens.get("total_evaluations", 384))], 16, s.ink, true)
	for ii in mini(indices.size(), 4):
		var row: Dictionary = indices[ii]
		var iy := 536.0 + float(ii) * 34.0
		var pname := str(row.get("parameter", ""))
		var s1 := float(row.get("first_order_s", 0.0))
		var st := float(row.get("total_order_st", 0.0))
		s._text(372, iy + 12, pname, 13, s.ink, true)
		_bar(s, 512, iy, 360, st, 8, s.accent)
		_bar(s, 512, iy + 10, 360, s1, 8, s.ink)
		s._text(886, iy + 12, "S1=%.3f   ST=%.3f   DGSM<=%.2f" % [s1, st, float(row.get("dgsm_upper_bound", 0.0))], 12, s.ink)
	s._text(372, 686, "Legend: Top bar = Total-order ST · Bottom bar = First-order S1   |   Sum S1=%.3f, Sum ST=%.3f" % [float(sens.get("sum_first_order", 0.0)), float(sens.get("sum_total_order", 0.0))], 12, s.muted)
	s._text(372, 710, "Identifiability: %s" % str(sens.get("identifiability_note", "")).left(100), 12, s.accent, true)
	s._text(372, 734, "CLI: " + safe_cli(), 12, s.muted)

func _draw_extremes(s) -> void:
	var rare: Dictionary = s.enclosure.extremes.get("rarefied", {})
	var grav: Dictionary = s.enclosure.extremes.get("strong_gravity", {})

	s._box(348, 102, 892, 294)
	s._text(372, 136, "Rarefied Gas Dynamics   /   Knudsen Slip-Flow Regime", 20, s.ink, true)
	var kn := float(rare.get("knudsen_number", 0.0))
	var slip := float(rare.get("maxwell_slip_multiplier", 1.0))
	var tj := float(rare.get("temperature_jump_factor", 1.0))
	var corr := float(rare.get("corrected_conductance_m3_s", 0.0))
	var rel := float(rare.get("relative_conductance_correction", 0.0))
	s._text(372, 174, "Mode: %s   ·   Regime: %s   ·   Knudsen Kn = %.4f" % [str(rare.get("mode", "")), str(rare.get("regime", "")), kn], 15, s.accent, true)
	s._text(372, 208, "Maxwell velocity-slip multiplier: %.4fx  (+%.1f%% conductance correction)" % [slip, rel * 100.0], 14, s.ink)
	s._text(372, 238, "Temperature-jump factor: %.6f   ·   Corrected conductance: %s m³/s" % [tj, _sci(corr)], 14, s.ink)
	_bar(s, 372, 274, 520, clampf(kn / 0.1, 0.04, 1.0), 16, s.accent)
	s._text(908, 287, "Slip boundary band (0.001 < Kn < 0.1)", 12, s.muted)
	s._text(372, 344, "Schema: %s" % str(rare.get("schema", "")), 12, s.muted)
	s._text(372, 368, "CLI: fart expand pack rarefied", 12, s.ink)

	s._box(348, 412, 892, 338)
	s._text(372, 446, "Strong-Gravity Regime   /   Schwarzschild Equivalence Principle", 20, s.ink, true)
	var m_sol := float(grav.get("mass_solar", 0.0))
	var r_rs := float(grav.get("r_over_rs", 0.0))
	var alpha := float(grav.get("redshift_alpha", 1.0))
	var z_sh := float(grav.get("gravitational_redshift_z", 0.0))
	var d_hz := float(grav.get("distant_freq_hz", 0.0))
	var d_dur := float(grav.get("distant_duration_s", 0.0))
	var tidal := float(grav.get("tidal_acceleration_m_s2", 0.0))
	s._text(372, 484, "Source mass: %s M_sun   ·   r / r_s = %.1f   ·   Status: %s" % [_sci(m_sol), r_rs, str(grav.get("status", ""))], 15, s.accent, true)
	s._text(372, 518, "Lapse α = √(1 - r_s/r) = %.6f   ·   Gravitational redshift z = %.6f" % [alpha, z_sh], 14, s.ink)
	s._text(372, 548, "Distant-observer frequency: %.2f Hz   ·   Dilated duration: %.4f s" % [d_hz, d_dur], 14, s.ink)
	s._text(372, 578, "Tidal acceleration: %s m/s²   ·   Tidal gradient refused: %s" % [_sci(tidal), "Yes" if bool(grav.get("tidal_refused", false)) else "No"], 13, s.muted)
	s._text(372, 620, "Distant audio SHA-256: %s" % str(grav.get("distant_audio_sha256", "")).left(48), 11, s.muted)
	s._text(372, 666, "Boundary: %s" % str(grav.get("boundary_note", "")).left(104), 12, s.ink)
	s._text(372, 704, "Local SHA-256: %s" % str(grav.get("local_audio_sha256", "")).left(48), 11, s.muted)
	s._text(372, 730, "CLI: " + safe_cli(), 12, s.accent, true)
