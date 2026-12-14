"""Play the dock case from public, quantized measurements only."""
import hashlib
import json
from pathlib import Path
import subprocess
import sys


def decide(stage, data, instrument):
    if stage == "predict":
        return "ack" if data["baseline_t99_us"] * data["factor"] <= data["deadline_us"] else "silent"
    if stage == "inspect":
        return instrument
    if stage in ("explain", "vary"):
        s = data["sensor"]
        unchanged = s["reference"] == s["incident"]
        # At fixed pressures and temperature only the area affects initial
        # flow and only volume affects excess mass. Exactly one changed.
        volume_changed = unchanged if s["kind"] == "flow" else not unchanged
        return "tank" if volume_changed else "port"
    if stage == "transfer":
        case = data["transfer"]
        return "tank" if case["flow_ug_s"] == case["reference_flow_ug_s"] else "port"
    raise ValueError(stage)


def play(binary, instrument):
    actions = []
    with subprocess.Popen([binary, "dock", "--jsonl"], stdin=subprocess.PIPE,
                          stdout=subprocess.PIPE, text=True, encoding="utf-8") as proc:
        for expected in ("predict", "inspect", "explain", "vary", "transfer", "review"):
            obs = json.loads(proc.stdout.readline())
            data = obs["evidence"]
            canonical = json.dumps(data, sort_keys=True, separators=(",", ":")).encode()
            if obs["stage"] != expected or hashlib.sha256(canonical).hexdigest() != obs["evidence_sha256"]:
                raise ValueError("Unexpected stage or inconsistent public record")
            if expected == "review":
                break
            move = decide(expected, data, instrument)
            if move not in obs["choices"]:
                raise ValueError("Illegal move")
            actions.append(move)
            print(move, file=proc.stdin, flush=True)
        if proc.wait(timeout=10) != 0 or data["reset"]["t99_us"] != data["baseline_t99_us"]:
            raise ValueError("Reset failed")
        if data["transfer"]["audio"] != "none" or data["transfer"]["observer"] is not None:
            raise ValueError("Observerless boundary failed")
    print(instrument, actions, obs["evidence_sha256"])
    return actions


if __name__ == "__main__":
    binary = Path(sys.argv[1]).resolve()
    flow, mass = (play(binary, kind) for kind in ("flow", "mass"))
    if flow[2:] != mass[2:]:
        raise ValueError("The two instruments disagree")
