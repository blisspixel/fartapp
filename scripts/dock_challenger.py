"""Play and verify the Pier 9 docking-silence case from public observations only.

Exercises the documented predict -> inspect -> explain -> vary -> transfer -> review
loop via `fart dock --jsonl`, verifies cross-surface retained-account parity across
CLI (`fart dock`), TUI (`fart tui --dock`), and read-only spectator (`fart dock --spectator`),
runs planted negative controls (wrong/confounded reset, wrong explanation/transfer,
observerless literal-audio masquerade, tampered evidence digest, hidden-answer leak,
premature evidence unlock, spectator mutation/illegal choice, and timing-only confounding),
and optionally verifies a post-trial human `evidence_sha256` against the same binary.
"""

import argparse
import copy
import hashlib
import json
from pathlib import Path
import subprocess
import sys

STAGES = ("predict", "inspect", "explain", "vary", "transfer", "review")
FORBIDDEN_LEAK_KEYS = ("answer", "incident_area", "truth", "solution", "seed")
LITERAL_AUDIO_MASQUERADE = frozenset(
    {"recorded", "literal", "literal_sound", "microphone", "wav_capture"}
)


def canonical_evidence_sha256(evidence):
    canonical = json.dumps(evidence, sort_keys=True, separators=(",", ":")).encode("utf-8")
    return hashlib.sha256(canonical).hexdigest()


def validate_observerless_boundary(obs):
    data = obs["evidence"]
    audio = data.get("audio")
    if audio in LITERAL_AUDIO_MASQUERADE:
        raise ValueError(f"Main case masquerades as literal audio: {audio!r}")
    if audio == "diagnostic_sonification" and not str(data.get("sonification_label", "")).strip():
        raise ValueError("Diagnostic sonification missing explicit transformation label")
    if audio != "none" or data.get("source") != "simulated":
        raise ValueError("Main case must declare audio='none' and source='simulated'")
    if "transfer" in data:
        transfer = data["transfer"]
        t_audio = transfer.get("audio")
        if t_audio in LITERAL_AUDIO_MASQUERADE:
            raise ValueError(f"Observerless remote case masquerades as literal audio: {t_audio!r}")
        if t_audio == "diagnostic_sonification" and not str(transfer.get("sonification_label", "")).strip():
            raise ValueError("Remote diagnostic sonification missing explicit transformation label")
        if t_audio != "none" or transfer.get("observer") is not None:
            raise ValueError("Observerless boundary failed")
        if "No observer, recording or sonification." not in obs.get("text", ""):
            raise ValueError("Remote case text missing explicit observerless/no-sonification disclosure")


def validate_observation(obs, expected_stage):
    step = STAGES.index(expected_stage)
    if obs.get("stage") != expected_stage:
        raise ValueError(f"Unexpected stage {obs.get('stage')!r}, expected {expected_stage!r}")
    data = obs["evidence"]
    if canonical_evidence_sha256(data) != obs.get("evidence_sha256"):
        raise ValueError("Inconsistent public record digest")
    serialized = json.dumps(obs, sort_keys=True)
    for key in FORBIDDEN_LEAK_KEYS:
        if key in serialized:
            raise ValueError(f"Hidden-answer token leaked: {key}")
    if ("incident_t99_us" in data) != (step >= 1):
        raise ValueError(f"Premature or missing incident_t99_us at stage {expected_stage}")
    if ("sensor" in data) != (step >= 2):
        raise ValueError(f"Premature or missing sensor at stage {expected_stage}")
    if ("reset" in data) != (step >= 4):
        raise ValueError(f"Premature or missing reset at stage {expected_stage}")
    if ("transfer" in data) != (step >= 4):
        raise ValueError(f"Premature or missing transfer at stage {expected_stage}")
    expected_choices = 0 if step == len(STAGES) - 1 else 2
    if len(obs.get("choices", [])) != expected_choices:
        raise ValueError(f"Unexpected choices count at stage {expected_stage}")
    if step >= 1:
        expected_incident = data["baseline_t99_us"] * data["factor"]
        if abs(data["incident_t99_us"] - expected_incident) > 1:
            raise ValueError("Timing degeneracy broken beyond 1 us rounding bound")
    validate_observerless_boundary(obs)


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


def run_trace_jsonl(binary, moves):
    payload = ("\n".join(moves) + "\n").encode("utf-8")
    proc = subprocess.run(
        [str(binary), "dock", "--jsonl"],
        input=payload,
        capture_output=True,
        timeout=10,
        check=False,
    )
    if proc.returncode != 0:
        raise ValueError(f"dock --jsonl exited {proc.returncode}: {proc.stderr.decode('utf-8', 'replace')}")
    lines = proc.stdout.decode("utf-8").splitlines()
    if len(lines) != len(STAGES):
        raise ValueError(f"Expected {len(STAGES)} observations, got {len(lines)}")
    observations = [json.loads(line) for line in lines]
    for obs, stage in zip(observations, STAGES):
        validate_observation(obs, stage)
    return observations


def validate_terminal_run(observations, actions):
    final_obs = observations[-1]
    data = final_obs["evidence"]
    if data["reset"]["t99_us"] != data["baseline_t99_us"]:
        raise ValueError("Reset failed: docking clock did not return to baseline")
    if data["reset"]["t99_us"] > data["deadline_us"]:
        raise ValueError("Reset failed: docking light stayed silent")
    if "Light on." not in final_obs["text"]:
        raise ValueError("Reset failed: missing Light on confirmation")
    expected_part = decide("explain", data, data["sensor"]["kind"])
    if actions[2] != expected_part:
        raise ValueError(f"Explanation mismatch: recorded {actions[2]!r}, sensor implies {expected_part!r}")
    if actions[3] != expected_part:
        raise ValueError(f"Intervention mismatch: reset {actions[3]!r}, sensor implies {expected_part!r}")
    expected_transfer = decide("transfer", data, data["sensor"]["kind"])
    if actions[4] != expected_transfer:
        raise ValueError(f"Transfer mismatch: recorded {actions[4]!r}, remote flow implies {expected_transfer!r}")


def play(binary, instrument):
    actions = []
    observations = []
    with subprocess.Popen(
        [str(binary), "dock", "--jsonl"],
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        text=True,
        encoding="utf-8",
    ) as proc:
        for expected in STAGES:
            line = proc.stdout.readline()
            if not line:
                raise ValueError(f"Unexpected EOF at stage {expected}")
            obs = json.loads(line)
            validate_observation(obs, expected)
            observations.append(obs)
            if expected == "review":
                break
            move = decide(expected, obs["evidence"], instrument)
            if move not in obs["choices"]:
                raise ValueError("Illegal move")
            actions.append(move)
            print(move, file=proc.stdin, flush=True)
        if proc.wait(timeout=10) != 0:
            raise ValueError("Non-zero exit from dock --jsonl")
    validate_terminal_run(observations, actions)
    return {
        "instrument": instrument,
        "actions": actions,
        "evidence_sha256": observations[-1]["evidence_sha256"],
        "stage_digests": [obs["evidence_sha256"] for obs in observations],
        "observations": observations,
    }


def verify_surface_parity(binary, route):
    payload = ("\n".join(route["actions"]) + "\n").encode("utf-8")
    surfaces = {}
    for surface, cmd in (
        ("cli", [str(binary), "dock"]),
        ("tui", [str(binary), "tui", "--dock"]),
    ):
        proc = subprocess.run(cmd, input=payload, capture_output=True, timeout=10, check=False)
        if proc.returncode != 0:
            raise ValueError(f"{surface} surface failed with code {proc.returncode}")
        text = proc.stdout.decode("utf-8")
        if "\x1b" in text:
            raise ValueError(f"{surface} surface leaked ANSI escape sequences")
        for obs in route["observations"]:
            if obs["evidence_sha256"] not in text:
                raise ValueError(f"{surface} surface missing digest for stage {obs['stage']}")
            if obs["text"] not in text:
                raise ValueError(f"{surface} surface text diverged at stage {obs['stage']}")
        surfaces[surface] = True

    spec = subprocess.run(
        [str(binary), "dock", "--spectator"],
        input=b"silent\n",
        capture_output=True,
        timeout=10,
        check=False,
    )
    if spec.returncode != 0:
        raise ValueError("spectator surface exited non-zero")
    spec_obs = json.loads(spec.stdout.decode("utf-8").strip())
    if spec_obs["stage"] != "predict" or spec_obs["choices"] != []:
        raise ValueError("spectator allowed mutation or exposed choices")
    if spec_obs["evidence_sha256"] != route["observations"][0]["evidence_sha256"]:
        raise ValueError("spectator opening digest disagreed with challenger")
    surfaces["spectator"] = True
    return surfaces


def expect_rejected(name, fn):
    try:
        fn()
    except ValueError as err:
        return {"control": name, "caught": True, "reason": str(err)}
    raise RuntimeError(f"Planted negative control {name!r} unexpectedly passed!")


def verify_negative_controls(binary, flow_route):
    results = []

    # 1. Wrong/confounded reset intervention (`tank` instead of `port`) must fail closed.
    wrong_reset_moves = ["silent", "flow", "port", "tank", "tank"]
    wrong_reset_obs = run_trace_jsonl(binary, wrong_reset_moves)
    if wrong_reset_obs[-1]["evidence"]["reset"]["t99_us"] <= wrong_reset_obs[-1]["evidence"]["deadline_us"]:
        raise RuntimeError("Wrong reset unexpectedly restored the docking light")
    if "Still silent." not in wrong_reset_obs[-1]["text"]:
        raise RuntimeError("Wrong reset did not report Still silent.")
    results.append(
        expect_rejected(
            "wrong_reset_intervention_fails_closed",
            lambda: validate_terminal_run(wrong_reset_obs, wrong_reset_moves),
        )
    )

    # 2. Wrong diagnosis/transfer with correct reset must still be caught by physics deduction.
    wrong_explain_moves = ["silent", "flow", "tank", "port", "port"]
    wrong_explain_obs = run_trace_jsonl(binary, wrong_explain_moves)
    if wrong_explain_obs[-1]["evidence_sha256"] != flow_route["evidence_sha256"]:
        raise RuntimeError("Guesses altered public retained evidence digest")
    results.append(
        expect_rejected(
            "wrong_explanation_detected_from_public_sensor",
            lambda: validate_terminal_run(wrong_explain_obs, wrong_explain_moves),
        )
    )

    # 3. Observerless remote case masquerading as literal recorded audio or unlabeled sonification.
    def masquerade_literal():
        bad = copy.deepcopy(flow_route["observations"][-1])
        bad["evidence"]["transfer"]["audio"] = "recorded"
        validate_observerless_boundary(bad)

    def masquerade_observer():
        bad = copy.deepcopy(flow_route["observations"][-1])
        bad["evidence"]["transfer"]["observer"] = "microphone"
        validate_observerless_boundary(bad)

    def unlabeled_sonification():
        bad = copy.deepcopy(flow_route["observations"][-1])
        bad["evidence"]["transfer"]["audio"] = "diagnostic_sonification"
        validate_observerless_boundary(bad)

    results.append(expect_rejected("observerless_literal_audio_masquerade", masquerade_literal))
    results.append(expect_rejected("observerless_invented_observer_masquerade", masquerade_observer))
    results.append(expect_rejected("unlabeled_diagnostic_sonification", unlabeled_sonification))

    # 4. Tampered evidence measurement without matching SHA-256 digest.
    def tampered_evidence():
        bad = copy.deepcopy(flow_route["observations"][1])
        bad["evidence"]["incident_t99_us"] += 1
        validate_observation(bad, "inspect")

    results.append(expect_rejected("tampered_evidence_digest", tampered_evidence))

    # 5. Hidden-answer leak and premature unlock of sensor in predict stage.
    def hidden_answer_leak():
        bad = copy.deepcopy(flow_route["observations"][0])
        bad["evidence"]["solution"] = "port"
        bad["evidence_sha256"] = canonical_evidence_sha256(bad["evidence"])
        validate_observation(bad, "predict")

    def premature_sensor_unlock():
        bad = copy.deepcopy(flow_route["observations"][0])
        bad["evidence"]["sensor"] = {"kind": "flow", "reference": 1, "incident": 1, "unit": "ug/s"}
        bad["evidence_sha256"] = canonical_evidence_sha256(bad["evidence"])
        validate_observation(bad, "predict")

    results.append(expect_rejected("hidden_answer_leak", hidden_answer_leak))
    results.append(expect_rejected("premature_sensor_unlock", premature_sensor_unlock))

    # 6. Illegal choice in machine JSONL mode fails closed with non-zero exit.
    illegal = subprocess.run(
        [str(binary), "dock", "--jsonl"],
        input=b"flow\n",
        capture_output=True,
        timeout=10,
        check=False,
    )
    if illegal.returncode == 0:
        raise RuntimeError("Illegal machine choice unexpectedly exited 0")
    results.append(
        {
            "control": "illegal_jsonl_choice_rejected",
            "caught": True,
            "reason": f"non-zero exit ({illegal.returncode})",
        }
    )

    # 7. Confounded timing-only observation cannot distinguish tank vs port without sensor.
    inspect_obs = flow_route["observations"][1]
    if "sensor" in inspect_obs["evidence"]:
        raise RuntimeError("Timing-only stage unexpectedly exposed sensor")
    if inspect_obs["evidence"]["incident_t99_us"] != inspect_obs["evidence"]["baseline_t99_us"] * 2:
        raise RuntimeError("Timing-only confounding relation did not hold")
    results.append(
        {
            "control": "timing_only_confounding_verified",
            "caught": True,
            "reason": "incident_t99_us equals 2 * baseline_t99_us with no sensor exposed",
        }
    )

    return results


def enumerate_terminal_digests(binary):
    digests = {}
    for instrument in ("flow", "mass"):
        for reset in ("port", "tank"):
            obs = run_trace_jsonl(binary, ["silent", instrument, reset, reset, "tank"])
            ev = obs[-1]["evidence"]
            digests[obs[-1]["evidence_sha256"]] = {
                "instrument": instrument,
                "reset": reset,
                "light_restored": ev["reset"]["t99_us"] <= ev["deadline_us"],
                "reset_t99_us": ev["reset"]["t99_us"],
                "baseline_t99_us": ev["baseline_t99_us"],
                "transfer_observer": ev["transfer"]["observer"],
                "transfer_audio": ev["transfer"]["audio"],
            }
    if len(digests) != 4:
        raise ValueError(f"Expected 4 distinct terminal evidence digests, got {len(digests)}")
    return digests


def parse_args(argv):
    parser = argparse.ArgumentParser(
        description="Run the Pier 9 scripted challenger, surface parity checks, and planted negative controls."
    )
    parser.add_argument("binary", type=Path, help="Path to the fart executable")
    parser.add_argument(
        "--json",
        action="store_true",
        help="Emit the complete structured verification report as JSON",
    )
    parser.add_argument(
        "--verify-trial-digest",
        metavar="SHA256",
        help="Verify a recorded post-trial 64-hex evidence_sha256 against the same executable",
    )
    return parser.parse_args(argv)


def main(argv=None):
    args = parse_args(argv if argv is not None else sys.argv[1:])
    binary = args.binary.resolve()

    flow = play(binary, "flow")
    mass = play(binary, "mass")
    if flow["actions"][2:] != mass["actions"][2:]:
        raise ValueError("The two instruments disagree")
    if flow["observations"][0]["evidence_sha256"] != mass["observations"][0]["evidence_sha256"]:
        raise ValueError("Opening evidence digest differed between runs")

    parity = {
        "flow": verify_surface_parity(binary, flow),
        "mass": verify_surface_parity(binary, mass),
    }
    controls = verify_negative_controls(binary, flow)
    terminal_digests = enumerate_terminal_digests(binary)

    trial_check = None
    if args.verify_trial_digest is not None:
        candidate = args.verify_trial_digest.strip().lower()
        match = terminal_digests.get(candidate)
        if match is None:
            raise ValueError(
                f"Recorded trial digest {candidate!r} does not match any valid Pier 9 terminal account on {binary.name}"
            )
        trial_check = {"digest": candidate, "matched": True, **match}

    report = {
        "schema": "fart.dock.challenger/v1",
        "routes": {
            "flow": {
                "actions": flow["actions"],
                "evidence_sha256": flow["evidence_sha256"],
            },
            "mass": {
                "actions": mass["actions"],
                "evidence_sha256": mass["evidence_sha256"],
            },
        },
        "instruments_converge": flow["actions"][2:] == mass["actions"][2:],
        "surface_parity": parity,
        "negative_controls": controls,
        "terminal_digests": terminal_digests,
        "trial_digest_check": trial_check,
    }

    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        print("flow", flow["actions"], flow["evidence_sha256"])
        print("mass", mass["actions"], mass["evidence_sha256"])
        print(f"surface_parity: cli/tui/spectator ok; negative_controls: {len(controls)}/{len(controls)} caught")
        if trial_check is not None:
            print(
                f"trial_digest: MATCH instrument={trial_check['instrument']} "
                f"reset={trial_check['reset']} light_restored={trial_check['light_restored']}"
            )
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
