//! Complete decision tree, projection parity, role and input boundaries.
use fart_services::{agent_play::PlayRole, dock::Dock};
use serde_json::Value;

fn run(args: &[&str], mut input: &[u8]) -> (u8, String, String) {
    let mut out = vec![];
    let mut err = vec![];
    let status = fart_cli::run(
        &args.iter().map(Into::into).collect::<Vec<_>>(),
        &mut input,
        &mut out,
        &mut err,
    );
    (
        status,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn every_branch_shares_the_public_measurements() {
    let mut final_ids = std::collections::BTreeSet::new();
    for bits in 0..32 {
        let mut input = String::new();
        for (i, pair) in [
            ["ack", "silent"],
            ["mass", "flow"],
            ["tank", "port"],
            ["tank", "port"],
            ["tank", "port"],
        ]
        .iter()
        .enumerate()
        {
            input.push_str(pair[(bits >> i) & 1]);
            input.push('\n');
        }
        let (code, out, err) = run(&["dock", "--jsonl"], input.as_bytes());
        assert_eq!(code, 0, "{err}");
        let obs: Vec<Value> = out
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect();
        let (code, text, err) = run(&["tui", "--dock"], input.as_bytes());
        assert_eq!(code, 0, "{err}");
        assert_eq!(obs.len(), 6);
        for (step, o) in obs.iter().enumerate() {
            let data = &o["evidence"];
            assert!(text.contains(o["evidence_sha256"].as_str().unwrap()));
            assert!(text.contains(o["text"].as_str().unwrap()));
            assert_eq!(data.get("incident_t99_us").is_some(), step >= 1);
            assert_eq!(data.get("sensor").is_some(), step >= 2);
            assert_eq!(data.get("transfer").is_some(), step >= 4);
            assert_eq!(data.get("reset").is_some(), step >= 4);
            assert_eq!(
                o["choices"].as_array().unwrap().len(),
                if step == 5 { 0 } else { 2 }
            );
            for key in ["answer", "incident_area", "truth", "solution", "seed"] {
                assert!(!o.to_string().contains(key));
            }
        }
        assert_eq!(obs[2]["evidence"], obs[3]["evidence"]);
        let last = &obs[5]["evidence"];
        assert_eq!(last["transfer"]["observer"], Value::Null);
        assert_eq!(last["transfer"]["audio"], "none");
        assert_eq!(
            last["reset"]["t99_us"] == last["baseline_t99_us"],
            bits & 8 != 0
        );
        assert_eq!(
            last["transfer"]["reference_flow_ug_s"],
            last["transfer"]["flow_ug_s"]
        );
        final_ids.insert(obs[5]["evidence_sha256"].to_string());
    }
    // Two sensors and two interventions. Guesses never affect measurements.
    assert_eq!(final_ids.len(), 4);
}

#[test]
fn spectators_invalid_actions_and_budgets() {
    let mut spectator = Dock::new(PlayRole::Spectator).unwrap();
    let initial = spectator.observe().json();
    assert_eq!(spectator.choose("silent"), Err("spectator_cannot_mutate"));
    assert_eq!(run(&["dock", "--spectator"], b"silent\n").1.trim(), initial);
    assert!(spectator.observe().choices.is_empty());
    assert_eq!(run(&["dock", "--help"], b""), run(&["help", "dock"], b""));
    assert_ne!(run(&["dock", "--truth"], b"").0, 0);
    assert_ne!(run(&["dock", "--jsonl"], b"flow\n").0, 0);
    assert_ne!(run(&["dock"], &[b'x'; 65]).0, 0);
    assert_ne!(run(&["dock"], &[b'\n'; 32]).0, 0);
    assert_eq!(run(&["dock"], b"q\n").1, run(&["tui", "--dock"], b"").1);
    let (_, text, _) = run(&["dock"], b"\x1b[31m\nq\n");
    assert!(!text.contains('\x1b'));
    assert!(text.contains("choose one listed action"));
}

#[test]
fn independent_instruments_converge_and_wrong_reset_fails_closed() {
    // Timing alone is confounded: doubling volume or halving port area yields
    // the same t99 clock, while initial flow and excess mass break the tie.
    let [base, doubled_vol, halved_area] = fart_services::vent::experiment(2.0).unwrap();
    assert!((doubled_vol.t99_s - halved_area.t99_s).abs() < 1e-8);
    assert!((doubled_vol.flow_kg_s - base.flow_kg_s).abs() < 1e-12);
    assert!((halved_area.flow_kg_s * 2.0 - base.flow_kg_s).abs() < 1e-12);
    assert!((doubled_vol.excess_kg - base.excess_kg * 2.0).abs() < 1e-12);
    assert!((halved_area.excess_kg - base.excess_kg).abs() < 1e-12);

    // Drive the full predict -> inspect -> explain -> vary -> transfer -> review
    // loop from public measurements alone on both sensors.
    let mut deduced_tail = Vec::new();
    for instrument in ["flow", "mass"] {
        let mut dock = Dock::new(PlayRole::Challenger).unwrap();
        let mut actions = Vec::new();
        for expected in ["predict", "inspect", "explain", "vary", "transfer"] {
            let obs = dock.observe();
            assert_eq!(obs.stage, expected);
            let parsed: Value = serde_json::from_str(&obs.json()).unwrap();
            let ev = &parsed["evidence"];
            let choice = match expected {
                "predict" => {
                    let b = ev["baseline_t99_us"].as_u64().unwrap();
                    let f = ev["factor"].as_u64().unwrap();
                    let d = ev["deadline_us"].as_u64().unwrap();
                    if b * f <= d { "ack" } else { "silent" }
                }
                "inspect" => instrument,
                "explain" | "vary" => {
                    let s = &ev["sensor"];
                    let unchanged = s["reference"] == s["incident"];
                    let volume_changed = if s["kind"] == "flow" {
                        unchanged
                    } else {
                        !unchanged
                    };
                    if volume_changed { "tank" } else { "port" }
                }
                "transfer" => {
                    let t = &ev["transfer"];
                    assert_eq!(t["observer"], Value::Null);
                    assert_eq!(t["audio"], "none");
                    assert!(obs.text.contains("No observer, recording or sonification."));
                    if t["flow_ug_s"] == t["reference_flow_ug_s"] {
                        "tank"
                    } else {
                        "port"
                    }
                }
                _ => unreachable!(),
            };
            dock.choose(choice).unwrap();
            actions.push(choice);
        }
        let review = dock.observe();
        assert_eq!(review.stage, "review");
        let parsed: Value = serde_json::from_str(&review.json()).unwrap();
        let ev = &parsed["evidence"];
        assert_eq!(ev["reset"]["t99_us"], ev["baseline_t99_us"]);
        assert!(review.text.contains("Light on."));

        // CLI (`fart dock`) and TUI (`fart tui --dock`) preserve identical retained accounts.
        let transcript = format!("{}\n", actions.join("\n"));
        let (cli_code, cli_out, cli_err) = run(&["dock"], transcript.as_bytes());
        let (tui_code, tui_out, tui_err) = run(&["tui", "--dock"], transcript.as_bytes());
        assert_eq!(cli_code, 0, "{cli_err}");
        assert_eq!(tui_code, 0, "{tui_err}");
        assert_eq!(cli_out, tui_out);
        assert!(cli_out.contains(&review.digest));
        deduced_tail.push(actions[2..].to_vec());
    }
    assert_eq!(deduced_tail[0], deduced_tail[1]);
    assert_eq!(deduced_tail[0], vec!["port", "port", "tank"]);

    // Planted negative control: wrong/confounded reset (`tank`) leaves the light silent.
    let (code, out, err) = run(&["dock", "--jsonl"], b"silent\nflow\ntank\ntank\ntank\n");
    assert_eq!(code, 0, "{err}");
    let review: Value = serde_json::from_str(out.lines().last().unwrap()).unwrap();
    let ev = &review["evidence"];
    assert_eq!(ev["reset"]["t99_us"], ev["incident_t99_us"]);
    assert!(ev["reset"]["t99_us"].as_u64().unwrap() > ev["deadline_us"].as_u64().unwrap());
    assert!(review["text"].as_str().unwrap().contains("Still silent."));
    assert_eq!(ev["transfer"]["observer"], Value::Null);
    assert_eq!(ev["transfer"]["audio"], "none");
}
