# Flagship Mission: Could a Person With a Nozzle Fart Their Way Into Orbit?

[Research index](../research/README.md) · [What-If series](WHAT_IF.md) · [Model review](../research/MODEL_REVIEW.md)

The flagship cold-gas propulsion study (`mission.escape-earth-by-nozzle/v1`, `#103`)
bridges biological gas mixtures, quasi-1D De Laval nozzle gas dynamics, and
multi-stage gravity-turn ascent physics inside a Predict -> Evaluate -> Inspect ->
Explain -> Vary -> Transfer loop.

## Governing equations

1. **Ideal calorically perfect exhaust speed:**

   $$v_e = \sqrt{2 c_p T_0 \left[1 - \left(\frac{p_e}{p_0}\right)^{(\gamma - 1)/\gamma}\right]}, \qquad I_{\text{sp}} = \frac{v_e}{g_0}, \qquad g_0 = 9.80665\ \text{m/s}^2.$$

   - Dry air at $T_0 = 310\ \text{K}$ expanding to vacuum: $v_e \approx 789\ \text{m/s}$ ($I_{\text{sp}} \approx 80.5\ \text{s}$).
   - Cold body-temperature air ($5\ \text{kPa}$ gauge) exhausting into $1\ \text{atm}$: $v_e \approx 92\ \text{m/s}$ ($I_{\text{sp}} \approx 9.4\ \text{s}$).
   - Lighter gas ($M = 20\ \text{g/mol}$, $\gamma = 1.38$) raises $v_e \propto \sqrt{T_0 / \bar{M}}$ to $\approx 968\ \text{m/s}$ in vacuum.

2. **Tsiolkovsky & structural stage limit:**

   $$\frac{m_0}{m_f} = \exp\!\left(\frac{\Delta v}{v_e}\right), \qquad \text{single-stage limit: } \frac{m_0}{m_f} < \frac{1 + \epsilon}{\epsilon}, \qquad \epsilon = \frac{m_{\text{struct}}}{m_{\text{struct}} + m_{\text{prop}}}.$$

   To avoid floating-point overflow when $m_0/m_f \approx 10^{44}$ (`5 kPa` gauge vs $1\ \text{atm}$ LEO $\Delta v$), the CLI and core emit finite $\ln(m_0/m_f)$ and $\log_{10}(m_0/m_f)$ alongside cited comparison rungs.

3. **Gravity-turn ascent losses:** `ascent::simulate_multistage_ascent` integrates radial and downrange equations over explicit timestep $\Delta t$ to report `ascent_gravity_loss_m_s`, `ascent_drag_loss_m_s`, `ascent_max_q_pa`, and `ascent_orbit_achieved`. Cold-gas Earth cases honestly terminate with `insufficient-thrust` whenever pad thrust fails $F / (m_{\text{payload}} g_0) > 1$.

## CLI & Predict-to-Transfer loop

```sh
fart mission escape-earth --variant cold-gas --predict 1e7
fart mission escape-earth --variant h2-rich --temp 1200 --stages 3
fart mission escape-earth --variant methalox --format text --no-joke
fart mission escape-earth --variant silt-moonlet --format sr
```

No empirical biological calibration or human flight capability is claimed.
