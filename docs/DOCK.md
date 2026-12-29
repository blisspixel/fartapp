# Pier 9 and the courtesy pfft

A cargo tug is waiting for its docking light. Maintenance changed one component. The crew has two explanations, a clock and just enough budget for one extra sensor. Can you work out what happened?

## First run

From rc.5 onward, select Pier 9 or run `fart tui --dock`. To build from source, use the following commands.

```sh
cargo build --locked --bin fart
target/debug/fart tui --dock
```

Type one of the bracketed words and press Enter. Use `q` to stop. The terminal uses plain text with no time limit, cursor movement, sound or color requirement. `fart dock` gives the same operator view.

1. Predict whether the light will flash.
2. Read the timer and choose an instrument. Flow is mass per second at the start. Excess mass is how much can leave before pressure equalizes.
3. Name the part that changed. Before moving on, say what the other explanation would have predicted for your instrument.
4. Choose one component to restore. You can deliberately try to disprove your own diagnosis.
5. Apply the reasoning to the remote case. Compare your answers with the closing explanation.

Silence means a missed **light** signal. The remote case has no observer or audio channel. Its numbers are model outputs. Neither case plays audio.

## Scientific boundary

The 80 ms deadline is a fictional controller rule applied to a simulated 99% excess-mass crossing. It has no biological or operational significance. The idealized tank, temperature, starting pressures and fixed discharge coefficient follow the [controlled experiment](research/VENT.md). The clock rounds to the nearest microsecond. Mass and flow round to the nearest microgram and microgram per second. The paired hypotheses differ by much more than the rounding step. These are virtual instruments without a calibrated error distribution.

## Reproduce a run

The operator and challenger share the [same reducer](../crates/fart-services/src/dock.rs). The latter reads one ASCII choice per line and returns one JSON observation at startup and after each accepted action. For a blind first run, leave the following checks until after your attempt.

```sh
target/debug/fart dock --spectator
python3 scripts/dock_challenger.py target/debug/fart
python3 scripts/dock_challenger.py target/debug/fart --json
cargo test --locked -p fart-cli --test dock
```

- `--spectator` is a read-only opening snapshot. `--jsonl` takes challenger scope. No interface offers a solution query. These are local role scopes. Source inspection or repeated play can reveal the authored case.
- The [challenger](../scripts/dock_challenger.py) reads only the public observations from `fart dock --jsonl`. It compares both sensor routes, verifies cross-surface retained-account parity across `fart dock`, `fart tui --dock` and `fart dock --spectator`, recomputes every stage's `evidence_sha256`, checks the intervention and observerless remote boundary, and runs planted negative controls (wrong reset, wrong explanation, observerless literal-audio masquerade, unlabeled diagnostic sonification, tampered evidence digest, hidden-answer leak, premature sensor unlock, illegal JSONL choice, and timing-only confounding). It shares the authored assumptions with the simulation.
- Pass `--verify-trial-digest <64-hex>` to `scripts/dock_challenger.py` after a blind human trial to verify that the participant's recorded `evidence_sha256` matches a valid terminal retained account on that exact executable.
- The evidence digest covers compact lexicographically sorted UTF-8 JSON of the public `evidence` object, which contains only ASCII keys and strings, integers and null. The choices, prose and role are outside the digest. It checks retained observations, not authorship or physical validity.
- [Projection tests](../crates/fart-cli/tests/dock.rs) exercise all 32 action paths, including failed repairs. The service admits at most 64 bytes per input line including the newline and 32 interaction rounds. Invalid machine choices stop the session.

## Fresh-player protocol

For [issue #74](https://github.com/blisspixel/fartapp/issues/74), give a consenting first-time player only the first-run instructions. Do not show them source, prior runs, the challenger or the research notes. Record the build commit and interface. Let the player stop without giving a reason.

| Evidence | Record separately |
| --- | --- |
| Initial reasoning | Prediction, selected sensor, first diagnosis and alternative prediction before reset |
| Intervention | Chosen reset, expected outcome and whether the observation changed their explanation |
| Transfer | First remote answer and their explanation before review |
| Independence | Any hints, restarts or interface barriers, and the public evidence hashes |
| Enjoyment | Ask whether they would voluntarily try another case and why |

Use the spoiler-free [fresh-player trial recording sheet](FRESH_PLAYER_TRIAL_SHEET.md) to capture those five items cleanly alongside the paired challenger digest.

A correct guess alone is insufficient. Check whether the player used the selected measurement to rule out the alternative and explained the remote case without help. Keep their words anonymous. Compare the challenger separately on the same revision. A green test suite cannot complete the human trial.
