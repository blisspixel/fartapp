"""Freeze matched quick reports, voices and waveform envelopes for the native lab."""
import base64
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
from tempfile import TemporaryDirectory
import wave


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


if __name__ == "__main__":
    with TemporaryDirectory() as tmp:
        records = [capture(Path(sys.argv[1]).resolve(), Path(tmp), i) for i in range(1, 6)]
    project = Path(__file__).resolve().parents[1] / "native" / "godot"
    (project / "records.json").write_text(json.dumps(records, separators=(",", ":")), encoding="utf8")
