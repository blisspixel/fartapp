# The 200 mL chamber that only passes 1.84 mL

[Designer](../DESIGNER.md) · [Valve equations](VALVE_DESIGN.md) · [Research index](README.md)

A clinician inspecting the cartoon machine might ask which organ the two flaps represent. **Neither has a one-to-one anatomical counterpart.** They are two degrees of freedom in a forced acoustic model. A coincidentally convincing sound provides no evidence that we identified a muscle, a pressure trace or a clinical condition.

![Human data panel with a simplified cross-section, reported muscle lengths and the simulated excess volume](../../docs/media/readme/anatomy.png)

## What would an anatomical model need?

A reservoir can deform, move and receive more gas. The internal anal sphincter is smooth muscle. The external sphincter is striated. Puborectalis and the geometry of the anorectal junction contribute to continence. Rectal sensation and reflex relaxation matter. External soft-tissue contact and the outlet are separate potential sound sources. The [clinical physiology guidelines](https://pmc.ncbi.nlm.nih.gov/articles/PMC12854284/) distinguish pressure testing, reflexes, sensation and compliance. A drawing of rings collapses a longitudinally varying, asymmetric structure. It cannot locate the source of a sound.

| What was measured | What the app can use | What remains unknown |
| --- | --- | --- |
| [Endoanal MRI of 100 adults](https://pubmed.ncbi.nlm.nih.gov/11058634/), evenly divided between women and men | Mean lateral external sphincter lengths of 27.1 and 28.6 mm respectively, shown for orientation | Neither length is a patent lumen diameter, gap, vibrating mass or spring constant. Orientation matters. |
| [High-resolution manometry of 54 asymptomatic adults](https://pubmed.ncbi.nlm.nih.gov/24387705/) | The reported association between BMI and resting pressure suggests a variable to investigate | Resting pressure around a probe does not determine driving pressure during passage or the resulting waveform. |
| [Six female New Zealand White rabbits](https://pubmed.ncbi.nlm.nih.gov/21524180/) | Mean anal canal length 9 mm in a postmortem study | A whole canal length in one species cannot scale a lateral muscle length in another. Live gas flow was not measured. |
| [Tomlin et al., 1991](https://pubmed.ncbi.nlm.nih.gov/1648028/) | Daily collections in ten volunteers illustrate between-person variation | A daily volume cannot be assigned to an individual pulse. |

Accordingly Human is a fictional starting point. Robot, Alien and Rocket are parameter variations on the same terrestrial apparatus. No character's sex, body shape or species assigns a frequency. To study an individual mechanical effect, change one control and retain the others.

## A comparison that exposes the missing physics

[Suarez, Springfield and Levitt, 1998, Table 1](https://web.mit.edu/course/other/kitchen-chem/www/research_papers/gas.identification.flatus.pdf#page=3) reports 87 collected passages in 16 healthy adults after pinto beans and lactulose. Gas went through a rectal tube. This protocol changes the outlet and the feeding conditions. Use the study for a volume scale only.

- Mean volume was 107 mL with a reported standard error of 8.1 mL. That error bar does not describe the spread of individual events.
- The table reports 119 mL for 52 passages from ten men and 88 mL for 35 passages from six women, with a reported comparison of p = 0.055. Repeated passages share participants. The counts cannot support treating 87 individuals as independent or inferring a universal sex effect.
- A second [controlled infusion experiment](https://journals.physiology.org/doi/full/10.1152/ajpgi.2001.281.1.G138) reported 45 ± 7 mL per evacuation in its control period. Different protocols answer different questions. The app does not pool them.

For air at fixed volume $V$ and temperature $T$, ambient absolute pressure $p_b$ and initial excess $d$, the released mass at equilibrium is $Vd/(RT)$. Expressing this mass at the local ambient state gives

$$
V_{out}=\frac{Vd}{p_b}.
$$

Thus at 200 mL, 930 Pa gauge and 101325 Pa ambient, $V_{out}=1.83564$ mL. The other gas remains in the chamber. The 99% clock refers to the excess. It says nothing about emptying 99% of the chamber. For an independent check, sum or integrate mass outflow with the solver's quadrature and divide by local density. See `ambient_equivalent_ml`, `initial_flow_kg_s` and `mass_residual_kg` in [the report](../../crates/fart-services/src/designer.rs).

Now imagine a sealed, isothermal bellows with an externally moved wall and no inflow. If it ends at ambient pressure and final volume $V_f$, then $V_{out}=Vd/p_b+(V-V_f)$. Matching the numeric 107 mL reference under those *assumed local conditions* would require a volume reduction of about 105.16 mL. The report gives the hypothetical reduction and flags when it exceeds the entire starting chamber. This is a conservation identity. It predicts neither the time course nor human effort. The two gas samples have no common measured temperature, humidity and collection pressure correction here. Even the ratio between bars is descriptive.

## How to try to disprove the analogy

1. Establish a physical, nonbiological reference first. Synchronize an instrumented compliant test chamber's measured volume, upstream and downstream absolute pressures, temperature, flow, interface motion and microphone waveform. Record the clock alignment uncertainty.
2. Compare rigid, prescribed-volume and coupled pressure–area models using a held-out set of opening geometries. Keep each run's raw measurements, calibration, censoring and instrument response. Test integrated volume, onset, duration, envelope and spectral features independently.
3. Check for identifiability before interpreting stiffness. Measure geometry or effective mass independently. A ratio of stiffness to mass can reproduce a frequency while leaving either parameter unresolved.
4. Any subsequent human comparison needs ethically obtained, consented data and domain review. Separate participants across training and evaluation. Use a hierarchical analysis for repeated events and report predictive intervals on held-out people. No such validation has occurred here.

The pressure gauge, acoustic controls and energy analogy are educational simulation controls. No medical, physiological limit or safety conclusion follows from them.
