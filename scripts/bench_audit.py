"""Numerical verification for the rigid, subsonic, isothermal air bench."""
import json
import math
from pathlib import Path
import subprocess
import sys

RT = 287.05 * 293.15


def clock(dp):
    # Independent integrated pressure clock in s/m, gamma = 7/5.
    y = math.sqrt(math.expm1(math.log1p(dp / 101325) * (2 / 7)))
    return math.sqrt(7 / RT) * (y + 2 * y**3 / 3 + y**5 / 5)


def verify(rows):
    maxima = dict(t99_s=0, t90_s=0, excess_kg=0, mass_residual_kg=0)
    limits = dict(t99_s=1e-8, t90_s=1e-8, excess_kg=1e-15, mass_residual_kg=1e-15)
    orbits = set()
    for row in rows:
        dp = row["overpressure_pa"]
        scale = row["volume_ml"] / (row["area_mm2"] * row["cd"])
        for name, expected in [
            ("t99_s", scale * (clock(dp) - clock(dp * 0.01))),
            ("t90_s", scale * (clock(dp) - clock(dp * 0.1))),
            ("excess_kg", dp * row["volume_ml"] * 1e-6 / RT),
            ("mass_residual_kg", 0),
        ]:
            error = abs(row[name] - expected)
            if not error <= limits[name]:
                raise ValueError((row["record_sha256"], name, error))
            maxima[name] = max(maxima[name], error)
        trace = row["trace"]
        if not all(a[0] < b[0] and a[1] >= b[1] for a, b in zip(trace, trace[1:])):
            raise ValueError("Non-monotone release")
        for orbit in row["fictional_orbit"]["cases"]:
            orbits.add(orbit["state"])
            m = orbit["mass_g"] * 1e-3
            speed = orbit["speed_m_s"]
            if not math.isclose(speed * m, row["impulse_ns"], rel_tol=1e-12):
                raise ValueError("Momentum mismatch")
            if not 0.5 * m * speed**2 <= row["jet_energy_j"]:
                raise ValueError("Kick exceeds modeled jet energy")
    if len(rows) != 784 or orbits != {"ring", "contact", "bound", "escape"}:
        raise ValueError("Incomplete atlas")
    return {"count": len(rows), "max_abs": maxima, "limits": limits}


def fit(times):
    a, b, c, d = times
    volume = 100 * a / (b - a)
    area = c / (a - c)
    cd = (clock(930) - clock(9.3)) * volume / (area * a)
    return [math.log(volume), math.log(area), math.log(cd), math.log(d * a / (b * c))]


def crossed(binary):
    def solve(v, area, cd):
        data = subprocess.check_output([binary, "bench", str(v), str(area), str(cd), "930"])
        return json.loads(data)["t99_s"]
    a, b = solve(100, 1, .8), solve(200, 1, .8)
    reports = {}
    for name, c1, c2 in [("control", .8, .8), ("interaction", .8, .72), ("confounded", .72, .72)]:
        c, d = solve(100, 2, c1), solve(200, 2, c2)
        times = [a, b, c, d]
        x, y = b / (b - a), a / (a - c)
        jac = [[x, -x, 0, 0], [-y, 0, y, 0], [x+y-1, -x, -y, 0], [1, -1, -1, 1]]
        step = 1e-5
        for j in range(4):
            plus, minus = times.copy(), times.copy()
            plus[j] *= math.exp(step)
            minus[j] *= math.exp(-step)
            for i, (p, m) in enumerate(zip(fit(plus), fit(minus))):
                if abs((p-m)/(2*step)-jac[i][j]) > 1e-7:
                    raise ValueError("Sensitivity regression")
        # Independent log-time errors, assumed sigma 0.001 per observation.
        cov = [[sum(i*j for i, j in zip(u, v))*1e-6 for v in jac] for u in jac]
        lv, la, lc, residual = fit(times)
        inferred = [math.exp(z) for z in (lv, la, lc)]
        expected = [100, 1.25, .64] if name == "confounded" else [100, 1, .8]
        if any(abs(u-v) > 1e-6 for u, v in zip(inferred, expected)):
            raise ValueError("Incorrect inverse")
        if abs(residual - (math.log(10/9) if name == "interaction" else 0)) > 1e-7:
            raise ValueError("Holdout test failed")
        reports[name] = {"time_s": times, "inferred_ml_mm2_cd": inferred, "log_residual": residual,
                         "prediction_s": b*c/a, "log_covariance": cov}
        # Profile the separable log-time model over its three nuisance means.
        # The unique residual contrast is (+1,-1,-1,+1). Common gain drops out.
        reports[name]["separability_chi2_df1"] = residual**2 / cov[3][3]
        if name == "confounded":
            # Restrict to an interior segment of the exact flat direction.
            # Re-solve every point instead of substituting the clock formula.
            ridge = []
            for i in range(11):
                area = .9 + i / 100
                coeff = [.8 / area, 1.44 / (area + 1)]
                trial = [solve(v, area+k, coeff[k]) for k in (0, 1) for v in (100, 200)]
                cost = sum((math.log(t/ref)/.001)**2 for t, ref in zip(trial, times))
                if not cost < 1e-10:
                    raise ValueError("Equivalent conductances changed the likelihood")
                ridge.append(dict(area_mm2=area, cd=coeff, chi2=cost))
            reports[name]["equivalent_fits"] = ridge
    return reports


if __name__ == "__main__":
    print(json.dumps(crossed(Path(sys.argv[1]).resolve()), indent=2))
