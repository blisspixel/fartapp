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


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    axes = [[50,75,100,125,150,175,200], [0.5,0.75,0.9,1,1.2,1.5,2],
            [0.6,0.7,0.8,0.9], [350,930,2000,4200]]
    project = Path(__file__).resolve().parents[1] / "native" / "godot"
    with TemporaryDirectory() as tmp:
        records = [capture(binary, Path(tmp), i) for i in range(1, 6)]
        atlas = [bench(binary, Path(tmp), i, setting) for i, setting in enumerate(product(*axes))]
        data = {"axes": axes, "runs": atlas, "dock": case_tree(binary),
                "audit": bench_audit.verify(atlas), "crossed": bench_audit.crossed(binary)}
        print("Verified bench", data["audit"])
        (project / "bench.json").write_text(json.dumps(data, separators=(",", ":")), encoding="utf8")
        (project / "records.json").write_text(json.dumps(records, separators=(",", ":")), encoding="utf8")
