# What-If Mission Series: Serious Physics for Absurd Premises

[Research index](../research/README.md) · [Escape Earth flagship](ESCAPE_EARTH.md) · [Gameplay design](../GAMEPLAY.md)

Three standalone analytical missions (`#104`) teach thin-wall mechanics,
reversible thermodynamic work, and special-relativistic energy budgets with
typed out-of-domain refusals and cited order-of-magnitude ladders.

## 1. Thin-wall containment limit (`mission.containment-limit/v1`)

$$\sigma_{\text{hoop}} = \frac{p \, r}{t}, \qquad \sigma_{\text{axial}} = \frac{p \, r}{2 t}.$$

Evaluates whether an abstract cylindrical container stays within its structural
material threshold (`containment-within-limit` vs `containment-limit-exceeded`)
without biological tissue claims, and **refuses cleanly when $t / r > 0.1$**
because thick-wall Lamé stress theory is required.

```sh
fart mission run containment --pressure 600000 --format text
```

## 2. Matching a 15-kiloton yield (`mission.fifteen-kiloton-gap/v1`)

$$1\ \text{kt TNT} = 4.184 \times 10^{12}\ \text{J}, \qquad W = p_0 V_0 \ln\!\left(\frac{p_0}{p_b}\right) - (p_0 - p_b) V_0.$$

An ordinary $100\ \text{mL}$, $1\ \text{kPa}$ gauge reservoir stores roughly
$5 \times 10^{-4}\ \text{J}$ (~17 decades below $15\ \text{kt} = 6.276 \times 10^{13}\ \text{J}$),
requiring $\sim 4.5 \times 10^5\ \text{m}^3$ of $300\ \text{bar}$ gas. Every
run checks Redlich-Kwong compressibility $Z$ and refuses ideal-gas work when
$|Z - 1| > 0.15$.

```sh
fart mission run 15kt --predict 1e-3 --format text --no-joke
```

## 3. Gravitational binding budget (`mission.planet-binding-budget/v1`)

$$U = \frac{3 G M^2}{5 R}, \qquad v_{\text{Newton}} = \sqrt{\frac{2 U}{m}}, \qquad \gamma = 1 + \frac{U}{m c^2}.$$

For $0.12\ \text{g}$ of gas against Earth's gravitational binding energy
($\approx 2.24 \times 10^{32}\ \text{J}$), naive Newtonian speed exceeds $c$,
requiring Lorentz $\gamma \approx 2 \times 10^{19}$. Superluminal Newtonian guesses
are refused explicitly and directed to special-relativistic budgets or lower-mass
bodies (`moon`, `silt-moonlet`).

```sh
fart mission run planet-binding --body earth --format json
fart mission run planet-binding --body silt-moonlet --format sr
```
