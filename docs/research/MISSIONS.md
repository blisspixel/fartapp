# The Department of Suspiciously Punctual Farts

[Gameplay contract](../GAMEPLAY.md) · [Open lab](../LAB.md) · [Experiment design](EXPERIMENT_DESIGN.md) · [Play research](PLAY_DESIGN.md)

**Two puffs arrive together. One moved twice as much gas. Which one?**

You can reproduce the measurements in the [Rust bench](../../crates/fart-services/src/bench.rs), play Last call, Photo finish and Perfect alibi on the desktop, cycle Explorer / Lab / Research depths (`D`), and inspect mystery/duet handoffs via `fart profile mystery`. Broader wordless tactile controls and multi-mission progressions below remain design notes. The numbers are simulated. Human playtest results are still needed.

## One case at three depths

Use two side-by-side chambers. A square follows the first run, a circle follows the second. Keep each symbol attached to its run when switching sides. Give both clocks the same axis. A finish means 99% of the **extra** gas has left. Gas remains inside both tanks.

| View | Player action | What stays visible |
| --- | --- | --- |
| Explorer | Tap the square, the circle or both together to predict the finish. Tap a large plunger to release both. Choose a clock or a flow meter for a closer look. | A shared finish mark and two bars showing initial flow on a common scale. A static two-frame picture offers the same comparison. |
| Lab | Pin one run, change a single control, then try to reproduce the tie with a different chamber. | Both runs, units, controller settings, signed differences, solid and dashed traces, and the selected sample. |
| Research | Reconstruct both runs, inspect conservation residuals and derive a family of indistinguishable pressure histories. | Model revision, raw samples, units, solver settings, uncertainty assumptions and the same two record identities. |

Keep the prediction, pin, selected sample and evidence hashes intact when switching views. Show only sensors the current step has released. A different physical setting creates a new run. A different explanation leaves the run alone.

For pre-readers, offer a silent demonstration of a hand tapping a control on a **different** example, an optional spoken prompt and a partner turn. Let the player point, use a switch or tap a large target. Avoid requiring a drag, a quick reaction or recognizing a word. Keep exact values available to anyone. The [touchscreen study by Hiniker and colleagues](https://faculty.washington.edu/alexisr/TouchscreenPrompts.pdf) found that a change in appearance alone often failed to teach a gesture. Test these proposed controls on the actual devices.

## A route through the department

Offer the whole route from the start. Each stop has an exit to free experimentation. A miss leaves the settings in place.

1. **Last call.** The ferry light comes on for a 78–80 ms crossing. Put the target band on the axis. Show the distance to its nearer edge on a miss. A success earns a deadpan receipt. “The ferry has filed a punctuality report.”
2. **Photo finish.** Pin the smaller tank below. Match its clock within 1 ms at the same starting overpressure while changing initial flow by at least 25% in either direction. Let the two finish marks stack. Invite the player to look at flow. “The stopwatch stands by its statement.”
3. **Perfect alibi.** Can different hardware fool both instruments? Change opening and coefficient together at fixed overpressure. The desktop accepts a time gap under 0.001 ms and a relative flow gap under 0.001%. Try 100 mL with 0.90 mm² at 0.80 and 1.20 mm² at 0.60. Both effective areas are 0.72 mm². “The instruments have agreed to disagree with the parts list.”
4. **The appeals desk.** Ask what independent observation could settle the geometry. Offer an opening measurement, a second clock or a replay. Try the [four-clock investigation](EXPERIMENT_DESIGN.md) and let the player challenge the assumption of constant discharge coefficient.

Before offering a pin-dependent puzzle, search the available runs with its actual scoring rule. If no candidate works, offer **Repin** or let the player pick another reference. Never silently replace a pin, relax a tolerance or hide the result beneath a hint. Judge the underlying readings before display rounding. Game tolerances describe the puzzle. Measurement precision needs a separate estimate.

## Reproduce the tie

Hold the air surrogate at 293.15 K, back pressure at 101325 Pa, initial overpressure at 930 Pa and discharge coefficient at 0.80. Use the rigid isothermal closure and fixed openings.

```sh
fart bench 75 0.5 0.8 930
fart bench 150 1 0.8 930
```

| Run | Volume (mL) | Opening (mm²) | 99% time (ms) | Initial flow (mg/s) | Excess mass (mg) |
| --- | ---: | ---: | ---: | ---: | ---: |
| Square | 75 | 0.50 | 78.826 | 18.924 | 0.829 |
| Circle | 150 | 1.00 | 78.826 | 37.848 | 1.658 |

The [clock](VENT.md) scales with $V/(C_d A)$. Doubling both volume and area preserves this ratio. Flow at the start scales with $C_d A$, while excess mass scales with volume. For a control, change only the square's opening to 1.00 mm². The time drops to 39.413 ms. Ask the player which bar changes before revealing it. Equal times do not establish identical sound.

## Freestyle after hours

**Play the pair as a duet.** Pick two runs, listen to their synthesized clips in either order, then tap out an A–B–B–A pattern. Show the same sequence as a strip of labeled waveforms when muted. Keep musical spacing separate from the measured time axis. Leave observerless cases silent.

**Trade a mystery.** One person changes a setting and covers the controls. A partner chooses one sensor, predicts a second reading and swaps roles. Accept “I need another instrument” when two explanations still fit. Reveal the exact settings at the end. Let players export the recipe for someone else to replay offline. The player can also just keep making noises.

Use a little comedy when the calculation earns it. Put the result before the joke, suppress repeats and allow silence. [Ryan, Rigby and Przybylski](https://doi.org/10.1007/s11031-006-9051-8) found associations between enjoyment and perceived autonomy and competence in video games. Whether free choice works here is a testable question.

## What to test with people

- **First encounter.** With guardian permission and the child's assent, invite a pre-reader to point to a prediction, initiate a run and request another turn or stop. Record adult help separately. Repeat with sound and animation off.
- **Transfer.** Swap left and right. Ask for a new tie, then change only one input. Record the first prediction, chosen sensor and explanation separately. Offer one worked hint after the unaided attempt.
- **Reproduction.** Give a second analyst only the run recipes. Ask them to reconstruct the table, identify the unobservable parameter combination and propose an independent test.
- **Enjoyment.** Offer another case, Freestyle and stopping equally. Ask what they wanted to try. Keep their choice separate from the scientific result. The [Pier 9 trial](../DOCK.md#fresh-player-protocol) needs a fresh participant who has not seen these examples.
