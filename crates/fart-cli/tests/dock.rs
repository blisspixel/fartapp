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
