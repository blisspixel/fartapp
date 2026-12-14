//! A small inverse problem with staged public observations. No audio is captured.
use crate::{
    agent_play::PlayRole,
    vent::{Reading, experiment},
};
use serde_json::{Value, json};

/// An immutable projection of the current lesson step.
pub struct Observation {
    /// Short stage name.
    pub stage: &'static str,
    /// Player-facing text derived from public readings.
    pub text: String,
    /// Legal inputs in display order.
    pub choices: &'static [&'static str],
    /// SHA-256 of the public measurement record only.
    pub digest: String,
    evidence: Value,
}

impl Observation {
    /// JSON lines payload. The hash excludes predictions and presentation.
    pub fn json(&self) -> String {
        json!({"stage":self.stage,"text":self.text,"choices":self.choices,
               "evidence":self.evidence,"evidence_sha256":self.digest})
        .to_string()
    }
}

/// One local playthrough. Scope is fixed at creation. Only admitted choices are retained.
pub struct Dock {
    role: PlayRole,
    rows: [Reading; 3],
    resets: [Reading; 2],
    transfer: Reading,
    path: Vec<&'static str>,
}

fn clock(row: Reading) -> u64 {
    (row.t99_s * 1e6).round() as u64
}
fn sensor(row: Reading, name: &str) -> u64 {
    if name == "flow" {
        (row.flow_kg_s * 1e9).round() as u64
    } else {
        (row.excess_kg * 1e9).round() as u64
    }
}

const LIMIT: u64 = 80_000;
const PARTS: &[&str] = &["tank", "port"];
impl Dock {
    /// Retain all model solves once. An observerless transfer uses a separate experiment.
    pub fn new(role: PlayRole) -> Result<Self, String> {
        let rows = experiment(2.)?;
        let [base, _, incident] = rows;
        let resets = [
            Reading::solve(1., incident.area_m2 / base.area_m2)?,
            Reading::solve(incident.volume_m3 / base.volume_m3, 1.)?,
        ];
        Ok(Self {
            role,
            rows,
            resets,
            transfer: experiment(0.5)?[1],
            path: vec![],
        })
    }

    /// Accept a single exact action after checking role and current stage.
    pub fn choose(&mut self, input: &str) -> Result<(), &'static str> {
        self.role.require_write()?;
        let choice = self
            .options()
            .iter()
            .copied()
            .find(|c| *c == input)
            .ok_or("choose one listed action")?;
        self.path.push(choice);
        Ok(())
    }

    fn options(&self) -> &'static [&'static str] {
        match self.path.len() {
            0 => &["ack", "silent"],
            1 => &["flow", "mass"],
            2..=4 => PARTS,
            _ => &[],
        }
    }

    /// Reveal only measurements unlocked by the current stage. No private
    /// parameter hashes, RNG seeds or serializable solution keys are exposed.
    pub fn observe(&self) -> Observation {
        let [base, _, incident] = self.rows;
        let step = self.path.len();
        let mut data = json!({"schema":"fart.dock/v1","baseline_t99_us":clock(base),
            "deadline_us":LIMIT,"factor":2,"audio":"none","source":"simulated","model":"fart.vent/v1","closure":"rigid_isothermal"});
        let mut text = format!(
            "Pier 9   /   The courtesy pfft\nA cargo tug is waiting for its docking light.\nThe light flashes if 99% of excess gas leaves within 80 ms.\nReference {:.3} ms. Same gas, pressures, temperature and flow coefficient Cd.\nEither the tank doubled in volume or the port area halved.\n",
            clock(base) as f64 / 1000.
        );
        if step >= 1 {
            let signal = if clock(incident) <= LIMIT {
                "ack"
            } else {
                "silent"
            };
            data["incident_t99_us"] = json!(clock(incident));
            text.push_str(&format!("Prediction {}. Result {signal}. Release milestone {:.3} ms.\nBoth changes double V/(Cd A). Timing alone cannot decide.\n",self.path[0],clock(incident) as f64/1000.));
        }
        if step >= 2 {
            let kind = self.path[1];
            let (label, unit) = if kind == "flow" {
                ("Initial flow", "ug/s")
            } else {
                ("Excess mass", "ug")
            };
            let (before, after) = (sensor(base, kind), sensor(incident, kind));
            data["sensor"] = json!({"kind":kind,"unit":unit,"reference":before,"incident":after});
            text.push_str(&format!("{label} ({unit})   reference {before}   incident {after}\nFlow scales with Cd times area. Excess mass scales with volume.\n"));
        }
        if step >= 3 {
            text.push_str(&format!("Diagnosis recorded: {}.\n", self.path[2]));
        }
        if step >= 4 {
            // Reset one factor to its reference value. Restoring an unchanged
            // component leaves the incident state intact.
            let repair = self.path[3];
            let result = self.resets[usize::from(repair == "port")];
            data["reset"] = json!({"part":repair,"t99_us":clock(result)});
            data["transfer"] = json!({"t99_us":clock(self.transfer),"flow_ug_s":sensor(self.transfer,"flow"),
                "reference_flow_ug_s":sensor(base,"flow"),"observer":null,"audio":"none"});
            text.push_str(&format!("Reset {repair} alone: {:.3} ms. {}\nRemote model   /   No observer, recording or sonification.\nTime {:.3} ms. Initial flow {} ug/s, reference {} ug/s.\n",clock(result) as f64/1000.,
                if clock(result)<=LIMIT{"Light on."}else{"Still silent."},clock(self.transfer) as f64/1000.,sensor(self.transfer,"flow"),sensor(base,"flow")));
        }
        let (stage, prompt) = match step {
            0 => (
                "predict",
                "Predict the light. Choose ack for a flash or silent for none.",
            ),
            1 => ("inspect", "Inspect initial flow or excess mass."),
            2 => ("explain", "Which part changed?"),
            3 => ("vary", "Reset one part to its original setting. Which one?"),
            4 => (
                "transfer",
                "Remote case: half the tank volume or twice the port area?",
            ),
            _ => {
                text.push_str(&format!("Remote diagnosis: {}.\n", self.path[4]));
                (
                    "review",
                    "Pier 9: half the port area halves flow and leaves mass unchanged.\nRemote: half the volume halves time without changing flow.\nThe tug has filed a noise complaint about the paperwork.",
                )
            }
        };
        text.push_str(prompt);
        let digest = crate::agent_play::sha256_hex(data.to_string().as_bytes());
        Observation {
            stage,
            text,
            choices: if self.role == PlayRole::Spectator {
                &[]
            } else {
                self.options()
            },
            digest,
            evidence: data,
        }
    }
}
