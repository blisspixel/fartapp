# Can you fool a stopwatch?

[Research index](README.md) · [Controlled vent](VENT.md) · [Pier 9](../DOCK.md) · [Gameplay contract](../GAMEPLAY.md)

The three challenges (Last call, Photo finish, Perfect alibi) and Explorer / Lab / Research views are shipped in the desktop and CLI bench (`fart bench missions`); the human learning and voluntary-replay evaluation protocols below remain open design experiments (`#74`). The numbers follow the idealized vent model. The jokes still need human review.

## Make the first move irresistible

**“Can you make a bigger fart finish at the same time?”** Here, bigger means more excess gas. Pin the first run. Enlarge the tank. Watch the finish mark slide right. Open the vent a little. Can you bring the mark back home?

- A drag changes one control. Arrow keys and direct entry permit repeatable adjustments. Show the changed quantity beside the control, including its unit. Keep **Undo** and **Restore pinned run** within reach.
- Give each run a lane on the same millisecond axis. Label the finish marks **99% of extra gas gone**. Show a solid line for the current run and a dashed one for the pin. If they coincide, mark the tie explicitly.
- Let **Race** play both clocks in slow motion with the same time scale. A static result gives the same finish order and signed gap. The clock times the gas. Nobody has to press a button quickly.
- Keep sound opt-in. Play a matching synthesized clip only when one exists for that run. Label any timing click as a display aid. Leave the observerless case silent.

## Three games with laboratory answers

Start with the [reference conditions](VENT.md), 100 mL, 1.00 mm² and a discharge coefficient of 0.80. The following solutions are for testing. Keep them out of the opening prompt.

| Challenge | Win condition | Worked check |
| --- | --- | --- |
| Last call | Reach the fictional docking light between 78 and 80 ms inclusive. | Change only volume to 150 mL. The crossing comes at 78.826 ms. |
| Photo finish | Match the reference clock within 1 ms with at least 25% more initial flow and more excess gas. | Use 150 mL and 1.50 mm². Time stays at 52.551 ms. Flow rises from 37.848 to 56.771 mg/s. |
| The perfect alibi | Change both area and coefficient while preserving their product at fixed volume. | Compare 0.90 mm² at 0.80 with 1.20 mm² at 0.60. Both give 0.72 mm² effective area, 58.390 ms and 34.063 mg/s. |

Use unrounded values for decisions. Expose extra digits near a boundary. The game tolerances express difficulty. The model cannot establish that two matching clocks imply identical sounds.

## Make the joke earn its place

On a near miss, show the gap first. **“2.4 ms late. The tug has begun composing a strongly worded beep.”** On a photo finish, try **“Two pffts. One alibi. The stopwatch has asked for a lawyer.”** Retire each line after use. Turning humor off must leave the same measurements, choices and outcome.

For two players, one makes a mystery run. The other can request one sensor before explaining it. Switch roles. Award a good explanation of why two causes remain indistinguishable in the perfect alibi case.

## Why test this design?

[Cook, Goodman and Schulz](https://pubmed.ncbi.nlm.nih.gov/21561605/) observed preschoolers devising informative interventions with ambiguous toys. [Podolefsky, Perkins and Adams](https://journals.aps.org/prper/abstract/10.1103/PhysRevSTPER.6.020117) linked real-time feedback and multiple representations to exploratory behavior in college simulation interviews. These findings motivate the tie and the second sensor.

[Klahr and Nigam](https://pubmed.ncbi.nlm.nih.gov/15447636/) found more elementary pupils learned controlled comparisons through direct instruction than unaided discovery. Offer an optional worked hint. **“Restore the first run. Double only the tank. Which reading stayed put?”**

[Skene and colleagues](https://pubmed.ncbi.nlm.nih.gov/35018635/) found benefits of guided play varied by outcome and comparison. Evaluate fun and learning separately here. After a voluntary first attempt, ask which control the player would try next and why. Offer a new puzzle, free play or stopping with equal prominence. Record their choice separately from their explanation. Use the [fresh-player protocol](../DOCK.md#fresh-player-protocol) before making usability claims.
