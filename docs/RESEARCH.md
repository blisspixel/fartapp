# Research basis

[Research index](research/README.md) · [Quantitative model review](research/MODEL_REVIEW.md)

This document records the authoritative sources behind the simulation, numerical,
gameplay, and interface plans. It is a design bibliography, not evidence that a
planned model has already been implemented or validated.

Sources were reviewed for this roadmap on 2026-09-01. Primary papers, standards,
government laboratories, and official project documentation are preferred.

The coupled-blowdown reference equations and stable development-toolchain pins
received an additional review on 2026-09-04. The resulting executable evidence
and its numerical limits are recorded in
[BLOWDOWN_REFERENCE.md](BLOWDOWN_REFERENCE.md) and [QUALITY.md](QUALITY.md).

## Decisions changed by the research

- The minimum-assumption bounded core is Lab-local record identity, law-context
  set, scope, and provenance. Inputs outside a selected formalism receive an
  explicit outer-envelope refusal, which is a successful instrument result.
  Emitter, interface, exterior, dimensional equations, human anatomy, and Earth
  physics are capability-selected profile structures.
- The project defines no law-neutral transient-transport model. “Transient”
  requires a declared ordering or evolution structure, while “transport”
  requires a declared carrier, adjacency, boundary, port, or coupling. The
  minimum-assumption bounded core validates, orchestrates, compares, records,
  and refuses. A law
  context owns every actual realization semantics.
- Ordinary Earth-biological pressure excursions are far below the ideal-gas
  choking threshold. Choked, underexpanded, locally supersonic, and
  shock-containing are separate labels.
- Finite Earth-discharge emissions begin as starting jets or puffs. Steady
  round-jet scaling is a conditional far-field limit.
- Coarse state history constrains procedural audio but does not uniquely contain
  unresolved turbulent waveform detail. The audio closure and seed are part of
  provenance.
- Wetness, breakup, and deposition require more than Weber or Stokes number.
- Bulk mixture thermodynamics, trace species, reaction, condensation, primary
  and secondary aerosol, exterior chemistry, observer detection, and hazard
  interpretation are separate capabilities. Odor detectability is not toxicity.
- Humorous morphology presets are localized presentation bundles over explicit,
  inspectable source and material parameter patches. Body labels never select
  composition, cleanliness, health, identity, or social meaning.
- Dimensional similarity requires matching nondimensional equations, closures,
  dimensions, topology, normalized conditions, and active coefficients. Other
  law profiles define their own comparison signature.
- Conservation, code verification, solution verification, empirical validation,
  and fictional-law consistency are separate certificate claims.
- Established physics, research toys, speculative mathematical models,
  analogies, and fictional axioms receive distinct Lab evidence labels that do
  not collapse into implementation maturity. Alternate dimensions and universes
  get exact law packs. Unsupported laws fail explicitly rather than reusing
  Earth fluid equations.
- Model definition, implementation, immutable learned artifact, run, ensemble,
  comparison, and localized display identity remain separate. Ensemble spread
  describes only the uncertainty sources the member-generation rule represents.
- Scientific ML begins as an optional bounded surrogate of verified outputs.
  Learned closures remain inside solver-owned conservation, admissibility,
  shifted-domain, calibration, and fallback gates.
- A homogeneous Big Bang-scale request is cosmological initial data, not a
  localized discharge into an exterior. Planck-scale and universe-creation
  claims remain unsupported or explicitly fictional.
- The story director reacts to retained claims and never rerolls an admitted
  case result.
- Physical acoustics, diagnostic sonification, Symphony, and radio are separate
  audio lanes with different truth claims and tests.
- Social meaning is optional. When supported, it is represented through situated
  perspectives, disagreement, and power, never one generated `culture.norms`
  fact or a mandatory institution.
- CLI, MCP, A2A, TUI, accessibility, and native automation lower into one
  canonical play reducer with explicit knowledge and budget policies.
- There is no universal agent-difficulty meaning for Level 4. F.A.R.T. Lab uses
  measurable challenge grades and separate semantic, visual, omnimodal,
  multi-agent, and human tracks.
- The CLI is the first complete product, the TUI is the second, and the native
  Godot app begins only after both are excellent.

## Evidence matrix

The bibliography is not a pile of prestigious names. Each important source has
a bounded design consequence and an open question.

| Claim | Evidence and supported scope | Implementation consequence | Open question |
| --- | --- | --- | --- |
| Derived artifacts need traceable provenance | [W3C PROV-DM](https://www.w3.org/TR/prov-dm/) defines entities, activities, derivations, and constraints, but its activities and ordering are not a universal source-law ontology | Use a typed Lab-evidence graph with versioned derivation edges; add source-law meaning only when declared | What minimal subset stays pleasant in a CLI? |
| Cross-law preservation claims require typed evidence | [Goguen and Burstall's institution theory](https://doi.org/10.1145/147508.147524) defines signatures, models, sentences, satisfaction, and a satisfaction condition under changes of notation | For institution-like packs, require a checked satisfaction-preservation witness; other packs require a law-specific structural, signal, or conformance witness, or a structured no-mapping result | How should contexts without proposition-like truth expose conformance? |
| Units can be part of program correctness | [Kennedy on units of measure](https://www.microsoft.com/en-us/research/publication/relational-parametricity-and-units-of-measure/) proves dimensional invariance properties for a typed language | Make invalid dimensional combinations difficult to represent | Which quantities need runtime profiles rather than compile-time dimensions? |
| Prediction before explanation can improve transfer | [Kapur's controlled studies](https://doi.org/10.1111/cogs.12107) concern mathematics learning | Let players predict, fail productively, then inspect and transfer | Does this effect hold for short fluid-dynamics play sessions? |
| Complex model conclusions need sensitivity analysis | [Saltelli et al.](https://doi.org/10.1002/9780470725184) covers global sensitivity methods | Report influential inputs, interactions, and nonidentifiability | Which methods fit interactive latency and mixed variables? |
| Sonification must be perceptually evaluated | The [NSF sonification report](https://digitalcommons.unl.edu/psychfacpub/444/) calls for control, interchange, and perceptual testing | Treat sound as both consequence and auditory display, with separate tests | Which mappings teach without ruining the joke or accessibility? |
| Generator robustness does not establish entertainment | The [PCG literature](https://www.pcgbook.com/) provides generation and evaluation methods, not a universal fun metric | Pair seed sweeps with a curated corpus and human playtests | Which repetition and pacing measures predict shareability? |
| Protocol parity requires an application contract | [MCP 2026-07-28](https://modelcontextprotocol.io/specification/2026-07-28) is stateless at its core and [A2A 1.0](https://a2a-protocol.org/v1.0.0/specification/) models longer agent tasks | Keep play handles, state, actions, knowledge, and replay in `PlayService`, not transport sessions | What smallest adapter set remains pleasant for unrelated agents? |
| More modalities can reduce agent performance | [OmniPlay](https://arxiv.org/abs/2508.04361) evaluates reinforcing and conflicting image, video, audio, and text | Identify physical audio, radio, captions, and semantic observations as separate benchmark channels | Which combinations improve reasoning rather than add noise? |
| Social generation needs situated review | [UNESCO's ICH ethical principles](https://ich.unesco.org/en/ethics-and-ich-00866) emphasize community participation, diversity, and context | Model plural positions and trigger focused review for recognizable living affinity | When is generated resemblance substantial enough to require review? |
| Odor, concentration, and hazard are different claims | [Suarez et al.](https://pmc.ncbi.nlm.nih.gov/articles/PMC1727181/) measured several sulfur odorants in a small protocol-specific human study, while [NIOSH](https://www.cdc.gov/niosh/npg/npgd0337.html) warns that hydrogen-sulfide smell rapidly fatigues | Keep physical trace inventory, observer response, and scoped exposure interpretation in separate capabilities | Which observer models are useful without implying universal perception? |
| Compactification mathematics does not establish extra dimensions | The current [Particle Data Group extra-dimensions review](https://pdg.lbl.gov/2025/reviews/rpp2025-rev-extra-dimensions.pdf) derives Kaluza-Klein reductions and reports model-dependent experimental limits | Implement exact published toy reductions before speculative string or portal presentation | Which compact topologies add educational value without encouraging a generic dimension slider? |
| Cosmological expansion is not a centered explosion | The [Particle Data Group Big-Bang review](https://pdg.lbl.gov/2025/reviews/rpp2025-rev-bbang-cosmology.pdf) derives FLRW expansion from a homogeneous and isotropic relativistic model | Reclassify global release requests as cosmological initial-data problems and state the model domain | Which post-initial epochs can be supported with independently verified equations of state? |

## Law contexts and bounded generality

- [Goguen and Burstall: Institutions](https://doi.org/10.1145/147508.147524)
  provides a rigorous reference for signatures, models, sentences,
  satisfaction, and satisfaction invariance under changes of notation. For
  institution-like contexts, the project borrows the discipline of checked
  preservation. It does not force contexts without proposition-like truth into
  institution semantics.
- [Discrete Exterior Calculus](https://arxiv.org/abs/math/0508341) develops
  calculus on simplicial complexes in arbitrary finite dimension. It motivates
  algebraic incidence and boundary-of-boundary tests separately from
  metric-dependent operators, while still assuming a finite-dimensional
  simplicial structure.
- [Finite Element Exterior Calculus](https://doi.org/10.1090/S0273-0979-10-01278-4) relates
  stability to differential complexes, subcomplexes, and bounded cochain
  projections. It supports structure-preserving specialist solvers, not a
  dimension-free universal solver.
- [LeFloch and Okutmustur: Hyperbolic conservation laws on spacetimes](https://arxiv.org/abs/0810.0255)
  formulates conservation laws geometrically on a differential manifold with
  boundary using flux fields of forms. Its result still assumes global
  hyperbolicity and its induced time-orientation, a foliation by compact slices,
  and the required volume-form structure.
- [The causal set approach to quantum gravity](https://doi.org/10.1007/s41114-019-0023-1)
  explicitly postulates a locally finite partial order. It is useful negative
  evidence that discrete ordering is a profile assumption, not a result of an
  assumption-free core.
- [Structured versus Decorated Cospans](https://doi.org/10.32408/compositionality-4-3)
  provides compositional formalisms for open systems and illustrates them with
  circuits, Petri nets, dynamical systems, and epidemiological models. It
  motivates explicit typed interfaces for composable packs. Cospan structure
  alone does not establish semantic compatibility or preservation across law
  contexts; those claims require separate witnesses.
- In diffeomorphism-invariant Lagrangian gravity with matter,
  [Iyer and Wald](https://doi.org/10.1103/PhysRevD.50.846) construct currents and
  charges from the selected fields, Lagrangian, and infinitesimal
  diffeomorphism. This motivates requiring every conservation pane to name its
  current, governing assumptions, boundary, sources, and applicability basis.
- A [2025 preprint on formalizing dimensional analysis in Lean](https://arxiv.org/abs/2509.13142)
  reports machine-checked dimensional homogeneity and a Buckingham Pi
  implementation. It is a proof-obligation reference, not a decision to add
  Lean to the runtime.

## Gas dynamics, reservoirs, and jets

- [NASA/TM-2017-218239](https://ntrs.nasa.gov/citations/20170005533)
  states open control-volume mass and internal-energy balances with enthalpy
  carried by mass flow, heat transfer, and pressure-volume work. Its cryogenic
  tank application is a governing-equation reference, not validation of the
  Lab's calorically perfect endpoint model.
- [NASA/CR-2010-216794/VOL2](https://ntrs.nasa.gov/citations/20100042398)
  forms ideal-gas mixture properties from constituent mass fractions and
  constituent gas constants, heat capacities, enthalpies, and entropy
  functions. The current oracle deliberately implements only the constant heat
  capacity subset.
- [NASA Glenn: Mass Flow Choking](https://www.grc.nasa.gov/www/k-12/BGP/mflchk.html)
  derives the compressible mass-flow function and its Mach 1 maximum.
- [NASA Glenn: Isentropic Flow Equations](https://www.grc.nasa.gov/www/k-12/airplane/isentrop.html)
  gives stagnation ratios and area-Mach relations under their assumptions.
- [NASA GFSSP validation report](https://ntrs.nasa.gov/api/citations/19980231078/downloads/19980231078.pdf)
  provides analytical choking and pressurized nitrogen-tank blowdown cases.
- [Dutton and Coverdill: gaseous vessel discharge experiments](https://experts.illinois.edu/en/publications/experiments-to-study-the-gaseous-discharge-and-filling-of-vessels/)
  compares measured discharge and filling against limiting theories.
  The [full published paper](https://www.ijee.ie/articles/Vol13-2/ijee924.pdf),
  printed pages 124-125, gives the ideal choked and `gamma=7/5` subsonic
  discharge equations now used as independent analytical references. Agreement
  with those equations does not claim agreement with the experiments.
- [NASA report on underexpanded jet shock structure](https://ntrs.nasa.gov/api/citations/19820022412/downloads/19820022412.pdf)
  supports the distinction between choking and external shock-cell structure.
- [Hussein, Capp, and George: high-Reynolds-number round jet](https://turbulence-online.com/Publications/Papers/HCG94.pdf)
  reports self-similar axisymmetric jet measurements and momentum behavior.
- [Morton, Taylor, and Turner: turbulent plumes](https://doi.org/10.1098/rspa.1956.0011)
  establishes integral entrainment theory for buoyant sources.
- [Gharib, Rambod, and Shariff: vortex-ring formation](https://doi.org/10.1017/S0022112097008410)
  supports source-stroke analysis with important geometry-specific limits.
- [Peña Fernández and Sesterhenn: compressible starting jets](https://doi.org/10.1017/jfm.2017.128)
  supports high-fidelity transient cases with shock, shear-layer, and vortex
  interaction. It is not an ordinary low-pressure puff model.
- [Zhu et al.: stopping vortex rings](https://doi.org/10.1017/jfm.2024.883)
  shows why source deceleration and closure remain part of impulse and vortex
  evolution after the main supply phase.
- [Flexible-nozzle pulsed-jet experiments](https://doi.org/10.1017/jfm.2024.720)
  demonstrate that stored elastic energy and closure timing can change impulse
  and entrainment. Their engineered liquid nozzle supplies a mechanism and
  benchmark shape, not biological calibration values.
- [Patel et al.: particle-laden underexpanded jets](https://doi.org/10.1017/jfm.2024.1014)
  couples an Eulerian gas with Lagrangian particles and finds particle loading
  can shift shock structure. It bounds later dense high-pressure models.
- [Ambulatory anorectal pressure study](https://pubmed.ncbi.nlm.nih.gov/3219524/)
  provides scale evidence for ordinary biological pressure excursions.
- [Measured flatus composition study](https://pubmed.ncbi.nlm.nih.gov/9176210/)
  shows substantial event and subject variability in major and trace gases.
- [Quantitative GC-TCD measurements](https://pubmed.ncbi.nlm.nih.gov/35161583/)
  supply a recent measurement-method reference but only a five-subject dietary
  demonstration, not a universal composition.
- [Flatus-related motor events](https://pubmed.ncbi.nlm.nih.gov/8601379/) provide
  small-sample pressure and coordination evidence, not a synchronized source,
  aperture, mass-flow, and audio waveform.
- [Twenty-four-hour flatus production](https://pubmed.ncbi.nlm.nih.gov/1648028/)
  measures daily collected volume, which cannot be assigned to one event without
  an additional model.

## Acoustics, interfaces, and rooms

- [Lighthill: On Sound Generated Aerodynamically](https://doi.org/10.1098/rspa.1952.0060)
  is the foundation for deriving aerodynamic sound sources from flow.
- [Titze: compliant biological-interface oscillation](https://pubmed.ncbi.nlm.nih.gov/3372869/)
  provides a mathematical analogue for pressure-flow-structure coupling without
  implying identical anatomy.
- [Single-mass vocal-fold fluid-structure review](https://pmc.ncbi.nlm.nih.gov/articles/PMC2857605/)
  explains why self-sustained oscillation needs aerodynamic feedback.
- [Collapsible-tube experiments](https://doi.org/10.1063/5.0211227) measure open,
  collapsed, and self-excited compliant-flow regimes and support an explicit
  fluid-structure energy budget.
- [Flexible-wall instability study](https://doi.org/10.1017/jfm.2025.10860)
  shows that some modes survive reduced modeling while other regimes need a
  higher-dimensional coupled system. Fidelity must escalate by observable.
- The [flexible-nozzle pulsed-jet experiments](https://doi.org/10.1017/jfm.2024.720)
  and [vortex-ring formation experiments](https://doi.org/10.1017/S0022112097008410)
  support explicit area, aspect, compliance, stored-energy, closure-history, and
  stroke parameters. They do not supply biological body-size calibration or a
  one-dimensional big-to-small morphology scale. Humorous creator presets are
  therefore versioned parameter diffs with a separate localized presentation.
- [Ffowcs Williams and Hawkings](https://doi.org/10.1098/rsta.1969.0031)
  provides a moving-surface acoustic analogy for later field tiers.
- [Wave interactions in a screeching jet](https://arxiv.org/abs/2603.04786)
  analyzes shock-cell, instability-wave, guided-mode, and nonlinear feedback
  interactions. It supports making screech an earned regime, not an audio flag.
- [Allen and Berkley: image-source rooms](https://doi.org/10.1121/1.382599)
  provides deterministic rectangular-room impulse-response modeling.
- [NASA: sound and the vacuum limit](https://science.nasa.gov/ems/02_anatomy/)
  supports the requirement for a material medium for external sound.

## Droplets, particles, bubbles, and vacuum

- [NASA droplet-breakup memorandum](https://ntrs.nasa.gov/api/citations/20070034950/downloads/20070034950.pdf)
  documents Weber, Ohnesorge, breakup-mode, and breakup-time dependencies.
- [Hinze: breakup in dispersion processes](https://doi.org/10.1002/aic.690010303)
  is a foundational source for turbulent breakup criteria and viscosity effects.
- [Role of viscosity in turbulent drop breakup](https://doi.org/10.1017/jfm.2023.345)
  treats the transition as probabilistic and shows why Weber number alone is not
  a universal Boolean boundary.
- [The atomising pulsed jet](https://doi.org/10.1017/jfm.2025.218) reports complex
  sheet, ligament, droplet, and bubble topology plus a nonconvergent numerical
  droplet peak near three grid cells. It directly motivates cutoff reporting.
- [A unified HTC multiphase model of continuum mechanics](https://doi.org/10.1016/j.jcp.2024.113553)
  develops a broad nonequilibrium continuum framework across fluids and solids,
  while its numerical examples use a restricted simplified three-phase model.
  It is a research candidate, not a selected universal multiphase model.
- A [preprint survey of isothermal and isentropic Baer-Nunziato-type models](https://arxiv.org/abs/2407.06919)
  details hyperbolicity, symmetrization, entropy pairs, relaxation, and physical
  constraints. It supports model-specific admissibility gates.
- [A curl-free finite-volume and finite-difference two-phase scheme](https://doi.org/10.1007/s10915-024-02733-9)
  preserves the selected model's relative-velocity curl constraint to machine
  precision in the absence of algebraic source terms. This motivates
  model-specific executable invariant tests, not a generic multiphase
  guarantee.
- [Evaporating turbulent jet-spray DNS](https://arxiv.org/abs/2010.07689)
  reports clustering and heterogeneous histories that violate naive local
  isolated-droplet assumptions.
- [Statistical turbulent aerosol dispersal](https://doi.org/10.1103/PhysRevFluids.10.054302)
  supports reporting realization variability and ensembles instead of only a
  mean indoor concentration.
- [Sandia aerosol transport and deposition report](https://www.osti.gov/servlets/purl/1675151)
  connects response time, Stokes behavior, settling, inertia, diffusion, and
  deposition mechanisms.
- [Brennen: Cavitation and Bubble Dynamics](https://media.library.caltech.edu/CaltechBOOK%3A1995.001/chap2.htm)
  derives Rayleigh-Plesset dynamics and states their assumptions.
- [Minnaert: musical air bubbles](https://doi.org/10.1080/14786443309462277)
  provides the classic isolated-bubble resonance model.
- [Detaching-bubble acoustics](https://doi.org/10.1103/xshn-mnb8) and its
  [open experimental dataset](https://doi.org/10.57745/Y1XCZM) support deriving
  underwater amplitude from evolving radius, neck, and detachment dynamics.
- [NASA rarefied CFD and DSMC comparison](https://ntrs.nasa.gov/citations/20230013741)
  discusses continuum-breakdown criteria and rarefied-model applicability.
- [NASA rocket thrust equation](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/rocket-thrust-equation/)
  supports momentum and pressure thrust, including vacuum operation.
- [NASA ideal rocket equation](https://www1.grc.nasa.gov/beginners-guide-to-aeronautics/ideal-rocket-equation/)
  provides the mass-ratio and delta-v reference.

## Mixture chemistry, phase change, odor, and exposure

- [Suarez et al.: gases responsible for human-flatus odor](https://pmc.ncbi.nlm.nih.gov/articles/PMC1727181/)
  is an original 16-subject study that measured hydrogen sulfide, methanethiol,
  and dimethyl sulfide under a specific collection and provocation protocol. It
  supports species-resolved optional Earth-biological priors, not a universal
  recipe, a complete odor model, or an identity inference.
- The [NIST Chemistry WebBook](https://webbook.nist.gov/) supplies referenced
  species thermochemistry, phase-change, vapor-pressure, and Henry-law data where
  available. Coverage, method, uncertainty, and source revision remain
  species-specific rather than becoming one trusted-property flag.
- [NASA Chemical Equilibrium with Applications](https://www.nasa.gov/glenn/research/chemical-equilibrium-with-applications/)
  and its [RP-1311 formulation](https://ntrs.nasa.gov/api/citations/19950013764/downloads/19950013764.pdf?attachment=true)
  support equilibrium composition, mixture properties, condensed phases, and
  ionized-species reference cases. Equilibrium calculations do not supply
  finite-rate reaction history or an exterior kinetic mechanism.
- [NASA/TP-20230015593](https://ntrs.nasa.gov/citations/20230015593)
  relates ideal-mixture thermodynamics, equilibrium constants, reversible
  reaction kinetics, free energy, entropy, and time-integration stability. It
  supports future reaction-network verification obligations, not a decision to
  add reactions to the current reservoir model.
- [Pankow's gas-particle partitioning model](https://doi.org/10.1016/1352-2310(94)90093-0)
  shows that secondary aerosol partition is an additional thermodynamic model,
  not an automatic consequence of enabling particles. Primary emitted droplets
  and particles remain distinct from condensate or aerosol formed downstream.
- The [NASA JPL atmospheric kinetics evaluation](https://science.jpl.nasa.gov/projects/data-evaluation/)
  provides critically evaluated reaction and photochemical data. It motivates
  versioned exterior mechanisms with explicit oxidants, radiation, phases,
  surfaces, and validity, not a universal ambient-chemistry switch.
- [Greenman et al.](https://pubmed.ncbi.nlm.nih.gov/14691119/) measured different
  concentration-response behavior for eight odorants and a small judge panel.
  It supports compound-dependent, uncertain observer models but is an oral-odor
  study, not flatus calibration or universal perception.
- The official [NIOSH hydrogen-sulfide guide](https://www.cdc.gov/niosh/npg/npgd0337.html)
  states that olfactory fatigue makes smell unreliable as a warning. The
  [NIOSH methanethiol guide](https://www.cdc.gov/niosh/npg/npgd0425.html),
  [ATSDR hydrogen-sulfide toxicological profile](https://www.atsdr.cdc.gov/toxprofiles/tp114-c2.pdf),
  and [EPA acute-exposure document](https://www.epa.gov/sites/default/files/2014-11/documents/hydrogen_sulfide_final_volume9_2010.pdf)
  demonstrate that health interpretation depends on compound, concentration,
  duration, route, endpoint, population, and authority. Occupational and
  emergency guidance is not a universal safe threshold or game difficulty
  scale.

These sources require separate bulk-mixture, trace-inventory, reaction,
phase-equilibrium, aerosol, exterior-chemistry, observer-detection, and hazard
capabilities. A passive trace approximation needs a declared mass, energy, and
property-error bound. Missing exposure context produces an explicit refusal.
Detectability cannot imply toxicity, lack of detection cannot imply safety, and
composition cannot justify diet, disease, identity, or protected-trait claims.

## Thermophysical, plasma, and stellar profiles

- [NIST REFPROP](https://doi.org/10.18434/T4/1502528) provides reference
  thermophysical properties for many fluids and mixtures. Integration requires
  a separate license review.
- [NIST humid-air thermodynamics review](https://tsapps.nist.gov/publication/get_pdf.cfm?pub_id=935265)
  documents humid-air mixture behavior and model limits.
- [NRL Plasma Formulary 2023](https://www.nrl.navy.mil/Portals/38/PDF%20Files/NRL_Plasma_Formulary_2023.pdf)
  provides plasma scale and regime diagnostics.
- [NASA CCMC AWSoM model](https://ccmc.gsfc.nasa.gov/models/SWMF~AWSoM_R~1.0/)
  demonstrates the MHD, thermal, wave, and kinetic ingredients of a serious
  solar-wind profile.

## Relativity, extra dimensions, strings, and cosmology

- The [relativistic fluid dynamics review](https://link.springer.com/article/10.1007/s41114-021-00031-6)
  covers conserved currents, compact objects, equations of state, and numerical
  methods. It supports explicit relativistic profiles, not extrapolation by an
  ordinary gas solver.
- [GW150914](https://doi.org/10.1103/PhysRevLett.116.061102) directly detected a
  gravitational-wave signal consistent with a binary black-hole merger and
  strong-field general relativity. This evidence supports the theory in tested
  observables; it does not validate an arbitrary imagined source, collapse
  geometry, or dense-matter closure.
- The [standard numerical-relativity testbeds](https://arxiv.org/abs/gr-qc/0305023)
  provide shared linear-wave, gauge-wave, and cosmological fixtures for exposing
  formulation, gauge, boundary, and stability failures. A black-hole-formation
  claim additionally needs matter, constraint convergence, horizon diagnostics,
  and applicable initial data.
- The current [Particle Data Group extra-dimensions review](https://pdg.lbl.gov/2025/reviews/rpp2025-rev-extra-dimensions.pdf)
  derives Kaluza-Klein reduction on a circle, including the mode spectrum and
  effective coupling, and summarizes model-dependent force-law, astrophysical,
  and collider limits. A verified mode calculation does not establish an extra
  dimension in nature.
- [Arkani-Hamed, Dimopoulos, and Dvali](https://arxiv.org/abs/hep-ph/9803315)
  and [Randall and Sundrum](https://arxiv.org/abs/hep-ph/9905221) are primary
  sources for flat large-extra-dimension and warped five-dimensional scenarios.
  They are specific speculative models, not generic portal mechanics.
- [Polchinski's D-brane result](https://arxiv.org/abs/hep-th/9510017) identifies
  Dirichlet branes as charged objects in Type II string theory on which open
  strings have specified boundary conditions. It does not make a brane an
  observed material membrane or a route between universes.
- The [current scale-separation review](https://arxiv.org/abs/2311.12105)
  documents achievements and limitations of string compactifications. A string
  pack must name its theory, critical dimension, background, compactification,
  tension, coupling, sectors, state, and approximation rather than expose a
  free-form dimension slider.
- [Hawking's particle-creation calculation](https://doi.org/10.1007/BF02345020)
  supports a separate semiclassical quantum-field-on-curved-spacetime model.
  It is not direct empirical observation of astrophysical evaporation.
- [Strominger and Vafa](https://arxiv.org/abs/hep-th/9601029) derive microscopic
  entropy for a class of five-dimensional extremal BPS black holes. The result
  cannot be generalized in the interface to arbitrary astrophysical or emitted
  black holes.
- [Donoghue's gravity effective-field-theory calculation](https://arxiv.org/abs/gr-qc/9405057)
  separates controlled low-energy quantum corrections from unknown
  high-energy completion. Planck-scale extrapolation without another justified
  model must therefore fail explicitly.
- The current [Particle Data Group Big-Bang review](https://pdg.lbl.gov/2025/reviews/rpp2025-rev-bbang-cosmology.pdf)
  derives FLRW evolution, redshift, thermal history, and limiting radiation,
  matter, and vacuum solutions. A homogeneous Big Bang case is cosmological
  initial data, not an explosion from a localized reservoir into pre-existing
  space.
- The current [Particle Data Group inflation review](https://pdg.lbl.gov/2025/reviews/rpp2025-rev-inflation.pdf)
  and the primary [Planck inflation analysis](https://arxiv.org/abs/1807.06211)
  show that observations constrain model families but do not select one unique
  inflaton potential or validate the classical `t = 0` boundary.
- [Unruh's acoustic-horizon paper](https://doi.org/10.1103/PhysRevLett.46.1351)
  derives a black-hole-like wave equation for sound in transonic flow. The
  [2026 Analogue Gravity review](https://doi.org/10.1007/s41114-026-00064-9)
  surveys the wider program. An acoustic analogue preserves named propagation
  structure, not dynamical Einstein gravity, black-hole ontology, or quantum
  gravity evidence.

The implementation consequence is a visible epistemic ladder:
`established_physics`, `research_toy`, `speculative_model`, `analogy`, and
`fictional_axiom`. This Lab assessment remains separate from code verification,
solution verification, empirical support, and scenario applicability. Current
experimental constraints and assessments carry review dates instead of being
embedded as timeless law facts.

## Dimensional analysis and numerical proof

- [Buckingham: On Physically Similar Systems](https://doi.org/10.1103/PhysRev.4.345)
  is the original Pi-theorem formulation.
- [BIPM SI Brochure, 9th edition version 4.01](https://www.bipm.org/en/publications/si-brochure)
  is the current 2026 reference for the International System of Units and the
  exact numerical values of its defining constants. The first Earth law profile
  adopts those unit definitions; they do not define a source physiology or a
  scalar fart unit.
- [BIPM SI Reference Point 1.0.0](https://www.bipm.org/en/-/2026-06-18-the-first-stable-version-of-the-si-reference-point)
  is the first stable machine-actionable representation of core SI reference
  information. A runtime would use a reviewed, pinned local representation,
  never live network resolution, and redistribution remains subject to license
  review.
- The [International Vocabulary of Metrology](https://doi.org/10.59161/JCGM200-2012)
  distinguishes measurands, calibration, metrological traceability, and
  uncertainty concepts used by the Reference Pfft procedure.
- [Barth and Ohlberger: finite-volume methods](https://ntrs.nasa.gov/citations/20030020790)
  provides a foundation for conservative discretization.
- [Zhang and Shu: positivity-preserving Euler schemes](https://doi.org/10.1016/j.jcp.2010.08.016)
  supports positive density and pressure under explicit numerical conditions.
- [Sayyari and Yamaleev: implicit positivity-preserving entropy-stable BDF2](https://arxiv.org/abs/2608.20103)
  is a current research candidate for unsteady compressible viscous flow. Its
  stated stability and positivity properties do not eliminate application-level
  convergence and validation work.
- [Yang and Fu: positivity and entropy behavior on curvilinear AMR](https://arxiv.org/abs/2604.21600)
  documents conservation, admissibility, and a real tradeoff between one
  high-order mortar construction and provable entropy stability.
- [Roache: Method of Manufactured Solutions](https://doi.org/10.1115/1.1436090)
  provides a code-verification method independent of physical validation.
- [NASA verification and validation tutorial](https://www.grc.nasa.gov/www/wind/valid/tutorial/tutorial.html)
  separates numerical verification from physical validation.
- [NASA grid-convergence guidance](https://www.grc.nasa.gov/www/wind/valid/tutorial/spatconv.html)
  gives observed-order and Grid Convergence Index practices.
- [JCGM Guide to the Expression of Uncertainty in Measurement](https://doi.org/10.59161/JCGM100-2008E)
  supports explicit uncertainty categories and reporting.
- The 2026 JCGM [amendment on nonlinearity in measurement models](https://doi.org/10.59161/PPDI3267)
  and [GUM-5 worked examples](https://doi.org/10.59161/YNLY8209) are required
  review inputs when a certificate propagates measurement uncertainty through a
  nonlinear regime classifier or derived measured observable.
- [NIST numerical reproducibility program](https://www.nist.gov/programs-projects/numerical-reproducibility)
  motivates careful cross-platform reproducibility contracts.
- [Salmon et al.: counter-based random numbers](https://doi.org/10.1145/2063384.2063405)
  supports independently addressable deterministic streams.
- [RFC 8785: JSON Canonicalization Scheme](https://www.rfc-editor.org/rfc/rfc8785.html)
  defines canonical JSON suitable for stable metadata hashing.
- [NISTIR 8298](https://doi.org/10.6028/NIST.IR.8298) frames CFD verification,
  validation, and uncertainty as distinct evidence activities.

## CPU, GPU, and numerical language choices

- The current [CUDA Programming Guide](https://docs.nvidia.com/cuda/cuda-programming-guide/)
  documents scientific GPU execution, floating-point behavior, and multi-GPU
  facilities. It also warns that bitwise determinism depends on specified
  hardware and execution conditions.
- The [CUDA multi-GPU guide](https://docs.nvidia.com/cuda/cuda-programming-guide/03-advanced/multi-gpu-systems.html)
  covers contexts, decomposition, peer transfers, synchronization, and MPI or
  communication-library integration. Multi-GPU support is therefore a distinct
  algorithm and verification milestone, not an automatic switch.
- The [HIP porting guide](https://rocm.docs.amd.com/projects/HIP/en/latest/how-to/hip_porting_guide.html)
  defines HIP as a C++ runtime and kernel language for AMD GPUs with close CUDA
  correspondence. Portability still requires independent AMD evidence.
- Apple's [Metal compute documentation](https://developer.apple.com/documentation/metal/compute-passes)
  supports native parallel compute on Apple GPUs. Feature and precision
  requirements must be queried per target rather than assumed from the API name.
- [Kokkos backend configuration](https://kokkos.org/kokkos-core-wiki/get-started/configuration-guide.html)
  supports CPU, CUDA, HIP, and SYCL execution spaces, but currently selects one
  device backend per build. It is the planned C++20 field-kernel layer, packaged
  as separate first-party backends. Its proof surface and lack of Metal and MPI
  support remain explicit costs.
- [SYCL](https://www.khronos.org/sycl/) is a standards-based C++ portability
  candidate. It is not selected until project kernels demonstrate target
  coverage, accuracy, tooling, and competitive performance.
- [Mojo 1.0](https://mojolang.org/releases/v1.0.0/) shipped on 2026-08-11 and
  begins a stability policy while deliberately stabilizing only a small initial
  standard-library surface. Its
  [system requirements](https://mojolang.org/docs/requirements/) still report no
  native Windows toolchain. Apple GPU precision, cross-compilation, packaging,
  profiling, MAX runtime dependencies, and production CFD evidence remain gates.
  Mojo therefore stays an isolated research backend.

The production choice is a safe Rust control and scalar CPU-reference core, an
optional C++20 Kokkos field library built separately for CPU, CUDA, HIP, and
SYCL behind a narrow C ABI, and optional non-certifying Metal preview kernels.
The ordinary executable remains CPU-complete and free of accelerator
dependencies. See [COMPUTE.md](COMPUTE.md).

## Model ensembles and scientific machine learning

- ECMWF explains that an ensemble represents uncertainty through perturbed
  initial conditions and model formulation in its
  [forecast-uncertainty overview](https://www.ecmwf.int/en/research/modelling-and-prediction/quantifying-forecast-uncertainty).
  Its current [AIFS v2 data service](https://www.ecmwf.int/en/forecasts/datasets/aifs-machine-learning-data)
  provides deterministic and ensemble learned forecasts alongside the
  physics-based IFS. This motivates plural model guidance, not a transfer of
  weather skill or institutional authority to F.A.R.T. Lab.
- [GenCast](https://www.nature.com/articles/s41586-024-08252-9) evaluates a
  stochastic learned weather ensemble with proper probabilistic and joint
  spatiotemporal criteria rather than only one deterministic point error. It
  motivates explicit member-generation and calibration contracts.
- [NeuralGCM](https://www.nature.com/articles/s41586-024-07744-y) combines a
  numerical dynamical core with learned parameterizations and reports both
  weather and climate experiments. Its documented failure to extrapolate to
  substantially different future climates is direct evidence for visible
  training-domain and OOD boundaries.
- [Fourier Neural Operator](https://openreview.net/forum?id=c8P9NQVtmnO) and
  [ML-accelerated CFD](https://doi.org/10.1073/pnas.2101784118) demonstrate
  learned operator and correction patterns for PDE calculations. They do not
  establish one universal PDE solver or justify removing the reference solver.
- [Duraisamy](https://doi.org/10.1103/PhysRevFluids.6.050504) emphasizes
  model-consistent training, physical constraints, and generalization limits
  for machine-learning-augmented turbulence closures.
- [Shankar et al.](https://doi.org/10.1103/PhysRevFluids.10.024605) report that
  solver-in-the-loop differentiable closure training generalizes better than
  offline learning in their tested flows and use ensembles to study closure
  uncertainty. This supports qualifying learned closures inside the coupled
  solver rather than only against saved labels.
- [Zhang and Shu](https://doi.org/10.1016/j.jcp.2010.08.016) provide classical
  positivity-preserving high-order conservation-law methods. Learned fluxes or
  closures still pass solver-owned density, pressure, and energy admissibility
  checks; a physics penalty is not a proof.
- [Gneiting and Raftery](https://doi.org/10.1198/016214506000001437) define
  proper scoring rules for probabilistic forecasts. Probability, calibration,
  coverage, and sharpness are claimed only for a declared ensemble population,
  observable, domain, and horizon.
- The 2025
  [critical assessment of ML in fluid dynamics](https://doi.org/10.1103/8t52-mtb9)
  emphasizes unresolved generalization, data, validation, and community
  benchmark problems. It supports starting with one bounded integral-output
  surrogate and a preregistered baseline rather than an end-to-end learned
  replacement.

The architecture consequence is the separate model, implementation, immutable
artifact, run, ensemble, and comparison identities specified in
[MODELS.md](MODELS.md). Numerical, initial-condition, parameter, structural,
closure, learned, and multi-model spreads do not share probability semantics by
default. A learned model cannot be the sole judge of its own domain, uncertainty,
or correctness.

## Scientific workflow, causality, and software correctness

- [W3C PROV-DM](https://www.w3.org/TR/prov-dm/) supplies a domain-neutral model
  for entities, activities, derivations, and provenance constraints. The Lab
  provenance graph borrows those distinctions without requiring a web runtime.
- [Kennedy: Relational Parametricity and Units of Measure](https://www.microsoft.com/en-us/research/publication/relational-parametricity-and-units-of-measure/)
  connects a type system for units with invariance under unit changes. It
  supports dimension-safe core APIs, not a claim that static types replace
  runtime law-profile validation.
- [Global Sensitivity Analysis: The Primer](https://doi.org/10.1002/9780470725184)
  supports reporting how uncertainty in inputs and assumptions affects model
  outputs. Interactive local sensitivity and slower global studies need separate
  cost and interpretation rules.
- [Causal testing for scientific modeling software](https://arxiv.org/abs/2209.00357)
  explores causal inference and metamorphic relations for scientific programs.
  F.A.R.T. Lab will use independently justified metamorphic properties, such as
  unit invariance and similarity scaling, rather than treating any relation as
  automatic proof.
- The [National Academies reproducibility report](https://doi.org/10.17226/25303)
  distinguishes computational reproducibility from broader scientific
  replication. That distinction informs record, case-result, applicable
  occurrence identities, and certificate claims.

## Learning, explanation, and auditory display

- [Kapur: Productive Failure in Learning Math](https://doi.org/10.1111/cogs.12107)
  reports improved conceptual understanding and transfer when problem solving
  precedes instruction in its studied setting. The project's predict, evaluate,
  explain, vary, transfer loop is a hypothesis to test, with Emit used only
  where applicable, not a guaranteed effect.
- [Improving Comprehension of Numbers in the News](https://www.microsoft.com/en-us/research/publication/improving-comprehension-of-numbers-in-the-news/)
  reports controlled experiments in which contextual perspectives improved
  numerical recall and estimation. Explanation cards should connect absurd
  outputs to familiar scale without substituting analogy for units.
- The [NSF Sonification Report](https://digitalcommons.unl.edu/psychfacpub/444/)
  defines sonification as nonspeech audio used to convey information and calls
  for perceptual testing. Procedural audio and data sonification share
  retained-case provenance, but their entertainment and information goals are
  evaluated separately.
- [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770-5-202311-I/en)
  defines program-loudness and true-peak measurement algorithms. It supports
  reproducible measurement, not one mandatory artistic target or a substitute
  for safe monitor gain.
- [ITU-T H.872](https://www.itu.int/epublications/publication/itu-t-h-872-2024-10-safe-listening-for-video-gameplay-and-esports)
  defines safe-listening provisions for video gameplay and esports, including
  information, controls, loudness, and true-peak targets. The Lab applies its
  software profile to idents, stems, mixes, transitions, and representative long
  Chill sessions while retaining independent dynamic-range controls.
- [ITU-R BS.1534-3](https://www.itu.int/rec/R-REC-BS.1534-3-201510-I/en)
  and [ITU-R BS.1116-3](https://www.itu.int/rec/R-REC-BS.1116-3-201502-I/en)
  provide controlled methods for intermediate and small audio impairments.
  Listening tests for realism, mapping quality, transitions, and fatigue need
  different stimuli and questions.

## Music generation and radio production

- The [Eleven Music v2 release](https://elevenlabs.io/docs/changelog/2026/6/15)
  documents `music_v2`, structured plans, compose, streaming, and upload API
  support.
- The official [compose endpoint](https://elevenlabs.io/docs/api-reference/music/compose)
  documents prompt or composition-plan input, explicit `model_id`, output
  formats, duration limits, and a seed that improves consistency without
  guaranteeing exact reproduction after service changes.
- The [composition-plan guide](https://elevenlabs.io/docs/eleven-api/guides/how-to/music/composition-plans)
  supports ordered v2 chunks with styles, lyrics, and durations. The pipeline
  freezes accepted audio bytes because a provider seed is not an archive.
- The [music quickstart](https://elevenlabs.io/docs/eleven-api/guides/cookbooks/music)
  documents detailed responses containing audio and the resolved plan and
  rejects artist, song, and copied-lyric references.
- [Eleven Music model-specific terms](https://elevenlabs.io/eleven-music-model-specific-terms),
  [Music Terms](https://elevenlabs.io/music-terms), and plan rights can change
  independently from this repository's Apache License 2.0. Generated assets
  therefore require a project rights decision at release time. Provider access
  never runs during ordinary CI or becomes a player dependency.
- The [USPTO sound-mark examples](https://www.uspto.gov/trademarks/soundmarks/trademark-sound-mark-examples)
  confirm that audio signatures can function as registered source identifiers,
  including the familiar cinema reference that motivated this feature. The
  project creates an independently specified gesture and performs similarity
  review rather than treating genre or technical differences as clearance.
- The USPTO's [sound-mark filing guidance](https://www.uspto.gov/trademarks/basics/mark-drawings-trademarks)
  requires an audio reproduction and detailed written description for a sound
  mark. F.A.R.T. Lab preserves a canonical master and description even if no
  registration is pursued.

## Agent environments and interoperability

- [Agent Plugins 1.0.0](https://agent-plugins.org/specification) defines a
  portable root manifest, immediate skill discovery, and MCP connection
  configuration with resolved-path containment. It does not define A2A play
  semantics. The [integration decision](AGENT_INTEGRATION.md) ships a tested
  CLI skill now and retains explicit service and conformance gates.
- The [MCP 2026-07-28 release](https://blog.modelcontextprotocol.io/posts/2026-07-28/)
  removes the initialize handshake and protocol session, adds discovery and
  header routing, moves long-running Tasks into an extension, and deprecates
  Roots, Sampling, Logging, and legacy HTTP+SSE. Stateful games should return
  explicit application handles. The September 2026 review found stable
  [Rust `rmcp` 3.2.0](https://github.com/modelcontextprotocol/rust-sdk/releases/tag/rmcp-v3.2.0)
  and Go SDK 1.7.0 support for the revision. The project requires the
  revision-specific conformance gate even when an SDK is stable.
- The official [MCP conformance framework](https://github.com/modelcontextprotocol/conformance)
  validates messages and scenarios for declared protocol revisions. Its
  2026-07-28 coverage and open harness issues must be pinned and reported rather
  than hidden in a permanent expected-failure baseline.
- The [A2A 1.0.0 specification](https://a2a-protocol.org/v1.0.0/specification/)
  defines Agent Cards, skills, messages, tasks, artifacts, streaming, bindings,
  authorization, and capability equivalence. The latest reviewed patch is
  [v1.0.1](https://github.com/a2aproject/A2A/releases/tag/v1.0.1), while wire
  negotiation remains `1.0`.
- The official [A2A and MCP comparison](https://github.com/a2aproject/A2A/blob/main/docs/topics/a2a-and-mcp.md)
  treats MCP as agent-to-tool interoperability and A2A as coordination between
  autonomous agents. F.A.R.T. Lab keeps them as sibling adapters.
- The [A2A TCK](https://github.com/a2aproject/a2a-tck) tests declared protocol
  bindings, while the [A2A ITK](https://github.com/a2aproject/a2a-itk) exercises
  cross-SDK and multi-hop behavior. Using an SDK is not itself conformance.
- [Gymnasium's environment API](https://gymnasium.farama.org/api/env/) separates
  natural termination from budget truncation. [PettingZoo](https://pettingzoo.farama.org/)
  provides sequential and simultaneous multi-agent environment contracts.
- [TALES](https://arxiv.org/abs/2504.14128) and its
  [official suite](https://github.com/microsoft/tale-suite) show long-horizon
  failure from lost evidence, incorrect inferences, and undiscovered mechanics
  across deterministic text adventures.
- [BALROG](https://arxiv.org/abs/2411.13543) and its
  [official environment](https://github.com/balrog-ai/BALROG) motivate
  procedural worlds, partial progress, held-out instances, and separate visual
  and language tracks over action horizons reaching far beyond short tool use.
- [ORAK](https://arxiv.org/abs/2506.03610) and its
  [official repository](https://github.com/krafton-ai/ORAK) provide direct
  precedent for text and visual game agents connected through MCP.
- [GameWorld](https://arxiv.org/abs/2604.07429) normalizes semantic and GUI
  actions into a budgeted event space and compares paused and real-time play.
  Its own level labels and limited reported human baseline are not adopted as a
  universal standard.
- [OmniGameArena](https://arxiv.org/abs/2606.09826) motivates measuring
  improvement over repeated play and transfer to held-out variants rather than
  reporting only cold-start completion.
- The name ClawBench is currently ambiguous. The
  [claw-bench repository](https://github.com/claw-bench/claw-bench) is a generic
  pytest task suite whose public counts are inconsistent, while
  [ShellBench](https://github.com/openclaw/shellbench) formerly used the same
  name and emphasizes trace and reliability analysis. Neither establishes a
  scientific meaning for `Level 4`; both are implementation references only.

## Culture, religion, and public interest

- [Harvard's Religious Literacy Project](https://rpl.hds.harvard.edu/what-we-do/our-approach/core-principles)
  treats religions as internally diverse, changing, embedded in culture, and
  shaped by power. A world therefore cannot receive one deterministic religious
  or moral rule from its environment.
- [UNESCO's ethical principles for intangible cultural heritage](https://ich.unesco.org/en/ethics-and-ich-00866)
  emphasize community participation, diversity, consent, and customary access.
  Sacred or private contexts are boundaries, not random comic props.
- The [UNESCO Recommendation on the Ethics of Artificial Intelligence](https://www.unesco.org/en/artificial-intelligence/recommendation-ethics)
  supports accountable human oversight, diversity, bias assessment, and digital
  access in generated-content and agent systems.
- The [United Nations Declaration on the Rights of Indigenous Peoples](https://www.un.org/development/desa/indigenouspoples/wp-content/uploads/sites/19/2018/11/UNDRIP_E_web.pdf)
  protects Indigenous cultural, intellectual, religious, and spiritual material
  and makes real provenance, authority, consent, correction, and withdrawal
  necessary for any high-affinity authored pack.
- The [Design Justice Network Principles](https://designjustice.org/read-the-principles)
  center people affected by design decisions and support focused, compensated
  review when content closely resembles a living community.
- The [WHO and UNICEF Joint Monitoring Programme](https://washdata.org/reports)
  documents sanitation and privacy as material inequalities. Poverty,
  inadequate sanitation, incontinence, and involuntary anatomy are not spectacle
  or shorthand for lesser personhood.
- [Bringing Dark Patterns to Light](https://www.ftc.gov/reports/bringing-dark-patterns-light)
  documents manipulative interface practices. The complete core stays offline,
  account-free, telemetry-free, and free of streaks, fear of missing out, loot
  boxes, and pay-to-win systems.
- [WCAG 2.2](https://www.w3.org/TR/WCAG22/) and the Xbox Accessibility
  Guidelines inform equivalent meaning, controllable timing, input alternatives,
  captions, and clear state across terminal and native surfaces.
- The [Stanford Encyclopedia of Philosophy overview of Japanese aesthetics](https://plato.stanford.edu/entries/japanese-aesthetics/)
  supplies historical and philosophical context for impermanence, `wabi`, and
  `sabi`. It does not turn them into interchangeable branding phrases.
- The Government of Japan's discussion of
  [`ichigo ichie`](https://www.gov-online.go.jp/eng/publicity/book/hlj/html/202112/202112_05_en.html)
  supports the one-encounter framing. The implementation adopts impermanence and
  attention, not decorative Japanese motifs or claims of cultural ownership.

These sources do not certify generated humor as respectful or funny. Structural
checks catch predictable failures; situated people judge meaning, dignity, and
comic quality.

## Procedural play, narrative, and accessibility

- [Procedural Content Generation in Games](https://www.pcgbook.com/) covers
  grammars, search, quests, stories, and generator evaluation.
- [Storylets design space](https://mkremins.github.io/publications/Storylets_SketchingAMap.pdf)
  provides a formal basis for modular, state-conditioned narrative beats.
- [MDA framework](https://www.cs.northwestern.edu/~hunicke/MDA.pdf) supports
  designing mechanics from desired player experiences.
- [Motivational model of game engagement](https://journals.sagepub.com/doi/pdf/10.1037/a0019440?download=true)
  supports competence, autonomy, and relatedness over a pure magnitude grind.
- [Random123](https://random123.com/) provides practical counter-based random
  generators for stable named streams.
- [Xbox Accessibility Guidelines](https://learn.microsoft.com/en-us/xbox/accessibility/guidelines)
  covers text, contrast, narration, inputs, motion, photosensitivity, difficulty,
  time limits, and documentation.
- [Microsoft Gaming Accessibility Testing guidance](https://learn.microsoft.com/en-us/xbox/accessibility/mgats)
  supports involving players with disabilities once a representative slice is
  stable, followed by remediation and retesting rather than a final-release-only
  review.
- [Accessible Player Experiences](https://accessible.games/accessible-player-experiences/)
  frames accessibility through concrete player experience patterns.

## CLI, archives, terminal UI, and native delivery

- [Command Line Interface Guidelines](https://clig.dev/) supports a human-first,
  composable, predictable command experience.
- [GNU argument syntax conventions](https://sourceware.org/glibc/manual/latest/html_node/Argument-Syntax.html)
  support `--` as the option terminator and `-` as a conventional standard
  stream operand.
- [Go signal documentation](https://go.dev/pkg/os/signal/#hdr-SIGPIPE)
  defines the native fd 1 and fd 2 `SIGPIPE` behavior preserved by the CLI.
- [The Update Framework](https://theupdateframework.io/) defines signed metadata
  roles and defenses against rollback, freeze, and mix-and-match attacks used by
  the standalone update design.
- [Sigstore verification documentation](https://docs.sigstore.dev/cosign/verifying/verify/)
  supports identity and transparency-bundle verification for release artifacts.
- [clap derive](https://docs.rs/clap/latest/clap/_derive/),
  [completion generation](https://docs.rs/clap_complete/latest/clap_complete/),
  and [manual generation](https://docs.rs/clap_mangen/latest/clap_mangen/struct.Man.html)
  support one typed Rust command model.
- [Rust terminal detection](https://doc.rust-lang.org/std/io/trait.IsTerminal.html)
  supports correct interactive and piped behavior.
- [Ratatui backends](https://ratatui.rs/concepts/backends/) and
  [snapshot testing](https://ratatui.rs/recipes/testing/snapshots/) support the
  cross-platform terminal dashboard and cell-buffer tests.
- [NO_COLOR](https://no-color.org/) defines a widely used opt-out convention.
- [JSON Schema 2020-12](https://json-schema.org/draft/2020-12) supports versioned
  machine-readable contracts.
- [Apache Arrow format](https://arrow.apache.org/docs/format/Columnar.html)
  supports large typed time histories behind an isolated archive layer.
- [PKWARE ZIP APPNOTE](https://support.pkware.com/pkzip/appnote) defines the
  proposed package container and reader hazards that must be handled.
- [Rust random reproducibility](https://rust-random.github.io/book/crate-reprod.html)
  explains why generator choice and version must be pinned.
- [Microsoft RIFF/WAVE structure](https://learn.microsoft.com/en-us/windows/win32/xaudio2/resource-interchange-file-format--riff-)
  defines the initial offline audio container.
- [Godot AudioStreamGenerator](https://docs.godotengine.org/en/latest/classes/class_audiostreamgenerator.html)
  supports native procedural playback.
- [godot-rust compatibility](https://godot-rust.github.io/book/toolchain/compatibility.html)
  and [Godot GDExtension packaging](https://docs.godotengine.org/en/stable/engine_details/engine_api/gdextension/gdextension_file.html)
  define the native extension boundary.
- [Godot export documentation](https://docs.godotengine.org/en/stable/tutorials/export/exporting_projects.html)
  covers native build exports.
- [Godot AccessibilityServer](https://docs.godotengine.org/en/stable/classes/class_accessibilityserver.html)
  and [GUI navigation](https://docs.godotengine.org/en/stable/tutorials/ui/gui_navigation.html)
  support native accessibility and input design.
- [Apple notarization requirements](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution)
  and [Microsoft SignTool](https://learn.microsoft.com/en-us/windows/win32/seccrypto/signtool)
  define native signing requirements.
- [cargo-dist configuration](https://axodotdev.github.io/cargo-dist/book/reference/config.html)
  is a possible release scaffold that must be pinned and reviewed before use.

## Catalog identity and bounded lookup

- [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986) separates identifying a
  resource from interacting with it and leaves scheme-specific resolution to
  the scheme. The Lab therefore treats opaque references as identity material,
  not proof that anything was accessed, resolved, or trusted. Current candidate
  tokens are not URIs and reserve no URI scheme.
- [RFC 6943](https://www.rfc-editor.org/rfc/rfc6943), an Informational RFC,
  distinguishes comparing two identifiers from deciding whether different
  identifiers refer to the same entity and documents the security consequences
  of inconsistent comparison algorithms. The Lab therefore versions one exact
  comparison rule and treats inequality only as a pairwise token result. It
  adopts no identifier class, principal, resource, URI, canonicalization, or
  security-policy model from the RFC.
- [W3C PROV-DM](https://www.w3.org/TR/2013/REC-prov-dm-20130430/) defines
  attribution through entities, agents, and responsibility, and treats
  provenance as information used in a separate trust judgment. The Lab's
  biology-neutral exact binding relation deliberately does not adopt PROV
  attribution, entity, agent, activity, responsibility, delegation, time,
  provenance, or trust semantics.
- The 28 August 2026 Candidate Recommendation Draft of
  [W3C DID Resolution v1](https://www.w3.org/TR/2026/CRD-did-resolution-1.0-20260828/)
  remains a work in progress. It keeps invalid DID input, `NOT_FOUND`, the
  returned DID document, resolution metadata, and document metadata distinct.
  The Lab adopts only that functional separation as research guidance. It does
  not adopt DID syntax, controllers, subjects, methods, registries, keys,
  services, timestamps, HTTP bindings, networks, verification claims, or the
  draft's outcomes.
- [SHACL](https://www.w3.org/TR/shacl/) demonstrates that a closed constraint
  names the exact property dimension it closes. F.A.R.T. Lab applies the same
  discipline to catalog membership without adopting RDF or SHACL as a product
  format: closure over one supplied membership set is not closure over an
  external catalog or over possible capabilities.
- [RFC 6920](https://www.rfc-editor.org/rfc/rfc6920) is relevant to a future
  algorithm-qualified content identity. A digest can bind a name to bytes, but
  it cannot establish authority, completeness, meaning, or truth. No snapshot
  digest or canonical encoding is adopted by the current internal experiment.
- [RFC 9162](https://www.rfc-editor.org/rfc/rfc9162) defines Merkle inclusion
  proofs and append-only consistency proofs. Those do not by themselves prove
  general nonmembership, so the current bounded experiment checks the complete
  in-process set and leaves authenticated remote lookup to later review.

## Language, scripts, and observer communication

- [Unicode Locale Data Markup Language](https://unicode.org/reports/tr35/)
  defines the current CLDR model for locale identifiers, numbers, units, dates,
  messages, and related data. The Lab stores semantic values independently and
  applies these conventions only at presentation and input boundaries.
- [Unicode Bidirectional Algorithm](https://www.unicode.org/reports/tr9/)
  defines bidirectional ordering behavior. Terminal and native surfaces must be
  tested with real right-to-left text, isolates, hostile control characters,
  cursor movement, selection, and mixed scientific notation.
- [Project Fluent](https://projectfluent.org/) is a candidate localization model
  because it lets translators control grammar and expression without assembling
  sentences from fragments. Adoption still requires dependency and terminal
  rendering review.
- The NASA History volume
  [*Archaeology, Anthropology, and Interstellar Communication*](https://www.nasa.gov/history/history-publications-and-resources/nasa-history-series/archaeology-anthropology-and-interstellar-communication/),
  an edited collection rather than an agency consensus statement, examines why
  detecting structure or sharing physical regularities would not by itself
  settle interpretation. The project takes this as motivation to preserve
  competing hypotheses and exact no-mapping results instead of treating
  mathematics as a universal semantic language.
- [Project CETI](https://www.projectceti.org/research/index) describes a workflow
  combining audio, video, behavior, field robotics, synchronized annotation,
  machine learning, and playback-based validation. F.A.R.T. Lab treats this
  context-rich workflow as a design analogy, not evidence that signal structure
  alone establishes meaning or that the method generalizes across species or
  law contexts.
- Human language is one observer communication channel. Pressure, spectra,
  chemistry, fields, images, gestures, and unknown channels use the same
  capability and loss model without being forced through English prose.

## Artifacts, identity, and public remix

- The [OpenAI Terms of Use](https://openai.com/policies/terms-of-use/) state that,
  as between the user and OpenAI and to the extent permitted by law, the user
  owns output, while warning that output may not be unique and that the user
  remains responsible for it. Generated concepts still require prompt, input,
  similarity, rights, and public-release review; provider terms do not establish
  copyrightability or eliminate third-party risk.
- [QR-Bloom](https://github.com/physical-computation/qr-bloom) demonstrates a
  three-dimensional voxel tree whose top projection remains scannable. Its
  repository also credits source shapes with restrictions, so F.A.R.T. Lab uses
  only the high-level constraint as inspiration and copies no code, weights,
  meshes, or assets.
- [IBM Plex](https://github.com/IBM/plex) supplies the candidate Sans, Mono, and
  Math family under the SIL Open Font License. Fonts enter releases only through
  an explicit asset and license manifest.
- [Apache License 2.0](https://www.apache.org/licenses/LICENSE-2.0) does not grant
  permission to use licensor names or marks except for reasonable descriptive
  use. Source licensing and trademark permission therefore remain separate.
- [USPTO trademark search guidance](https://www.uspto.gov/trademarks/search)
  supports a real clearance process before locking names, marks, merchandise,
  store listings, or implied exclusivity. A repository search is not legal
  clearance.
