"""Freeze matched quick reports, voices and waveform envelopes for the native lab."""
# No UI computations are needed to check the full response surface.
import base64
import hashlib
from itertools import product
import json
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave
import bench_audit


def capture(binary, folder, level):
    path = folder / f"experiment-{level}.wav"
    args = [binary, "quick", "--preset", str(level), "--format", "json", "--wav", path]
    report = json.loads(subprocess.check_output(args))
    if hashlib.sha256(path.read_bytes()).hexdigest() != report["wav_sha256"]:
        raise ValueError("Audio and record disagree")
    with wave.open(str(path)) as stream:
        if (stream.getnchannels(), stream.getsampwidth(), stream.getframerate()) != (1, 2, 48000):
            raise ValueError("Expected mono 48 kHz PCM16")
        pcm = stream.readframes(stream.getnframes())
    samples = [abs(x[0]) / 32768 for x in struct.iter_unpack("<h", pcm)]
    edges = [i * len(samples) // 256 for i in range(257)]
    peaks = [round(max(samples[a:b]), 6) for a, b in zip(edges, edges[1:])]
    if not report["milestones"] or not report["milestones"]["t_99_s"]:
        raise ValueError("Incomplete release")
    return {"report": report, "peaks": peaks, "pcm": base64.b64encode(pcm).decode("ascii")}




def case_tree(binary):
    """Retain each public prefix once. Reject any replay ambiguity."""
    nodes = {}
    for moves in product(["ack", "silent"], ["flow", "mass"], *(3 * [["tank", "port"]])):
        stream = subprocess.check_output([binary, "dock", "--jsonl"],
                                         input=("\n".join(moves)+"\n").encode())
        for i, line in enumerate(stream.splitlines()):
            node = json.loads(line)
            key = "/".join(moves[:i])
            data = json.dumps(node["evidence"], separators=(",", ":"), sort_keys=True)
            if hashlib.sha256(data.encode()).hexdigest() != node["evidence_sha256"]:
                raise ValueError("Mismatched observation")
            if nodes.setdefault(key, node) != node:
                raise ValueError("Observation depends on future actions")
    if len(nodes) != 63:
        raise ValueError("Incomplete decision tree")
    return nodes


def bench(binary, folder, index, setting):
    path = folder / f"bench-{index}.wav"
    report = json.loads(subprocess.check_output([binary, "bench", *map(str, setting), "--wav", path]))
    raw = path.read_bytes()
    if hashlib.sha256(raw).hexdigest() != report["wav_sha256"]:
        raise ValueError("Unmatched sample record")
    if len(raw) != 44 + 2 * report["samples"] or report["sample_rate_hz"] != 48000:
        raise ValueError("Unexpected PCM format")
    report["pcm"] = base64.b64encode(raw[44:]).decode("ascii")
    bins = bytes(report.pop("spectrum_dbfs_plus_80"))
    if len(bins) != 96 * 64 or max(bins) > 80:
        raise ValueError("Invalid spectrum")
    report["spectrum"] = base64.b64encode(bins).decode("ascii")
    return report


def designer(binary, folder):
    axes = [[100,200,350],[0.65,1,2],[930,2000],[75,150,310],
            [32,72,144],[0.025,0.12],[0,3000,8849]]
    rows = []
    for i, setting in enumerate(product(*axes)):
        path = folder / f"reed-{i}.wav"
        row = json.loads(subprocess.check_output(
            [binary, "bench", "design", *map(str, setting), "--wav", path]))
        raw = path.read_bytes()
        path.unlink()
        if (row["inputs"] != list(setting) or hashlib.sha256(raw).hexdigest() != row["wav_sha256"]
                or len(raw) != 44 + 2 * row["samples"] or row["sample_rate_hz"] != 48000
                or len(row["displacements_um"]) != (row["samples"]+11)//12):
            raise ValueError("Unmatched valve record")
        row["pcm"] = base64.b64encode(raw[44:]).decode("ascii")
        pairs = row.pop("displacements_um")
        row["motion"] = base64.b64encode(b"".join(struct.pack("<hh", *p) for p in pairs)).decode("ascii")
        rows.append(row)
    if not any(r["summit_goal"] for r in rows):
        raise ValueError("No reachable summit design")
    return {"axes": axes, "runs": rows}


def enclosure_bundle(binary):
    """Freeze synchronized 3.0 Native Enclosure frames, worlds, multiverse constants, and physics soundboard."""
    mode_names = [
        "reference",
        "tiled-chamber",
        "no-occurrence",
        "chill",
        "broadcast",
        "freestyle",
        "campaign",
    ]
    world_ids = [
        "earth-sea-level",
        "everest-8849m",
        "mars-jezero",
        "titan-surface",
        "venus-55km",
        "moon-vacuum",
        "iss-cabin",
    ]
    modes = []
    for name in mode_names:
        frame = json.loads(
            subprocess.check_output([binary, "enclosure", "inspect", "--mode", name], timeout=60)
        )
        if name == "no-occurrence" and (frame.get("spatial_room_active") or frame.get("audio_active")):
            raise ValueError("no-occurrence enclosure fabricated room or audio")
        if not frame.get("captions") or not frame.get("accessibility_tree"):
            raise ValueError(f"enclosure mode {name} missing captions or accessibility_tree")
        frame["cli_mode"] = name
        modes.append(frame)
    worlds = []
    for wid in world_ids:
        ev = json.loads(subprocess.check_output([binary, "profile", "eval", wid], timeout=60))
        if wid == "moon-vacuum" and not ev.get("physics", {}).get("vacuum_silence"):
            raise ValueError("moon-vacuum must enforce vacuum_silence")
        if not ev.get("world", {}).get("display_name"):
            raise ValueError(f"world {wid} missing display_name")
        worlds.append(ev)
    mach_area = json.loads(
        subprocess.check_output([binary, "calc", "roots", "2.0", "--gamma", "1.4"], timeout=60)
    )
    if mach_area.get("branch_count") != 2:
        raise ValueError("expected dual Mach-area branches")

    # 8 curated universes (Earth CODATA SI default first) + 4 custom constant boundary probes
    universe_cmds = [
        ("earth-standard", "Earth SI", ["universe", "eval", "earth-standard"]),
        ("mars-jezero", "Mars Jezero", ["universe", "eval", "mars-jezero"]),
        ("moon-vacuum", "Moon Vac", ["universe", "eval", "moon-vacuum"]),
        ("titan-cryo", "Titan Cryo", ["universe", "eval", "titan-cryo"]),
        ("cern-lhc-beamline", "CERN LHC", ["universe", "eval", "cern-lhc-beamline"]),
        ("gamow-low-c", "Slow Light c", ["universe", "eval", "gamow-low-c", "--overpressure-pa", "50000"]),
        ("heavy-gravity-super-earth", "High-G 10x", ["universe", "eval", "heavy-gravity-super-earth"]),
        ("hot-boltzmann-2x", "Hot kB 2x", ["universe", "eval", "hot-boltzmann-2x"]),
        ("custom-causal-c200", "c=200 Causal!", ["universe", "eval", "earth-standard", "--c", "200"]),
        ("custom-kb-4x", "4x kB Hyper", ["universe", "eval", "earth-standard", "--kb", "5.522596e-23"]),
        ("custom-g-100x", "100x G (50g)", ["universe", "eval", "earth-standard", "--g", "6.6743e-9", "--gravity", "490"]),
        ("custom-quantum-h", "Quantum h!", ["universe", "eval", "earth-standard", "--h", "1e-30", "--ambient-k", "1.0", "--ambient-pa", "500000", "--overpressure-pa", "100000"]),
    ]
    universes = []
    for key, short_label, args in universe_cmds:
        uev = json.loads(subprocess.check_output([binary, *args], timeout=60))
        uev["short_label"] = short_label
        uev["cli_example"] = "fart " + " ".join(args)
        universes.append(uev)
    if not universes[0].get("validity", {}).get("continuum_solver_valid"):
        raise ValueError("earth-standard universe must be continuum valid")
    if universes[4].get("validity", {}).get("continuum_solver_valid"):
        raise ValueError("cern-lhc-beamline must withhold continuum solver")
    if universes[5].get("dimensionless_groups", {}).get("relativistic_regime") != "relativistic-correction-required":
        raise ValueError("gamow-low-c must flag relativistic-correction-required")
    if universes[8].get("dimensionless_groups", {}).get("relativistic_regime") != "causality-violation":
        raise ValueError("c=200 custom universe must flag causality-violation")
    if universes[11].get("validity", {}).get("continuum_solver_valid"):
        raise ValueError("quantum-degenerate custom universe must withhold continuum solver")

    soundboard = json.loads(subprocess.check_output([binary, "universe", "soundboard"], timeout=120))
    if soundboard.get("count") != 6 or len(soundboard.get("presets", [])) != 6:
        raise ValueError("expected 6 real-physics soundboard presets")
    for p in soundboard["presets"]:
        if not p.get("pcm_base64") or len(p.get("waveform_peaks", [])) != 64:
            raise ValueError(f"soundboard preset {p.get('id')} missing pcm_base64 or 64 waveform_peaks")

    voices = json.loads(subprocess.check_output([binary, "universe", "voices"], timeout=120))
    if voices.get("count") != 5 or len(voices.get("voices", [])) != 5:
        raise ValueError("expected 5 real-physics planetary acoustic voices")
    moon_voice = next((v for v in voices["voices"] if v.get("id") == "moon-vacuum"), None)
    if not moon_voice or not moon_voice.get("vacuum_silence") or moon_voice.get("radiated_rms_pa") != 0.0:
        raise ValueError("moon-vacuum voice must enforce exact zero-radiation silence")

    gases_doc = json.loads(subprocess.check_output([binary, "universe", "gases"], timeout=120))
    gases = gases_doc.get("gases", [])
    if gases_doc.get("count") != 5 or len(gases) != 5:
        raise ValueError("expected 5 real-gas acoustic voices from `fart universe gases`")
    for g in gases:
        if not g.get("pcm_base64") or len(g.get("waveform_peaks", [])) != 64:
            raise ValueError(f"gas voice {g.get('id')} missing pcm_base64 or 64 waveform_peaks")

    # 8 De Laval converging-diverging aerospace/cryogenic nozzles + 3 orbital Hohmann benchmarks
    nozzle_specs = [
        ("earth-bench-de-laval", "Earth Micro"),
        ("shock-inside-bell", "Normal Shock!"),
        ("sea-level-methalox-booster", "SL Methalox"),
        ("vacuum-methalox-upper", "Vac Methalox"),
        ("iss-cold-gas-rcs", "ISS Cold N2"),
        ("mars-isru-co2-jet", "Mars CO2"),
        ("nuclear-thermal-h2", "Nuclear H2"),
        ("cern-cryo-he-venturi", "CERN Cryo He"),
    ]
    nozzles = []
    for nid, short_label in nozzle_specs:
        nev = json.loads(subprocess.check_output([binary, "propulsion", "nozzle", nid], timeout=60))
        nev["short_label"] = short_label
        nozzles.append(nev)
    if nozzles[1].get("regime", {}).get("id") != "shock-inside-nozzle":
        raise ValueError("shock-inside-bell must solve in shock-inside-nozzle regime")
    if nozzles[3].get("performance", {}).get("specific_impulse_s", 0) < 350.0:
        raise ValueError("vacuum-methalox-upper must achieve vacuum Isp > 350 s")

    missions_orb = [
        json.loads(subprocess.check_output([binary, "propulsion", "mission", "silt-moonlet", "--dry-kg", "0.004", "--prop-kg", "0.0001", "--isp", "60"], timeout=60)),
        json.loads(subprocess.check_output([binary, "propulsion", "mission", "mars", "--dry-kg", "12000", "--prop-kg", "28000", "--isp", "365", "--thrust-n", "600000"], timeout=60)),
        json.loads(subprocess.check_output([binary, "propulsion", "mission", "earth", "--dry-kg", "10000", "--prop-kg", "30000", "--isp", "380", "--thrust-n", "1000000"], timeout=60)),
    ]

    nozzle_sweep = json.loads(
        subprocess.check_output([binary, "propulsion", "sweep", "shock-inside-bell", "--steps", "9"], timeout=60)
    )
    if nozzle_sweep.get("step_count") != 9 or len(nozzle_sweep.get("frames", [])) != 9:
        raise ValueError("expected 9 frames in nozzle pressure-ratio sweep")

    launch_specs = [
        ("earth-leo-two-stage", "Earth LEO 2-Stg"),
        ("mars-ascent-vehicle", "Mars Ascent MAV"),
        ("lunar-ascent-stage", "Lunar Ascent"),
        ("silt-seed-hopper", "Silt Hopper"),
    ]
    launches = []
    for vid, short_label in launch_specs:
        lev = json.loads(subprocess.check_output([binary, "propulsion", "launch", vid], timeout=60))
        if not lev.get("orbit", {}).get("orbit_achieved"):
            raise ValueError(f"launch vehicle {vid} failed to achieve orbit")
        lev["short_label"] = short_label
        launches.append(lev)

    transfer_specs = [
        ("earth", "mars", "Earth -> Mars"),
        ("earth", "venus", "Earth -> Venus"),
    ]
    transfers = []
    for src, dst, short_label in transfer_specs:
        tev = json.loads(subprocess.check_output([binary, "propulsion", "transfer", src, dst], timeout=60))
        if len(tev.get("porkchop", {}).get("cells", [])) != 81:
            raise ValueError(f"transfer {src}->{dst} missing 9x9 porkchop grid")
        tev["short_label"] = short_label
        transfers.append(tev)

    escape_specs = [
        ("Earth Cold-Gas", ["mission", "escape-earth", "--variant", "cold-gas"]),
        ("Earth Methalox", ["mission", "escape-earth", "--variant", "methalox"]),
        ("Earth Nuclear H2", ["mission", "escape-earth", "--variant", "ntr-h2"]),
        ("Moon Cold-Gas", ["mission", "escape-earth", "--variant", "cold-gas", "--origin", "moon"]),
        ("Mars Methalox", ["mission", "escape-earth", "--variant", "methalox", "--origin", "mars"]),
    ]
    escape_missions = []
    for short_label, args in escape_specs:
        ev = json.loads(subprocess.check_output([binary, *args], timeout=60))
        if not isinstance(ev.get("ascent_orbit_achieved"), bool) or len(str(ev.get("physics_sha256", ""))) != 64:
            raise ValueError(f"invalid escape-earth payload for {short_label}")
        ev["short_label"] = short_label
        ev["cli_example"] = "fart " + " ".join(args)
        escape_missions.append(ev)

    what_if_specs = [
        ("containment", "Containment Tank"),
        ("15kt", "15 kt Equivalent"),
        ("planet-binding", "Planet Binding"),
    ]
    what_if_missions = []
    for mid, short_label in what_if_specs:
        args = ["mission", "run", mid]
        wv = json.loads(subprocess.check_output([binary, *args], timeout=60))
        if not wv.get("verdict") or len(str(wv.get("physics_sha256", ""))) != 64:
            raise ValueError(f"invalid what-if payload for {mid}")
        wv["short_label"] = short_label
        wv["cli_example"] = "fart " + " ".join(args)
        what_if_missions.append(wv)

    with TemporaryDirectory() as img_tmp:
        img_dir = Path(img_tmp)
        schlieren = []
        for flux_id, short_label in [("hllc", "HLLC Flux"), ("rusanov", "Rusanov Flux")]:
            out_png = img_dir / f"sod_{flux_id}.png"
            args = ["field", "schlieren", "--case", "sod-shock-tube", "--cells", "120", "--flux", flux_id, "--png", str(out_png), "--force"]
            sev = json.loads(subprocess.check_output([binary, *args], timeout=60))
            png_raw = out_png.read_bytes()
            if len(png_raw) != sev.get("png_bytes"):
                raise ValueError(f"schlieren PNG size mismatch for {flux_id}")
            sev["short_label"] = short_label
            sev["cli_example"] = f"fart field schlieren --case sod-shock-tube --cells 120 --flux {flux_id} --png schlieren.png --force"
            sev["png_base64"] = base64.b64encode(png_raw).decode("ascii")
            schlieren.append(sev)

        field_benchmarks = [
            json.loads(subprocess.check_output([binary, "field", "benchmark", "--name", "sod-shock-tube"], timeout=60)),
            json.loads(subprocess.check_output([binary, "field", "benchmark", "--name", "axisymmetric-puff"], timeout=60)),
        ]

        arr_png = img_dir / "array.png"
        acoustics_array = json.loads(
            subprocess.check_output([binary, "acoustics", "array", "--png", str(arr_png), "--force"], timeout=60)
        )
        arr_raw = arr_png.read_bytes()
        if len(arr_raw) != acoustics_array.get("png_bytes"):
            raise ValueError("acoustics array PNG size mismatch")
        acoustics_array["png_base64"] = base64.b64encode(arr_raw).decode("ascii")
        acoustics_array["cli_example"] = "fart acoustics array --png array.png --force"

    credibility = json.loads(subprocess.check_output([binary, "model", "credibility"], timeout=60))
    sensitivity = json.loads(subprocess.check_output([binary, "bench", "sensitivity", "--samples", "64"], timeout=60))
    extremes = {
        "rarefied": json.loads(subprocess.check_output([binary, "expand", "pack", "rarefied"], timeout=60)),
        "strong_gravity": json.loads(subprocess.check_output([binary, "expand", "pack", "strong-gravity"], timeout=60)),
    }

    return {
        "modes": modes,
        "worlds": worlds,
        "mach_area": mach_area,
        "universes": universes,
        "soundboard": soundboard,
        "voices": voices,
        "gases": gases,
        "nozzles": nozzles,
        "nozzle_sweep": nozzle_sweep,
        "launches": launches,
        "transfers": transfers,
        "orbital_missions": missions_orb,
        "escape_missions": escape_missions,
        "what_if_missions": what_if_missions,
        "schlieren": schlieren,
        "field_benchmarks": field_benchmarks,
        "acoustics_array": acoustics_array,
        "credibility": credibility,
        "sensitivity": sensitivity,
        "extremes": extremes,
    }


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("usage: python scripts/prepare_desktop.py <path-to-fart-binary>")
    binary = Path(sys.argv[1]).resolve()
    if not binary.is_file():
        raise SystemExit(f"missing fart executable: {binary}")
    missions = json.loads(subprocess.check_output([binary, "bench", "missions"], timeout=120))
    axes = missions.pop("axes")
    project = Path(__file__).resolve().parents[1] / "native" / "godot"
    with TemporaryDirectory() as tmp:
        (project / "designer.json").write_text(json.dumps(designer(binary, Path(tmp)), separators=(",", ":")), encoding="utf8")
        (project / "enclosure.json").write_text(json.dumps(enclosure_bundle(binary), separators=(",", ":")), encoding="utf8")
        records = [capture(binary, Path(tmp), i) for i in range(1, 6)]
        atlas = [bench(binary, Path(tmp), i, setting) for i, setting in enumerate(product(*axes))]
        for idx, (row, (settings, t99, flow)) in enumerate(zip(atlas, missions.pop("rows"), strict=True)):
            if (settings != [row[k] for k in ("volume_ml", "area_mm2", "cd", "overpressure_pa")]
                    or t99 != row["t99_s"] or flow != row["trace"][0][2]):
                raise ValueError("Mission evidence differs from bench")
            row["grid_index"] = idx
        data = {"axes": axes, "missions": missions, "runs": atlas, "dock": case_tree(binary),
                "audit": bench_audit.verify(atlas), "crossed": bench_audit.crossed(binary)}
        print("Verified bench", data["audit"])
        (project / "bench.json").write_text(json.dumps(data, separators=(",", ":")), encoding="utf8")
        (project / "records.json").write_text(json.dumps(records, separators=(",", ":")), encoding="utf8")
