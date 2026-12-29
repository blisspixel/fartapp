# Fresh-Player Blind Trial Recording Sheet (#74)

> [!IMPORTANT]
> Issue [#74](https://github.com/blisspixel/fartapp/issues/74) remains open until a **first-time human player** completes one guided case cleanly and a facilitator compares their public evidence digest against an independent challenger run on the exact same build commit. Automated test runs and scripted challengers cannot close `#74`.

## Facilitator Instructions (Before Starting)

- Build the binary cleanly and record the exact commit SHA (`git rev-parse HEAD`) and version (`fart --version`).
- Show the participant **only** the launch instructions (`fart tui --dock` or **Play & Missions -> Pier 9** on desktop) and brief them to think aloud.
- **Do not** show source code, prior transcripts, `scripts/dock_challenger.py`, [MODEL_REVIEW.md](research/MODEL_REVIEW.md), or research notes before the trial ends.
- Let the participant stop at any time without giving a reason.
- Keep participant notes anonymous (initials or opaque participant code only).

---

## Participant Recording Log (Matches [DOCK.md](DOCK.md#fresh-player-protocol))

| Record Item | Observations to Capture (Verbatim Where Possible) | Entry |
| --- | --- | --- |
| **Build & Surface** | Exact commit SHA, CLI/TUI/Desktop surface used, participant ID | `<commit + surface + P01>` |
| **1. Initial reasoning** | Prediction (`ack`/`silent` or flash expectation), chosen sensor instrument, first hypothesis, and what the *alternative* explanation would have predicted for that sensor before resetting | `<notes>` |
| **2. Intervention** | Chosen reset action, expected outcome prior to confirmation, and whether the resulting reading confirmed or revised their explanation | `<notes>` |
| **3. Transfer** | First answer on the remote observerless case and their reasoning *before* opening the closing review | `<notes>` |
| **4. Independence** | Any hints given, restarts, UI/accessibility hurdles, plus the final 64-hex `evidence_sha256` from the terminal/desktop review | `<notes + evidence_sha256>` |
| **5. Enjoyment & replay** | Whether they would voluntarily try another case (separately from correctness) and why | `<yes/no + reason>` |

---

## Post-Trial Independent Challenger Pairing

After the participant completes the session (never before), run the deterministic challenger against the **exact same executable / commit** and attach both public digests in `#74`:

```sh
./fart dock --spectator
python3 scripts/dock_challenger.py ./fart
python3 scripts/dock_challenger.py ./fart --verify-trial-digest <HUMAN_EVIDENCE_SHA256>
```

Confirm:

1. Both `flow` and `mass` challenger routes converge to identical intervention decisions (`explain` / `vary` / `transfer`) from public measurements alone, CLI/TUI/spectator surface parity holds, and all planted negative controls are caught fail-closed.
2. Check whether the participant's recorded `evidence_sha256` matches a valid terminal retained account via `--verify-trial-digest`, and whether the human participant ruled out the competing hypothesis using their chosen instrument measurement and transferred that reasoning to the remote observerless case without spoiler help.
3. Explicitly confirm the remote case remains observerless (`audio: "none"`, `observer: null`), never presenting model numbers as recorded literal sound.
