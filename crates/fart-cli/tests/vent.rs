//! Controlled vent public surface and independent clock checks.
use std::ffi::OsString;
use std::io::Cursor;

fn run_cli(args: &[&str]) -> (u8, String, String) {
    let os: Vec<OsString> = args.iter().map(OsString::from).collect();
    let mut stdin = Cursor::new(Vec::<u8>::new());
    let mut stdout = Vec::new();
    let mut stderr = Vec::new();
    let code = fart_cli::run(&os, &mut stdin, &mut stdout, &mut stderr);
    (
        code,
        String::from_utf8_lossy(&stdout).into_owned(),
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

#[test]
fn dimensional_clock_and_balance() {
    // Closed form evaluated at the requested endpoints, independent of
    // the history sampler and its numerical quadrature.
    let h = |dp: f64| {
        let y = ((dp / 101325.).ln_1p() * (2. / 7.)).exp_m1().sqrt();
        7_f64.sqrt() * (y + 2. * y.powi(3) / 3. + y.powi(5) / 5.)
    };
    let rt: f64 = 287.05 * 293.15;
    for factor in [0.5, 0.625, 0.95, 1., 1.25, 1.75, 2.] {
        let (status, out, err) = run_cli(&["vent", "--ratio", &factor.to_string(), "--json"]);
        assert_eq!(status, 0, "{err}");
        let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
        assert_eq!(doc["schema"], "fart.vent/v1");
        assert!(doc["clock_difference_s"].as_f64().unwrap().abs() < 1e-9);
        for (i, (v, a)) in [(1., 1.), (factor, 1.), (1., 1. / factor)]
            .into_iter()
            .enumerate()
        {
            let row = &doc["rows"][i];
            let read = |k: &str| row[k].as_f64().unwrap();
            let expected = 100. * v / (0.8 * a * rt.sqrt()) * (h(930.) - h(9.3));
            assert!((read("t99_s") - expected).abs() < 1e-8);
            assert!((read("excess_kg") - 930. * 1e-4 * v / rt).abs() < 1e-15);
            assert!(
                (read("initial_flow_kg_s")
                    - a * doc["rows"][0]["initial_flow_kg_s"].as_f64().unwrap())
                .abs()
                    < 1e-14
            );
            assert!(read("initial_flow_kg_s") > 0.);
            assert!(read("mass_residual_kg").abs() < 1e-15);
        }
    }
}

#[test]
fn explicit_controls_and_refusals() {
    assert_eq!(run_cli(&["vent", "--help"]), run_cli(&["help", "vent"]));
    assert!(run_cli(&["vent"]).1.contains("Same clock"));
    assert!(run_cli(&["vent", "--ratio", "1"]).1.contains("identical"));
    for arg in ["NaN", "inf", "0.499", "2.01", "nonsense"] {
        let (code, out, _) = run_cli(&["vent", "--ratio", arg]);
        assert_ne!(code, 0);
        assert!(out.is_empty());
    }
    assert_ne!(run_cli(&["vent", "--ratio"]).0, 0);
}
