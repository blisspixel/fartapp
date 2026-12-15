//! A line-oriented terminal projection, usable with a screen reader.
use fart_services::dock::Observation;

/// Format one public observation without ANSI or hidden controls.
pub fn frame(obs: &Observation) -> String {
    let mut out = format!(
        "\nDOCK   /   {}\n{}\nEvidence {}    CLI: fart dock --jsonl\n",
        obs.stage, obs.text, obs.digest
    );
    if !obs.choices.is_empty() {
        out.push_str(&format!("[{}]   q to leave\n> ", obs.choices.join(" | ")));
    }
    out
}
