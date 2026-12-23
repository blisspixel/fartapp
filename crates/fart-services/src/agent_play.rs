//! v0.14 Generalized `PlayService` (expiring role-bound `play_handle`s,
//! commitments, deltas & field masks, async tasks, cooperative cancellation,
//! checkpoints/resume/branches, notebooks, G0–G4 challenges & `C-Sharp
//! Correspondence` campaign, authoritative evaluation signing), MCP
//! `2026-07-28` stdio JSON-RPC adapter, and A2A `1.0` Agent Card/Task/Spectator
//! adapter.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use fart_core::acoustics::SourceMorphology;
use fart_core::blowdown::simulate_legacy;
use serde_json::{Value, json};
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

use crate::capability::{LawContextRef, inspect_capabilities, model_registry_json};
use crate::walk::inspect_reference_pfft_json;

static SESSION_NONCE_COUNTER: AtomicU64 = AtomicU64::new(1);
const MAX_SESSION_ITEMS: usize = 256;
const MAX_EVALUATION_ATTEMPTS: usize = 64;

/// MCP protocol version targeted by the stdio JSON-RPC adapter.
pub const MCP_PROTOCOL_VERSION: &str = "2026-07-28";
/// A2A protocol version targeted by the Agent Card and task lifecycle adapter.
pub const A2A_PROTOCOL_VERSION: &str = "1.0";

/// Role bound to an expiring `play_handle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayRole {
    /// Full mutation authority within budget.
    Operator,
    /// Challenge participant (cannot view hidden ground truth).
    Challenger,
    /// Strict read-only observer (cannot mutate or read hidden ground truth).
    Spectator,
}

impl PlayRole {
    pub(crate) fn require_write(self) -> Result<(), &'static str> {
        if self == Self::Spectator {
            Err("spectator_cannot_mutate")
        } else {
            Ok(())
        }
    }

    /// Wire string spelling.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Operator => "operator",
            Self::Challenger => "challenger",
            Self::Spectator => "spectator",
        }
    }
}

/// Expiring role-bound capability token for `GeneralizedPlayService`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayHandle {
    /// Opaque deterministic handle token.
    pub token: String,
    /// Authorized role.
    pub role: PlayRole,
    /// Logical tick at which this handle expires (deterministic, no wall clock).
    pub expires_at_tick: u64,
}

/// Async task status in both generalized `PlayService` and A2A `1.0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskState {
    /// Queued, not yet started.
    Submitted,
    /// Actively evaluating.
    Working,
    /// Completed with signed evaluation receipt.
    Completed,
    /// Cooperatively cancelled before completion.
    Cancelled,
    /// Evaluation failed before completion.
    Failed,
}

impl TaskState {
    /// Stable A2A/Play state name.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Submitted => "submitted",
            Self::Working => "working",
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
        }
    }
}

/// Authoritative G0–G4 challenge + `C-Sharp Correspondence` campaign spec.
#[derive(Debug, Clone, PartialEq)]
pub struct ChallengeSpec {
    /// Challenge ID (`G0`, `G1`, `G2`, `G3`, `G4`, `c-sharp-correspondence`).
    pub id: &'static str,
    /// Human title.
    pub title: &'static str,
    /// Public objective visible to challenger and spectator.
    pub objective: &'static str,
    /// Hidden target overpressure (Pa) — NEVER leaked to spectator or challenger!
    hidden_target_overpressure_pa: f64,
    /// Acceptable relative tolerance for passing.
    pub tolerance_rel: f64,
}

/// Return all G0–G4 challenges plus the `C-Sharp Correspondence` campaign.
pub fn campaign_challenges() -> Vec<ChallengeSpec> {
    vec![
        ChallengeSpec {
            id: "G0",
            title: "G0: Subsonic Verification Baseline",
            objective: "Match the Reference Pfft subsonic discharge overpressure within 10%.",
            hidden_target_overpressure_pa: 930.0,
            tolerance_rel: 0.10,
        },
        ChallengeSpec {
            id: "G1",
            title: "G1: Area-Time Inverse Scaling",
            objective: "Calibrate overpressure to achieve a gentle low-Mach laboratory puff.",
            hidden_target_overpressure_pa: 2_500.0,
            tolerance_rel: 0.08,
        },
        ChallengeSpec {
            id: "G2",
            title: "G2: Critical Choking Boundary",
            objective: "Cross cleanly into the sonic choking regime just above the critical pressure ratio.",
            hidden_target_overpressure_pa: 95_000.0,
            tolerance_rel: 0.08,
        },
        ChallengeSpec {
            id: "G3",
            title: "G3: Multi-Model Disagreement Audit",
            objective: "Reconcile isothermal vs adiabatic duration bounds in the moderate-overpressure subsonic regime.",
            hidden_target_overpressure_pa: 12_000.0,
            tolerance_rel: 0.06,
        },
        ChallengeSpec {
            id: "G4",
            title: "G4: Intercontextual Emission Council",
            objective: "Maintain Pareto-optimal physical fidelity in the calibrated acoustic correspondence band.",
            hidden_target_overpressure_pa: 4_200.0,
            tolerance_rel: 0.05,
        },
        ChallengeSpec {
            id: "c-sharp-correspondence",
            title: "C-Sharp Correspondence Campaign",
            objective: "Tune compliant flutter to the C#4 (~277.18 Hz) correspondence resonance.",
            hidden_target_overpressure_pa: 1_850.0,
            tolerance_rel: 0.05,
        },
    ]
}

/// Saved checkpoint allowing deterministic resume or branching.
#[derive(Debug, Clone)]
pub struct PlayCheckpoint {
    /// Checkpoint ID.
    pub checkpoint_id: String,
    /// Revision at checkpoint creation.
    pub revision: u64,
    /// Committed overpressure value.
    pub overpressure_pa: f64,
    /// Notebook entries at checkpoint time.
    pub notebook: Vec<String>,
}

/// Signed authoritative challenge evaluation receipt.
#[derive(Debug, Clone)]
pub struct SignedEvaluation {
    /// Challenge ID.
    pub challenge_id: String,
    /// Whether the submitted parameters met the objective.
    pub passed: bool,
    /// Elapsed discharge time computed by the authoritative solver (s).
    pub elapsed_s: f64,
    /// Relative error vs objective (does NOT reveal hidden ground truth!).
    pub relative_error_band: String,
    /// Authoritative SHA-256 signature over canonical evaluation payload.
    pub evaluation_signature: String,
}

/// Generalized local `PlayService` supporting expiring handles, commitments,
/// field-masked deltas, async tasks, cancellation, checkpoints, branches,
/// notebooks, and signed challenge evaluations.
#[derive(Debug, Clone)]
pub struct GeneralizedPlayService {
    session_id: String,
    session_salt: u64,
    tick: u64,
    revision: u64,
    eval_attempts: usize,
    active_challenge: String,
    overpressure_pa: f64,
    notebook: Vec<String>,
    handles: BTreeMap<String, PlayHandle>,
    checkpoints: BTreeMap<String, PlayCheckpoint>,
    tasks: BTreeMap<String, TaskState>,
    idempotency_receipts: BTreeMap<String, (f64, Value)>,
}

impl GeneralizedPlayService {
    /// Start a new generalized play session on challenge `challenge_id`.
    pub fn new(session_id: &str, challenge_id: &str) -> Result<Self, String> {
        if session_id.is_empty()
            || session_id.len() > 128
            || !session_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err("invalid session_id: expected 1..=128 ASCII [A-Za-z0-9._-]".to_owned());
        }
        if !campaign_challenges().iter().any(|c| c.id == challenge_id) {
            return Err(format!(
                "unknown challenge: {:?}",
                challenge_id.chars().take(64).collect::<String>()
            ));
        }
        let seq = SESSION_NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mix = sha256_hex(format!("{session_id}:{challenge_id}:{seq}:{nanos}").as_bytes());
        let session_salt = u64::from_str_radix(&mix[..16], 16).unwrap_or(seq);
        Ok(Self {
            session_id: session_id.to_owned(),
            session_salt,
            tick: 0,
            revision: 0,
            eval_attempts: 0,
            active_challenge: challenge_id.to_owned(),
            overpressure_pa: 930.0,
            notebook: Vec::new(),
            handles: BTreeMap::new(),
            checkpoints: BTreeMap::new(),
            tasks: BTreeMap::new(),
            idempotency_receipts: BTreeMap::new(),
        })
    }

    /// Issue an expiring role-bound `PlayHandle` valid for `ttl_ticks` ticks,
    /// returning `Err("handle_budget_exceeded")` if all 256 active slots are occupied.
    pub fn try_issue_handle(
        &mut self,
        role: PlayRole,
        ttl_ticks: u64,
    ) -> Result<PlayHandle, &'static str> {
        self.tick = self.tick.saturating_add(1);
        self.handles.retain(|_, h| self.tick <= h.expires_at_tick);
        if self.handles.len() >= MAX_SESSION_ITEMS {
            return Err("handle_budget_exceeded");
        }
        let salt = SESSION_NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let token = format!(
            "ph:{}:{}:{}",
            self.session_id,
            role.as_str(),
            &sha256_hex(
                format!(
                    "{}:{}:{}:{}:{}:{}",
                    self.session_id,
                    self.session_salt,
                    salt,
                    nanos,
                    role.as_str(),
                    self.tick
                )
                .as_bytes()
            )[..24]
        );
        let ttl = ttl_ticks.clamp(1, 1_000_000_000);
        if self.tick == u64::MAX {
            return Err("session_clock_exhausted");
        }
        let handle = PlayHandle {
            token: token.clone(),
            role,
            expires_at_tick: self.tick.saturating_add(ttl).min(u64::MAX - 1),
        };
        self.handles.insert(token, handle.clone());
        Ok(handle)
    }

    /// Issue an expiring role-bound `PlayHandle` valid for `ttl_ticks` ticks.
    /// If the active handle table is full, evicts the soonest-expiring handle
    /// so the returned token is always registered and valid.
    pub fn issue_handle(&mut self, role: PlayRole, ttl_ticks: u64) -> PlayHandle {
        if let Ok(h) = self.try_issue_handle(role, ttl_ticks) {
            return h;
        }
        if let Some(evict_key) = self
            .handles
            .iter()
            .min_by_key(|(_, h)| h.expires_at_tick)
            .map(|(k, _)| k.clone())
        {
            self.handles.remove(&evict_key);
        }
        self.try_issue_handle(role, ttl_ticks)
            .expect("evicted one handle slot")
    }

    /// Advance the deterministic session clock (saturating to prevent expiry wrap-around).
    pub fn advance_ticks(&mut self, delta: u64) {
        self.tick = self.tick.saturating_add(delta);
    }

    fn verify_handle(&self, token: &str, require_write: bool) -> Result<&PlayHandle, &'static str> {
        let h = self.handles.get(token).ok_or("unknown_play_handle")?;
        if self.tick > h.expires_at_tick {
            return Err("expired_play_handle");
        }
        if require_write {
            h.role.require_write()?;
        }
        Ok(h)
    }

    /// Commit a parameter update with strict auth-first idempotency check and write-role check.
    pub fn commit_overpressure(
        &mut self,
        handle_token: &str,
        idempotency_key: &str,
        overpressure_pa: f64,
    ) -> Result<Value, &'static str> {
        self.verify_handle(handle_token, true)?;
        if idempotency_key.is_empty() || idempotency_key.len() > 128 {
            return Err("invalid_idempotency_key");
        }
        if !(overpressure_pa.is_finite() && overpressure_pa > 0.0 && overpressure_pa <= 5e6) {
            return Err("invalid_overpressure");
        }
        if let Some((prev_pa, prev_receipt)) = self.idempotency_receipts.get(idempotency_key) {
            if prev_pa.to_bits() != overpressure_pa.to_bits() {
                return Err("idempotency_key_conflict");
            }
            return Ok(prev_receipt.clone());
        }
        if self.idempotency_receipts.len() >= MAX_SESSION_ITEMS {
            return Err("idempotency_budget_exceeded");
        }
        self.revision = self.revision.saturating_add(1);
        self.overpressure_pa = overpressure_pa;
        let receipt = json!({
            "status": "committed",
            "revision": self.revision,
            "overpressure_pa": self.overpressure_pa,
            "idempotency_key": idempotency_key
        });
        self.idempotency_receipts.insert(
            idempotency_key.to_owned(),
            (overpressure_pa, receipt.clone()),
        );
        Ok(receipt)
    }

    /// Append a note to the session notebook.
    pub fn add_notebook_entry(
        &mut self,
        handle_token: &str,
        note: &str,
    ) -> Result<usize, &'static str> {
        self.verify_handle(handle_token, true)?;
        if note.len() > 1024 {
            return Err("notebook_entry_too_large");
        }
        if self.notebook.len() >= MAX_SESSION_ITEMS {
            return Err("notebook_budget_exceeded");
        }
        self.notebook.push(note.to_owned());
        Ok(self.notebook.len())
    }

    /// Save a deterministic checkpoint.
    pub fn checkpoint(&mut self, handle_token: &str, name: &str) -> Result<String, &'static str> {
        self.verify_handle(handle_token, true)?;
        if name.is_empty() || name.len() > 128 {
            return Err("invalid_checkpoint_name");
        }
        if self.checkpoints.len() >= MAX_SESSION_ITEMS && !self.checkpoints.contains_key(name) {
            return Err("checkpoint_budget_exceeded");
        }
        let cp = PlayCheckpoint {
            checkpoint_id: name.to_owned(),
            revision: self.revision,
            overpressure_pa: self.overpressure_pa,
            notebook: self.notebook.clone(),
        };
        self.checkpoints.insert(name.to_owned(), cp);
        Ok(name.to_owned())
    }

    /// Fork a branched session from an existing checkpoint without mutating the parent.
    pub fn branch_from_checkpoint(
        &self,
        handle_token: &str,
        checkpoint_id: &str,
        new_session_id: &str,
    ) -> Result<Self, &'static str> {
        self.verify_handle(handle_token, true)?;
        if new_session_id.is_empty()
            || new_session_id.len() > 128
            || !new_session_id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return Err("invalid_session_id");
        }
        let cp = self
            .checkpoints
            .get(checkpoint_id)
            .ok_or("unknown_checkpoint")?;
        let seq = SESSION_NONCE_COUNTER.fetch_add(1, Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let mut h = Sha256::new();
        h.update(self.session_salt.to_le_bytes());
        h.update(seq.to_le_bytes());
        h.update(nanos.to_le_bytes());
        h.update(new_session_id.as_bytes());
        let digest = h.finalize();
        let salt = u64::from_le_bytes([
            digest[0], digest[1], digest[2], digest[3], digest[4], digest[5], digest[6], digest[7],
        ]);
        Ok(Self {
            session_id: new_session_id.to_owned(),
            session_salt: salt,
            tick: self.tick,
            revision: cp.revision,
            eval_attempts: self.eval_attempts,
            active_challenge: self.active_challenge.clone(),
            overpressure_pa: cp.overpressure_pa,
            notebook: cp.notebook.clone(),
            handles: BTreeMap::new(),
            checkpoints: BTreeMap::new(),
            tasks: BTreeMap::new(),
            idempotency_receipts: BTreeMap::new(),
        })
    }

    /// Project a field-masked read-only state delta (never leaks hidden ground truth!).
    pub fn get_masked_delta(
        &self,
        handle_token: &str,
        field_mask: &[&str],
    ) -> Result<Value, &'static str> {
        let h = self.verify_handle(handle_token, false)?;
        let mut obj = serde_json::Map::new();
        obj.insert("viewer_role".into(), json!(h.role.as_str()));
        for &field in field_mask {
            match field {
                "revision" => {
                    obj.insert("revision".into(), json!(self.revision));
                }
                "overpressure_pa" => {
                    obj.insert("overpressure_pa".into(), json!(self.overpressure_pa));
                }
                "challenge" => {
                    obj.insert("challenge".into(), json!(self.active_challenge));
                }
                "notebook_count" => {
                    obj.insert("notebook_count".into(), json!(self.notebook.len()));
                }
                // Deliberately refuse/ignore any attempt to mask hidden ground truth!
                _ => {}
            }
        }
        Ok(Value::Object(obj))
    }

    /// Submit an async evaluation task (or refuse re-submission of a cancelled/completed task).
    pub fn submit_task(
        &mut self,
        handle_token: &str,
        task_id: &str,
    ) -> Result<TaskState, &'static str> {
        self.verify_handle(handle_token, true)?;
        if task_id.is_empty() || task_id.len() > 128 {
            return Err("invalid_task_id");
        }
        if matches!(
            self.tasks.get(task_id),
            Some(TaskState::Cancelled | TaskState::Completed)
        ) {
            return Err("task_already_terminal");
        }
        if self.tasks.len() >= MAX_SESSION_ITEMS && !self.tasks.contains_key(task_id) {
            return Err("task_budget_exceeded");
        }
        self.tasks.insert(task_id.to_owned(), TaskState::Submitted);
        Ok(TaskState::Submitted)
    }

    /// Cooperatively cancel a non-completed task.
    pub fn cancel_task(
        &mut self,
        handle_token: &str,
        task_id: &str,
    ) -> Result<TaskState, &'static str> {
        self.verify_handle(handle_token, true)?;
        let slot = self.tasks.get_mut(task_id).ok_or("unknown_task")?;
        if *slot == TaskState::Completed {
            return Err("task_already_completed");
        }
        *slot = TaskState::Cancelled;
        Ok(TaskState::Cancelled)
    }

    /// Execute the authoritative challenge evaluation and sign the receipt.
    pub fn evaluate_challenge(
        &mut self,
        handle_token: &str,
        task_id: &str,
    ) -> Result<SignedEvaluation, &'static str> {
        self.verify_handle(handle_token, true)?;
        if task_id.is_empty() || task_id.len() > 128 {
            return Err("invalid_task_id");
        }
        if self.eval_attempts >= MAX_EVALUATION_ATTEMPTS {
            return Err("evaluation_budget_exceeded");
        }
        match self.tasks.get(task_id) {
            Some(TaskState::Cancelled) => return Err("task_already_cancelled"),
            Some(TaskState::Completed) => return Err("task_already_completed"),
            _ => {}
        }
        if self.tasks.len() >= MAX_SESSION_ITEMS && !self.tasks.contains_key(task_id) {
            return Err("task_budget_exceeded");
        }
        self.eval_attempts += 1;
        self.tasks.insert(task_id.to_owned(), TaskState::Working);
        let challenge = campaign_challenges()
            .into_iter()
            .find(|c| c.id == self.active_challenge)
            .ok_or("unknown_challenge")?;
        let mut morph = SourceMorphology::reference_pfft();
        morph.overpressure_pa = self.overpressure_pa;
        let cfg = match morph.to_blowdown_config() {
            Ok(c) => c,
            Err(_) => {
                self.tasks.insert(task_id.to_owned(), TaskState::Failed);
                return Err("blowdown_config_failed");
            }
        };
        let res = match simulate_legacy(&cfg) {
            Ok(r) => r,
            Err(_) => {
                self.tasks.insert(task_id.to_owned(), TaskState::Failed);
                return Err("blowdown_failed");
            }
        };

        let rel_err = ((self.overpressure_pa - challenge.hidden_target_overpressure_pa)
            / challenge.hidden_target_overpressure_pa)
            .abs();
        let passed = rel_err <= challenge.tolerance_rel;
        let band = if passed {
            "within_tolerance".to_owned()
        } else if rel_err <= 0.25 {
            "near_band".to_owned()
        } else {
            "far_band".to_owned()
        };

        let payload = json!({
            "session_id": self.session_id,
            "challenge_id": challenge.id,
            "revision": self.revision,
            "passed": passed,
            "elapsed_s": res.elapsed_s,
            "relative_error_band": band
        });
        let canon = to_canonical_json(&payload).map_err(|_| "canonicalize_failed")?;
        let sig = sha256_hex(canon.as_bytes());
        self.tasks.insert(task_id.to_owned(), TaskState::Completed);

        Ok(SignedEvaluation {
            challenge_id: challenge.id.to_owned(),
            passed,
            elapsed_s: res.elapsed_s,
            relative_error_band: band,
            evaluation_signature: sig,
        })
    }

    /// Inspect task state (read-only, allowed for spectators too).
    pub fn task_state(&self, handle_token: &str, task_id: &str) -> Result<TaskState, &'static str> {
        self.verify_handle(handle_token, false)?;
        self.tasks.get(task_id).copied().ok_or("unknown_task")
    }
}

/// Parse one MCP JSON-RPC request line under strict depth/node/array bounds.
fn parse_mcp_request_bounded(raw_line: &str) -> Option<Value> {
    if raw_line.len() > crate::MAX_INPUT_BYTES {
        return None;
    }
    crate::json::document(
        raw_line.as_bytes(),
        crate::json::Limits {
            nodes: 1024,
            array: 64,
            journal: 64,
        },
    )
    .ok()
}

/// Return true iff a parsed JSON-RPC 2.0 MCP request invokes an audio-synthesizing
/// tool (`valve_design` with `include_audio: true`, `bench_spectrum`, or `bench_worksheet`
/// containing `bench`/`design` cells), immune to JSON Unicode escapes.
pub fn mcp_requests_audio(raw_line: &str) -> bool {
    let Some(val) = parse_mcp_request_bounded(raw_line) else {
        return false;
    };
    if val.get("method").and_then(Value::as_str) != Some("tools/call") {
        return false;
    }
    let Some(params) = val.get("params") else {
        return false;
    };
    match params.get("name").and_then(Value::as_str) {
        Some("valve_design") => {
            params
                .get("arguments")
                .and_then(|a| a.get("include_audio"))
                .and_then(Value::as_bool)
                == Some(true)
        }
        Some("bench_spectrum") => true,
        Some("bench_worksheet") => params
            .get("arguments")
            .and_then(|a| a.get("worksheet"))
            .and_then(|w| w.get("cells"))
            .and_then(Value::as_array)
            .is_some_and(|cells| {
                cells.iter().any(|c| {
                    matches!(
                        c.get("kind").and_then(Value::as_str),
                        Some("bench" | "design")
                    )
                })
            }),
        _ => false,
    }
}

/// Return the heavy-compute evaluation count for `study_eval` or `sobol_sensitivity`
/// calls (or `0` for lightweight calls), enforcing strict JSON limits before inspect.
pub fn mcp_heavy_eval_units(raw_line: &str) -> usize {
    let Some(val) = parse_mcp_request_bounded(raw_line) else {
        return 0;
    };
    if val.get("method").and_then(Value::as_str) != Some("tools/call") {
        return 0;
    }
    let Some(params) = val.get("params") else {
        return 0;
    };
    let args = params.get("arguments");
    match params.get("name").and_then(Value::as_str) {
        Some("study_eval") => {
            let blocks = args
                .and_then(|a| a.get("blocks"))
                .and_then(Value::as_u64)
                .unwrap_or(1)
                .min(crate::batch::MAX_STUDY_CALL_BLOCKS as u64) as usize;
            let block_size =
                args.and_then(|a| a.get("design"))
                    .and_then(|d| d.get("block_size"))
                    .and_then(Value::as_u64)
                    .unwrap_or(256)
                    .min(crate::batch::MAX_STUDY_BLOCK_SIZE as u64) as usize;
            blocks.saturating_mul(block_size).max(1)
        }
        Some("sobol_sensitivity") => args
            .and_then(|a| a.get("samples"))
            .and_then(Value::as_u64)
            .unwrap_or(256)
            .clamp(1, 4_096) as usize,
        _ => 0,
    }
}

/// Handle a single MCP `2026-07-28` JSON-RPC 2.0 request over stdio cleanly
/// and deterministically (zero hidden network/OS ambient state).
pub fn handle_mcp_jsonrpc(raw_line: &str) -> String {
    if raw_line.len() > crate::MAX_INPUT_BYTES {
        return json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": {"code": -32600, "message": "request exceeds 64 KiB limit"}
        })
        .to_string();
    }
    let parsed = crate::json::document(
        raw_line.as_bytes(),
        crate::json::Limits {
            nodes: 1024,
            array: 64,
            journal: 64,
        },
    );
    let Ok(req) = parsed else {
        return json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": {"code": -32700, "message": "parse error"}
        })
        .to_string();
    };
    let Some(obj) = req.as_object() else {
        return json!({
            "jsonrpc": "2.0",
            "id": Value::Null,
            "error": {"code": -32600, "message": "invalid request: expected object"}
        })
        .to_string();
    };
    let id = match obj.get("id") {
        None | Some(Value::Null) => Value::Null,
        Some(Value::Number(n)) => Value::Number(n.clone()),
        Some(Value::String(s)) if s.len() <= 128 => Value::String(s.clone()),
        _ => {
            return json!({
                "jsonrpc": "2.0",
                "id": Value::Null,
                "error": {"code": -32600, "message": "invalid request id"}
            })
            .to_string();
        }
    };
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32600, "message": "invalid request: jsonrpc must be 2.0"}
        })
        .to_string();
    }
    if obj
        .keys()
        .any(|k| !matches!(k.as_str(), "jsonrpc" | "id" | "method" | "params"))
    {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32600, "message": "invalid request: unknown top-level field"}
        })
        .to_string();
    }
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": {"code": -32600, "message": "invalid request: missing string method"}
        })
        .to_string();
    };
    let params = match obj.get("params") {
        None => serde_json::Map::new(),
        Some(Value::Object(map)) => map.clone(),
        Some(_) => {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32602, "message": "invalid params: expected object"}
            })
            .to_string();
        }
    };

    // Per JSON-RPC 2.0 §4.1, notifications (messages without "id") must not receive a response.
    if !obj.contains_key("id") {
        return String::new();
    }
    if let Some(meta) = params.get("_meta") {
        let Some(meta_obj) = meta.as_object() else {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {"code": -32602, "message": "invalid _meta: expected object"}
            })
            .to_string();
        };
        if let Some(pv) = meta_obj.get("io.modelcontextprotocol/protocolVersion")
            && pv.as_str() != Some(MCP_PROTOCOL_VERSION)
        {
            return json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": {
                    "code": -32602,
                    "message": format!("unsupported _meta protocolVersion; expected {MCP_PROTOCOL_VERSION}")
                }
            })
            .to_string();
        }
    }
    let result: Result<Value, (i32, String)> = match method {
        "ping" => {
            if params.keys().any(|k| k != "_meta") {
                Err((-32602, "invalid params for ping".to_owned()))
            } else {
                Ok(json!({}))
            }
        }
        "server/discover" => {
            if params.keys().any(|k| k != "_meta") {
                Err((-32602, "invalid params for server/discover".to_owned()))
            } else {
                Ok(json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "supportedProtocolVersions": [MCP_PROTOCOL_VERSION],
                    "serverInfo": {
                        "name": "fart-lab-mcp",
                        "version": env!("CARGO_PKG_VERSION")
                    },
                    "capabilities": {
                        "tools": {"listChanged": false},
                        "resources": {"subscribe": false, "listChanged": false}
                    },
                    "transport": "stdio",
                    "stateless": true,
                    "offline": true
                }))
            }
        }
        "initialize" => Ok(json!({
            "protocolVersion": MCP_PROTOCOL_VERSION,
            "serverInfo": {
                "name": "fart-lab-mcp",
                "version": env!("CARGO_PKG_VERSION")
            },
            "capabilities": {
                "tools": {"listChanged": false},
                "resources": {"subscribe": false, "listChanged": false}
            }
        })),
        "tools/list" => {
            let tools: Vec<Value> = vec![
                crate::designer::tool(),
                json!({"name": "reference_inspect", "inputSchema":{"type":"object","additionalProperties":false,"properties":{}}, "description": "Inspect biology-neutral ref:rp1:v1 definition event"}),
                json!({"name": "model_list", "inputSchema":{"type":"object","additionalProperties":false,"properties":{}}, "description": "List versioned physics models without universal score"}),
                json!({"name": "capability_inspect", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"law_context":{"type":"string"}}}, "description": "Inspect capabilities for a declared law context"}),
                json!({"name": "challenge_list", "inputSchema":{"type":"object","additionalProperties":false,"properties":{}}, "description": "List G0-G4 and C-Sharp Correspondence public objectives (zero ground-truth leak)"}),
                json!({"name": "bench_worksheet", "inputSchema":{"type":"object","additionalProperties":false,"required":["worksheet"],"properties":{"worksheet":{"type":"object"}}}, "description": "Evaluate a bounded read-only fart.worksheet/v1 declarative scientific DAG"}),
                json!({"name": "equation_lookup", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"query":{"type":"string"}}}, "description": "Search the offline governing equation reference with SI units and validity limits"}),
                json!({"name": "world_profile_eval", "inputSchema":{"type":"object","additionalProperties":false,"required":["world"],"properties":{"world":{"type":"string"},"volume_ml":{"type":"number"},"area_mm2":{"type":"number"},"cd":{"type":"number"},"overpressure_pa":{"type":"number"}}}, "description": "Evaluate a bounded chamber discharge on a curated world profile (Earth, Everest, Mars, Titan, Venus, Moon, ISS)"}),
                json!({"name": "calc_convert", "inputSchema":{"type":"object","additionalProperties":false,"required":["value","from","to"],"properties":{"value":{"type":"string"},"from":{"type":"string"},"to":{"type":"string"},"sigma":{"type":"number"},"ambient_pa":{"type":"number"},"ambient_sigma_pa":{"type":"number"}}}, "description": "Exact rational SI/aerospace unit conversion with gauge/absolute and temperature-interval frame guards"}),
                json!({"name": "calc_roots", "inputSchema":{"type":"object","additionalProperties":false,"required":["area_ratio"],"properties":{"area_ratio":{"type":"number"},"gamma":{"type":"number"}}}, "description": "Solve all physical subsonic and supersonic branches of the isentropic Mach-area relation A/A*"}),
                json!({"name": "universe_eval", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"universe":{"type":"string"},"speed_of_light_m_s":{"type":"number"},"boltzmann_j_k":{"type":"number"},"planck_j_s":{"type":"number"},"gravitational_const_m3_kg_s2":{"type":"number"},"avogadro_per_mol":{"type":"number"},"ambient_pressure_pa":{"type":"number"},"ambient_temperature_k":{"type":"number"},"molar_mass_kg_mol":{"type":"number"},"gamma":{"type":"number"},"gravity_m_s2":{"type":"number"},"molecular_diameter_m":{"type":"number"},"volume_ml":{"type":"number"},"area_mm2":{"type":"number"},"cd":{"type":"number"},"overpressure_pa":{"type":"number"}}}, "description": "Evaluate continuum, Planck, Knudsen, quantum, and relativistic validity across Earth SI, planetary, CERN cryo-UHV, or custom fundamental-constant universes"}),
                json!({"name": "propulsion_nozzle", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"scenario":{"type":"string"},"gas":{"type":"string"},"chamber_pressure_pa":{"type":"number"},"chamber_temperature_k":{"type":"number"},"ambient_pressure_pa":{"type":"number"},"throat_area_m2":{"type":"number"},"area_ratio":{"type":"number"},"molar_mass_kg_mol":{"type":"number"},"gamma":{"type":"number"}}}, "description": "Solve a quasi-1D De Laval converging-diverging nozzle across all 6 regimes (normal shocks, Prandtl-Meyer fans, Isp, c*, CF, and Redlich-Kwong real-gas Z)"}),
                json!({"name": "propulsion_mission", "inputSchema":{"type":"object","additionalProperties":false,"required":["dry_mass_kg","propellant_mass_kg","specific_impulse_s"],"properties":{"body":{"type":"string"},"dry_mass_kg":{"type":"number"},"propellant_mass_kg":{"type":"number"},"specific_impulse_s":{"type":"number"},"thrust_n":{"type":"number"},"start_altitude_m":{"type":"number"},"target_altitude_m":{"type":"number"}}}, "description": "Evaluate Tsiolkovsky delta-v and Keplerian two-body Hohmann orbital transfer feasibility around Earth, Moon, Mars, Titan, or Silt"}),
                json!({"name": "propulsion_realgas", "inputSchema":{"type":"object","additionalProperties":false,"required":["gas","temperature_k","pressure_pa"],"properties":{"gas":{"type":"string"},"temperature_k":{"type":"number"},"pressure_pa":{"type":"number"}}}, "description": "Audit real-gas compressibility Z and ideal-gas departure for catalog propellants (air, nitrogen-n2, co2, methane-ch4, hydrogen-h2, helium-he, lox-o2, methalox-exhaust)"}),
                json!({"name": "propulsion_launch", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"vehicle":{"type":"string"},"pitch_kick_deg":{"type":"number"},"target_altitude_m":{"type":"number"}}}, "description": "Simulate a multi-stage gravity-turn RK4 rocket ascent with US76/Mars atmosphere, Max-Q telemetry, stage separation, and closed loss ledger"}),
                json!({"name": "propulsion_transfer", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"from":{"type":"string"},"to":{"type":"string"},"tof_days":{"type":"number"},"transfer_angle_deg":{"type":"number"}}}, "description": "Solve a patched-conic universal-variable Lambert interplanetary transfer (C3, Oberth burns) and 9x9 porkchop delta-v grid"}),
                json!({"name": "bench_bellows", "inputSchema":{"type":"object","additionalProperties":false,"required":["volume_ml","area_mm2","overpressure_pa"],"properties":{"volume_ml":{"type":"number"},"final_volume_ml":{"type":"number"},"squeeze_s":{"type":"number"},"area_mm2":{"type":"number"},"compliance_mm2_per_kpa":{"type":"number"},"max_area_mm2":{"type":"number"},"cd":{"type":"number"},"overpressure_pa":{"type":"number"},"closure":{"type":"string"},"trajectory":{"type":"string"},"max_duration_s":{"type":"number"},"steps":{"type":"integer"},"verify":{"type":"boolean"}}}, "description": "Run a moving-boundary bellows chamber discharge with boundary work accounting and optional N-vs-2N discretization verification"}),
                json!({"name": "bench_spectrum", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"volume_ml":{"type":"number"},"area_mm2":{"type":"number"},"cd":{"type":"number"},"overpressure_pa":{"type":"number"}}}, "description": "Synthesize a calibrated bench acoustic discharge and compute exact Parseval-verified radix-2 FFT spectral metrics"}),
                json!({"name": "model_credibility", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"model":{"type":"string"},"format":{"type":"string"}}}, "description": "Return the 8-factor NASA-STD-7009B Appendix E credibility self-assessment table per model (JSON or CSV)"}),
                json!({"name": "sobol_sensitivity", "inputSchema":{"type":"object","additionalProperties":false,"required":["observable"],"properties":{"observable":{"type":"string"},"samples":{"type":"integer"},"seed":{"type":"integer"}}}, "description": "Run seeded Saltelli/Jansen Sobol global sensitivity indices, bootstrap 95% CIs, and Kucherenko-Song DGSM screening"}),
                json!({"name": "mission_escape_earth", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"variant":{"type":"string"},"composition":{"type":"string"},"origin":{"type":"string"},"stages":{"type":"integer"},"no_joke":{"type":"boolean"}}}, "description": "Evaluate flagship Escape-Earth cold-gas/nozzle sizing and gravity-turn ascent (#103)"}),
                json!({"name": "mission_what_if", "inputSchema":{"type":"object","additionalProperties":false,"required":["mission"],"properties":{"mission":{"type":"string"},"body":{"type":"string"},"pressure_pa":{"type":"number"},"no_joke":{"type":"boolean"}}}, "description": "Evaluate What-If missions: containment, 15kt yield gap, or planet-binding energy (#104)"}),
                json!({"name": "field_schlieren", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"case":{"type":"string"},"cells":{"type":"integer"},"colormap":{"type":"string"}}}, "description": "Compute numerical schlieren |grad rho| peak locations and PNG SHA-256 on Euler cases (#105)"}),
                json!({"name": "acoustics_array", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"freq_hz":{"type":"number"},"dipole_x":{"type":"number"}}}, "description": "Simulate ACO-001 virtual phased mic array and DAS/CSM source localization (#106)"}),
                json!({"name": "expand_rarefied", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"kn":{"type":"number"},"length_over_radius":{"type":"number"},"run_tpmc":{"type":"boolean"},"seed":{"type":"integer"},"preset":{"type":"string"}}}, "description": "Evaluate Maxwell slip flow, Clausing effusion, seeded TPMC, or MEMS/cryo presets (#107)"}),
                json!({"name": "expand_strong_gravity", "inputSchema":{"type":"object","additionalProperties":false,"properties":{"mass_solar":{"type":"number"},"r_over_rs":{"type":"number"},"source_length_m":{"type":"number"},"parker":{"type":"boolean"},"temperature_k":{"type":"number"},"mu":{"type":"number"}}}, "description": "Evaluate Schwarzschild clock/audio redshift + tidal check or Parker isothermal wind (#108)"}),
                json!({"name": "study_eval", "inputSchema":{"type":"object","additionalProperties":false,"required":["design"],"properties":{"design":{"type":"object"},"from_block":{"type":"integer"},"blocks":{"type":"integer"},"carry":{"type":"object"}}}, "description": "Evaluate a declared read-only batch study block with deterministic caller-carried continuation (#119)"}),
            ];
            Ok(json!({
                "cacheControl": {"ttlMs": 3_600_000, "cacheScope": "server"},
                "tools": tools
            }))
        }
        "resources/list" => Ok(json!({
            "cacheControl": {"ttlMs": 3_600_000, "cacheScope": "server"},
            "resources": [
                {"uri": "fart://reference/rp1", "name": "Reference Pfft (ref:rp1:v1)", "mimeType": "application/json"},
                {"uri": "fart://models/registry", "name": "Model Registry", "mimeType": "application/json"}
            ]
        })),
        "resources/read" => {
            if params
                .keys()
                .any(|k| !matches!(k.as_str(), "uri" | "_meta"))
            {
                Err((-32602, "invalid params: unknown field".to_owned()))
            } else {
                match params.get("uri").and_then(Value::as_str) {
                    Some("fart://reference/rp1") => match inspect_reference_pfft_json() {
                        Ok(v) => Ok(json!({
                            "contents": [{
                                "uri": "fart://reference/rp1",
                                "mimeType": "application/json",
                                "text": v.to_string()
                            }]
                        })),
                        Err(_) => Err((-32603, "reference inspect failed".to_owned())),
                    },
                    Some("fart://models/registry") => Ok(json!({
                        "contents": [{
                            "uri": "fart://models/registry",
                            "mimeType": "application/json",
                            "text": model_registry_json().to_string()
                        }]
                    })),
                    Some(_) => Err((-32002, "resource not found".to_owned())),
                    None => Err((-32602, "invalid params: missing string uri".to_owned())),
                }
            }
        }
        "tools/call" => {
            if params
                .keys()
                .any(|k| !matches!(k.as_str(), "name" | "arguments" | "_meta"))
            {
                return json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": -32602, "message": "invalid params: unknown field"}
                })
                .to_string();
            }
            let Some(name) = params.get("name").and_then(Value::as_str) else {
                return json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "error": {"code": -32602, "message": "invalid params: missing string tool name"}
                })
                .to_string();
            };
            let args = match params.get("arguments") {
                None => serde_json::Map::new(),
                Some(Value::Object(map)) => map.clone(),
                Some(_) => {
                    return json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {"code": -32602, "message": "invalid arguments: expected object"}
                    })
                    .to_string();
                }
            };
            match name {
                "valve_design" => crate::designer::inspect(&args).map_err(|e| {
                    let bounded = crate::profiles::sanitize_token(&e);
                    (-32602, format!("invalid valve design: {bounded}"))
                }),
                "bench_worksheet" => {
                    if args.keys().any(|k| k != "worksheet") {
                        Err((-32602, "unknown argument for bench_worksheet".to_owned()))
                    } else if let Some(sheet) = args.get("worksheet").filter(|v| v.is_object()) {
                        match crate::worksheet::evaluate_worksheet(&sheet.to_string()) {
                            Ok(report) => Ok(json!({
                                "content": [{"type": "text", "text": report}]
                            })),
                            Err(e) => {
                                let bounded = crate::profiles::sanitize_token(&e);
                                Err((-32602, format!("invalid worksheet: {bounded}")))
                            }
                        }
                    } else {
                        Err((
                            -32602,
                            "bench_worksheet requires an object 'worksheet' argument".to_owned(),
                        ))
                    }
                }
                "equation_lookup" => {
                    if args.keys().any(|k| k != "query") {
                        Err((-32602, "unknown argument for equation_lookup".to_owned()))
                    } else {
                        let q = match args.get("query") {
                            None => None,
                            Some(Value::String(s))
                                if s.len() <= 128
                                    && !s.chars().any(crate::profiles::has_unsafe_text_char) =>
                            {
                                Some(s.as_str())
                            }
                            _ => {
                                return json!({
                                    "jsonrpc": "2.0",
                                    "id": id,
                                    "error": {"code": -32602, "message": "query must be a safe string <= 128 bytes"}
                                })
                                .to_string();
                            }
                        };
                        Ok(json!({
                            "content": [{"type": "text", "text": crate::profiles::search_equations(q)}]
                        }))
                    }
                }
                "world_profile_eval" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "world" | "volume_ml" | "area_mm2" | "cd" | "overpressure_pa"
                        )
                    }) {
                        Err((-32602, "unknown argument for world_profile_eval".to_owned()))
                    } else if let Some(world_id) = args
                        .get("world")
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty() && s.len() <= 64)
                    {
                        let opt_num = |key: &str, default: f64| -> Result<f64, (i32, String)> {
                            match args.get(key) {
                                None => Ok(default),
                                Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                                    (-32602, format!("'{key}' must be a finite number"))
                                }),
                            }
                        };
                        if let Some(world) = crate::profiles::find_world_profile(world_id) {
                            match (
                                opt_num("volume_ml", 100.0),
                                opt_num("area_mm2", 1.0),
                                opt_num("cd", 0.8),
                                opt_num("overpressure_pa", 930.0),
                            ) {
                                (Ok(v), Ok(a), Ok(cd), Ok(pa)) => {
                                    match crate::profiles::evaluate_world_puff(&world, v, a, cd, pa)
                                    {
                                        Ok(report) => Ok(json!({
                                            "content": [{"type": "text", "text": report}]
                                        })),
                                        Err(e) => {
                                            let bounded = crate::profiles::sanitize_token(&e);
                                            Err((
                                                -32602,
                                                format!("invalid world evaluation: {bounded}"),
                                            ))
                                        }
                                    }
                                }
                                (Err(e), _, _, _)
                                | (_, Err(e), _, _)
                                | (_, _, Err(e), _)
                                | (_, _, _, Err(e)) => Err(e),
                            }
                        } else {
                            Err((-32602, "unknown built-in world profile".to_owned()))
                        }
                    } else {
                        Err((
                            -32602,
                            "world_profile_eval requires string 'world' argument (<= 64 bytes)"
                                .to_owned(),
                        ))
                    }
                }
                "calc_convert" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "value" | "from" | "to" | "sigma" | "ambient_pa" | "ambient_sigma_pa"
                        )
                    }) {
                        Err((-32602, "unknown argument for calc_convert".to_owned()))
                    } else if let (Some(val), Some(from), Some(to)) = (
                        args.get("value").and_then(Value::as_str),
                        args.get("from").and_then(Value::as_str),
                        args.get("to").and_then(Value::as_str),
                    ) {
                        let opt_num = |key: &str| -> Result<Option<f64>, (i32, String)> {
                            match args.get(key) {
                                None => Ok(None),
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(
                                        || (-32602, format!("'{key}' must be a finite number")),
                                    )
                                }
                            }
                        };
                        match (
                            opt_num("sigma"),
                            opt_num("ambient_pa"),
                            opt_num("ambient_sigma_pa"),
                        ) {
                            (Ok(sigma), Ok(amb), Ok(amb_sig)) => {
                                match crate::calc::calc_convert_json(
                                    val, sigma, from, to, amb, amb_sig,
                                ) {
                                    Ok(report) => Ok(json!({
                                        "content": [{"type": "text", "text": report}]
                                    })),
                                    Err(e) => {
                                        let bounded = crate::profiles::sanitize_token(&e);
                                        Err((-32602, format!("conversion refused: {bounded}")))
                                    }
                                }
                            }
                            (Err(e), _, _) | (_, Err(e), _) | (_, _, Err(e)) => Err(e),
                        }
                    } else {
                        Err((
                            -32602,
                            "calc_convert requires string 'value', 'from', and 'to' arguments"
                                .to_owned(),
                        ))
                    }
                }
                "calc_roots" => {
                    if args
                        .keys()
                        .any(|k| !matches!(k.as_str(), "area_ratio" | "gamma"))
                    {
                        Err((-32602, "unknown argument for calc_roots".to_owned()))
                    } else if let Some(ar) = args
                        .get("area_ratio")
                        .and_then(Value::as_f64)
                        .filter(|x| x.is_finite())
                    {
                        let gamma_res = match args.get("gamma") {
                            None => Ok(1.4),
                            Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                                (-32602, "'gamma' must be a finite number".to_owned())
                            }),
                        };
                        match gamma_res {
                            Ok(gamma) => match crate::calc::calc_mach_area_json(ar, gamma) {
                                Ok(report) => Ok(json!({
                                    "content": [{"type": "text", "text": report}]
                                })),
                                Err(e) => {
                                    let bounded = crate::profiles::sanitize_token(&e);
                                    Err((-32602, format!("root solve failed: {bounded}")))
                                }
                            },
                            Err(e) => Err(e),
                        }
                    } else {
                        Err((
                            -32602,
                            "calc_roots requires finite numeric 'area_ratio' argument".to_owned(),
                        ))
                    }
                }
                "reference_inspect" => {
                    if !args.is_empty() {
                        Err((-32602, "unknown tool argument".to_owned()))
                    } else {
                        match inspect_reference_pfft_json() {
                            Ok(v) => Ok(json!({
                                "content": [{"type": "text", "text": v.to_string()}]
                            })),
                            Err(_) => Err((-32603, "reference inspect failed".to_owned())),
                        }
                    }
                }
                "model_list" => {
                    if !args.is_empty() {
                        Err((-32602, "unknown tool argument".to_owned()))
                    } else {
                        Ok(json!({
                            "content": [{"type": "text", "text": model_registry_json().to_string()}]
                        }))
                    }
                }
                "capability_inspect" => {
                    if args.keys().any(|k| k != "law_context") {
                        return json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {"code": -32602, "message": "unknown argument for capability_inspect"}
                        })
                        .to_string();
                    }
                    let ctx = match args.get("law_context") {
                        None => "earth.continuum.si@v0alpha1",
                        Some(Value::String(s)) => s.as_str(),
                        Some(_) => {
                            return json!({
                                "jsonrpc": "2.0",
                                "id": id,
                                "error": {"code": -32602, "message": "law_context must be a string"}
                            })
                            .to_string();
                        }
                    };
                    let Some((cid, ver)) = ctx.split_once('@') else {
                        return json!({
                            "jsonrpc": "2.0",
                            "id": id,
                            "error": {"code": -32602, "message": "law_context must have form id@version"}
                        })
                        .to_string();
                    };
                    match LawContextRef::new(cid, ver) {
                        Ok(r) => Ok(json!({
                            "content": [{"type": "text", "text": inspect_capabilities(&r).to_string()}]
                        })),
                        Err(_) => Err((-32602, "invalid law_context".to_owned())),
                    }
                }
                "challenge_list" => {
                    if !args.is_empty() {
                        Err((-32602, "unknown tool argument".to_owned()))
                    } else {
                        let public_list: Vec<Value> = campaign_challenges()
                            .into_iter()
                            .map(
                                |c| json!({"id": c.id, "title": c.title, "objective": c.objective}),
                            )
                            .collect();
                        Ok(json!({
                            "content": [{"type": "text", "text": Value::Array(public_list).to_string()}]
                        }))
                    }
                }
                "universe_eval" => {
                    let allowed = [
                        "universe",
                        "speed_of_light_m_s",
                        "boltzmann_j_k",
                        "planck_j_s",
                        "gravitational_const_m3_kg_s2",
                        "avogadro_per_mol",
                        "ambient_pressure_pa",
                        "ambient_temperature_k",
                        "molar_mass_kg_mol",
                        "gamma",
                        "gravity_m_s2",
                        "molecular_diameter_m",
                        "volume_ml",
                        "area_mm2",
                        "cd",
                        "overpressure_pa",
                    ];
                    if args.keys().any(|k| !allowed.contains(&k.as_str())) {
                        Err((-32602, "unknown argument for universe_eval".to_owned()))
                    } else {
                        let uid = match args.get("universe") {
                            None => "earth-standard",
                            Some(Value::String(s))
                                if s.len() <= 64
                                    && !s.chars().any(crate::profiles::has_unsafe_text_char) =>
                            {
                                s.as_str()
                            }
                            _ => {
                                return json!({
                                    "jsonrpc": "2.0",
                                    "id": id,
                                    "error": {"code": -32602, "message": "universe must be a safe string <= 64 bytes"}
                                })
                                .to_string();
                            }
                        };
                        let opt_num = |key: &str| -> Result<Option<f64>, (i32, String)> {
                            match args.get(key) {
                                None => Ok(None),
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(
                                        || (-32602, format!("{key} must be a finite number")),
                                    )
                                }
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let ov = crate::multiverse::UniverseOverrides {
                                speed_of_light_m_s: opt_num("speed_of_light_m_s")?,
                                boltzmann_j_k: opt_num("boltzmann_j_k")?,
                                planck_j_s: opt_num("planck_j_s")?,
                                gravitational_const_m3_kg_s2: opt_num(
                                    "gravitational_const_m3_kg_s2",
                                )?,
                                avogadro_per_mol: opt_num("avogadro_per_mol")?,
                                ambient_pressure_pa: opt_num("ambient_pressure_pa")?,
                                ambient_temperature_k: opt_num("ambient_temperature_k")?,
                                molar_mass_kg_mol: opt_num("molar_mass_kg_mol")?,
                                gamma: opt_num("gamma")?,
                                gravity_m_s2: opt_num("gravity_m_s2")?,
                                molecular_diameter_m: opt_num("molecular_diameter_m")?,
                            };
                            let bench = [
                                opt_num("volume_ml")?.unwrap_or(100.0),
                                opt_num("area_mm2")?.unwrap_or(1.0),
                                opt_num("cd")?.unwrap_or(0.8),
                                opt_num("overpressure_pa")?.unwrap_or(930.0),
                            ];
                            crate::multiverse::universe_eval_json(uid, &ov, bench)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "propulsion_nozzle" => {
                    let allowed = [
                        "scenario",
                        "gas",
                        "chamber_pressure_pa",
                        "chamber_temperature_k",
                        "ambient_pressure_pa",
                        "throat_area_m2",
                        "area_ratio",
                        "molar_mass_kg_mol",
                        "gamma",
                    ];
                    if args.keys().any(|k| !allowed.contains(&k.as_str())) {
                        Err((-32602, "unknown argument for propulsion_nozzle".to_owned()))
                    } else {
                        let sid = match args.get("scenario") {
                            None => "earth-bench-de-laval",
                            Some(Value::String(s))
                                if s.len() <= 64
                                    && !s.chars().any(crate::profiles::has_unsafe_text_char) =>
                            {
                                s.as_str()
                            }
                            _ => {
                                return json!({
                                    "jsonrpc": "2.0",
                                    "id": id,
                                    "error": {"code": -32602, "message": "scenario must be a safe string <= 64 bytes"}
                                })
                                .to_string();
                            }
                        };
                        let gas_opt = match args.get("gas") {
                            None => Ok(None),
                            Some(Value::String(s))
                                if s.len() <= 64
                                    && !s.chars().any(crate::profiles::has_unsafe_text_char) =>
                            {
                                Ok(Some(s.clone()))
                            }
                            _ => Err((-32602, "gas must be a safe string <= 64 bytes".to_owned())),
                        };
                        let opt_num = |key: &str| -> Result<Option<f64>, (i32, String)> {
                            match args.get(key) {
                                None => Ok(None),
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(
                                        || (-32602, format!("{key} must be a finite number")),
                                    )
                                }
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let ov = crate::propulsion::NozzleOverrides {
                                gas_id: gas_opt?,
                                chamber_pressure_pa: opt_num("chamber_pressure_pa")?,
                                chamber_temperature_k: opt_num("chamber_temperature_k")?,
                                ambient_pressure_pa: opt_num("ambient_pressure_pa")?,
                                throat_area_m2: opt_num("throat_area_m2")?,
                                area_ratio: opt_num("area_ratio")?,
                                molar_mass_kg_mol: opt_num("molar_mass_kg_mol")?,
                                gamma: opt_num("gamma")?,
                            };
                            crate::propulsion::propulsion_nozzle_json(sid, &ov)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "propulsion_mission" => {
                    let allowed = [
                        "body",
                        "dry_mass_kg",
                        "propellant_mass_kg",
                        "specific_impulse_s",
                        "thrust_n",
                        "start_altitude_m",
                        "target_altitude_m",
                    ];
                    if args.keys().any(|k| !allowed.contains(&k.as_str())) {
                        Err((-32602, "unknown argument for propulsion_mission".to_owned()))
                    } else {
                        let body = match args.get("body") {
                            None => Ok("earth"),
                            Some(Value::String(s))
                                if s.len() <= 64
                                    && !s.chars().any(crate::profiles::has_unsafe_text_char) =>
                            {
                                Ok(s.as_str())
                            }
                            _ => Err((-32602, "body must be a safe string <= 64 bytes".to_owned())),
                        };
                        let req_num = |key: &str| -> Result<f64, (i32, String)> {
                            args.get(key)
                                .and_then(Value::as_f64)
                                .filter(|x| x.is_finite())
                                .ok_or_else(|| (-32602, format!("{key} must be a finite number")))
                        };
                        let opt_num = |key: &str| -> Result<Option<f64>, (i32, String)> {
                            match args.get(key) {
                                None => Ok(None),
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(
                                        || (-32602, format!("{key} must be a finite number")),
                                    )
                                }
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            crate::propulsion::propulsion_mission_for_body_json(
                                body?,
                                req_num("dry_mass_kg")?,
                                req_num("propellant_mass_kg")?,
                                req_num("specific_impulse_s")?,
                                opt_num("thrust_n")?,
                                opt_num("start_altitude_m")?,
                                opt_num("target_altitude_m")?,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "propulsion_realgas" => {
                    if args
                        .keys()
                        .any(|k| !matches!(k.as_str(), "gas" | "temperature_k" | "pressure_pa"))
                    {
                        Err((-32602, "unknown argument for propulsion_realgas".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let gas = args
                                .get("gas")
                                .and_then(Value::as_str)
                                .filter(|s| {
                                    !s.is_empty()
                                        && s.len() <= 64
                                        && !s.chars().any(crate::profiles::has_unsafe_text_char)
                                })
                                .ok_or_else(|| {
                                    (-32602, "gas must be a safe string <= 64 bytes".to_owned())
                                })?;
                            let tk = args
                                .get("temperature_k")
                                .and_then(Value::as_f64)
                                .filter(|x| x.is_finite())
                                .ok_or_else(|| {
                                    (-32602, "temperature_k must be a finite number".to_owned())
                                })?;
                            let pa = args
                                .get("pressure_pa")
                                .and_then(Value::as_f64)
                                .filter(|x| x.is_finite())
                                .ok_or_else(|| {
                                    (-32602, "pressure_pa must be a finite number".to_owned())
                                })?;
                            crate::propulsion::propulsion_realgas_json(gas, tk, pa)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "propulsion_launch" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "vehicle" | "pitch_kick_deg" | "target_altitude_m"
                        )
                    }) {
                        Err((-32602, "unknown argument for propulsion_launch".to_owned()))
                    } else {
                        let opt_num = |key: &str| -> Result<Option<f64>, (i32, String)> {
                            match args.get(key) {
                                None => Ok(None),
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(
                                        || (-32602, format!("{key} must be a finite number")),
                                    )
                                }
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let vehicle = match args.get("vehicle") {
                                None => "earth-leo-two-stage",
                                Some(Value::String(s))
                                    if !s.is_empty()
                                        && s.len() <= 64
                                        && !s
                                            .chars()
                                            .any(crate::profiles::has_unsafe_text_char) =>
                                {
                                    s.as_str()
                                }
                                _ => {
                                    return Err((
                                        -32602,
                                        "vehicle must be a safe string <= 64 bytes".to_owned(),
                                    ));
                                }
                            };
                            crate::propulsion::propulsion_launch_json(
                                vehicle,
                                opt_num("pitch_kick_deg")?,
                                opt_num("target_altitude_m")?,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "propulsion_transfer" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "from" | "to" | "tof_days" | "transfer_angle_deg"
                        )
                    }) {
                        Err((
                            -32602,
                            "unknown argument for propulsion_transfer".to_owned(),
                        ))
                    } else {
                        let opt_num = |key: &str| -> Result<Option<f64>, (i32, String)> {
                            match args.get(key) {
                                None => Ok(None),
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).map(Some).ok_or_else(
                                        || (-32602, format!("{key} must be a finite number")),
                                    )
                                }
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let opt_planet =
                                |key: &str, default: &'static str| -> Result<&str, (i32, String)> {
                                    match args.get(key) {
                                        None => Ok(default),
                                        Some(Value::String(s))
                                            if !s.is_empty()
                                                && s.len() <= 32
                                                && !s
                                                    .chars()
                                                    .any(crate::profiles::has_unsafe_text_char) =>
                                        {
                                            Ok(s.as_str())
                                        }
                                        _ => Err((
                                            -32602,
                                            format!("{key} must be a safe string <= 32 bytes"),
                                        )),
                                    }
                                };
                            crate::propulsion::propulsion_transfer_json(
                                opt_planet("from", "earth")?,
                                opt_planet("to", "mars")?,
                                opt_num("tof_days")?,
                                opt_num("transfer_angle_deg")?,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "bench_bellows" => {
                    let allowed = [
                        "volume_ml",
                        "final_volume_ml",
                        "squeeze_s",
                        "area_mm2",
                        "compliance_mm2_per_kpa",
                        "max_area_mm2",
                        "cd",
                        "overpressure_pa",
                        "closure",
                        "trajectory",
                        "max_duration_s",
                        "steps",
                        "verify",
                    ];
                    if args.keys().any(|k| !allowed.contains(&k.as_str())) {
                        Err((-32602, "unknown argument for bench_bellows".to_owned()))
                    } else {
                        let req_num = |key: &str| -> Result<f64, (i32, String)> {
                            args.get(key)
                                .and_then(Value::as_f64)
                                .filter(|x| x.is_finite())
                                .ok_or_else(|| (-32602, format!("{key} must be a finite number")))
                        };
                        let opt_num = |key: &str, default: f64| -> Result<f64, (i32, String)> {
                            match args.get(key) {
                                None => Ok(default),
                                Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                                    (-32602, format!("{key} must be a finite number"))
                                }),
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let v0 = req_num("volume_ml")?;
                            let area = req_num("area_mm2")?;
                            let overp = req_num("overpressure_pa")?;
                            let steps = match args.get("steps") {
                                None => 2_000usize,
                                Some(v) => {
                                    let n = v.as_u64().ok_or_else(|| {
                                        (-32602, "steps must be an integer".to_owned())
                                    })?;
                                    if !(100..=20_000).contains(&n) {
                                        return Err((
                                            -32602,
                                            "steps must be in 100..=20000 for MCP".to_owned(),
                                        ));
                                    }
                                    n as usize
                                }
                            };
                            let verify = match args.get("verify") {
                                None => false,
                                Some(Value::Bool(b)) => *b,
                                Some(_) => {
                                    return Err((-32602, "verify must be a boolean".to_owned()));
                                }
                            };
                            let closure = match args.get("closure") {
                                None => "isothermal".to_owned(),
                                Some(Value::String(s))
                                    if matches!(s.as_str(), "isothermal" | "adiabatic") =>
                                {
                                    s.clone()
                                }
                                _ => {
                                    return Err((
                                        -32602,
                                        "closure must be isothermal or adiabatic".to_owned(),
                                    ));
                                }
                            };
                            let trajectory = match args.get("trajectory") {
                                None => "cosine".to_owned(),
                                Some(Value::String(s))
                                    if matches!(s.as_str(), "rigid" | "linear" | "cosine") =>
                                {
                                    s.clone()
                                }
                                _ => {
                                    return Err((
                                        -32602,
                                        "trajectory must be rigid, linear, or cosine".to_owned(),
                                    ));
                                }
                            };
                            let req = crate::bench::BellowsRequest {
                                initial_volume_ml: v0,
                                final_volume_ml: opt_num("final_volume_ml", v0)?,
                                squeeze_duration_s: opt_num("squeeze_s", 0.08)?,
                                area_mm2: area,
                                compliance_mm2_per_kpa: opt_num("compliance_mm2_per_kpa", 0.0)?,
                                max_area_mm2: opt_num("max_area_mm2", area)?,
                                cd: opt_num("cd", 0.8)?,
                                overpressure_pa: overp,
                                closure,
                                trajectory,
                                max_duration_s: opt_num("max_duration_s", 2.0)?,
                                steps,
                                verify,
                            };
                            crate::bench::bellows_report(&req)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "bench_spectrum" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "volume_ml" | "area_mm2" | "cd" | "overpressure_pa"
                        )
                    }) {
                        Err((-32602, "unknown argument for bench_spectrum".to_owned()))
                    } else {
                        let opt_num = |key: &str, default: f64| -> Result<f64, (i32, String)> {
                            match args.get(key) {
                                None => Ok(default),
                                Some(v) => v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                                    (-32602, format!("{key} must be a finite number"))
                                }),
                            }
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let settings = [
                                opt_num("volume_ml", 100.0)?,
                                opt_num("area_mm2", 1.0)?,
                                opt_num("cd", 0.8)?,
                                opt_num("overpressure_pa", 930.0)?,
                            ];
                            let cap = crate::bench::capture(settings)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))?;
                            crate::bench::spectrum_from_wav(&cap.wav)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "model_credibility" => {
                    if args
                        .keys()
                        .any(|k| !matches!(k.as_str(), "model" | "format"))
                    {
                        Err((-32602, "unknown argument for model_credibility".to_owned()))
                    } else {
                        let model = match args.get("model") {
                            None => Ok(None),
                            Some(Value::String(s))
                                if s.len() <= 96
                                    && !s.chars().any(crate::profiles::has_unsafe_text_char) =>
                            {
                                Ok(Some(s.as_str()))
                            }
                            _ => {
                                Err((-32602, "model must be a safe string <= 96 bytes".to_owned()))
                            }
                        };
                        let fmt = match args.get("format") {
                            None => Ok("json"),
                            Some(Value::String(s)) if s == "json" || s == "csv" => Ok(s.as_str()),
                            _ => Err((-32602, "format must be json or csv".to_owned())),
                        };
                        let res = (|| -> Result<String, (i32, String)> {
                            let m = model?;
                            match fmt? {
                                "csv" => crate::credibility::credibility_table_csv(m)
                                    .map_err(|e| (-32602, crate::profiles::sanitize_token(&e))),
                                _ => crate::credibility::credibility_table_json(m)
                                    .map(|v| v.to_string())
                                    .map_err(|e| (-32602, crate::profiles::sanitize_token(&e))),
                            }
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "sobol_sensitivity" => {
                    if args
                        .keys()
                        .any(|k| !matches!(k.as_str(), "observable" | "samples" | "seed"))
                    {
                        Err((-32602, "unknown argument for sobol_sensitivity".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let obs = args
                                .get("observable")
                                .and_then(Value::as_str)
                                .filter(|s| {
                                    !s.is_empty()
                                        && s.len() <= 48
                                        && !s.chars().any(crate::profiles::has_unsafe_text_char)
                                })
                                .ok_or_else(|| {
                                    (
                                        -32602,
                                        "observable must be a non-empty safe string".to_owned(),
                                    )
                                })?;
                            let n = match args.get("samples") {
                                None => 256usize,
                                Some(v) => {
                                    let val = v.as_u64().ok_or_else(|| {
                                        (-32602, "samples must be an integer".to_owned())
                                    })?;
                                    if !(16..=4_096).contains(&val) {
                                        return Err((
                                            -32602,
                                            "samples must be in 16..=4096 for MCP".to_owned(),
                                        ));
                                    }
                                    val as usize
                                }
                            };
                            let seed = match args.get("seed") {
                                None => 777u64,
                                Some(v) => v.as_u64().ok_or_else(|| {
                                    (-32602, "seed must be an unsigned integer".to_owned())
                                })?,
                            };
                            crate::bench::sobol_sensitivity_json(obs, n, seed)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "mission_escape_earth" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "variant" | "composition" | "origin" | "stages" | "no_joke"
                        )
                    }) {
                        Err((
                            -32602,
                            "unknown argument for mission_escape_earth".to_owned(),
                        ))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let mut cfg = match args.get("variant") {
                                None => fart_core::missions::EscapeEarthConfig::default(),
                                Some(Value::String(s))
                                    if s.len() <= 48
                                        && !s
                                            .chars()
                                            .any(crate::profiles::has_unsafe_text_char) =>
                                {
                                    fart_core::missions::EscapeEarthConfig::from_variant(s)
                                        .map_err(|e| (-32602, e))?
                                }
                                _ => {
                                    return Err((
                                        -32602,
                                        "variant must be a safe string".to_owned(),
                                    ));
                                }
                            };
                            if let Some(v) = args.get("composition") {
                                cfg.composition = v
                                    .as_str()
                                    .filter(|s| {
                                        s.len() <= 48
                                            && !s.chars().any(crate::profiles::has_unsafe_text_char)
                                    })
                                    .ok_or_else(|| {
                                        (-32602, "composition must be a safe string".to_owned())
                                    })?
                                    .to_owned();
                            }
                            if let Some(v) = args.get("origin") {
                                cfg.origin = v
                                    .as_str()
                                    .filter(|s| {
                                        s.len() <= 48
                                            && !s.chars().any(crate::profiles::has_unsafe_text_char)
                                    })
                                    .ok_or_else(|| {
                                        (-32602, "origin must be a safe string".to_owned())
                                    })?
                                    .to_owned();
                            }
                            if let Some(v) = args.get("stages") {
                                let n = v.as_u64().ok_or_else(|| {
                                    (-32602, "stages must be an integer".to_owned())
                                })?;
                                if !(1..=6).contains(&n) {
                                    return Err((-32602, "stages must be in 1..=6".to_owned()));
                                }
                                cfg.stages = n as usize;
                            }
                            let no_joke = match args.get("no_joke") {
                                None => false,
                                Some(Value::Bool(b)) => *b,
                                _ => {
                                    return Err((-32602, "no_joke must be boolean".to_owned()));
                                }
                            };
                            crate::missions::render_escape_earth(
                                &cfg,
                                crate::missions::MissionFormat::Json,
                                no_joke,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "mission_what_if" => {
                    if args.keys().any(|k| {
                        !matches!(k.as_str(), "mission" | "body" | "pressure_pa" | "no_joke")
                    }) {
                        Err((-32602, "unknown argument for mission_what_if".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let mission = args
                                .get("mission")
                                .and_then(Value::as_str)
                                .filter(|s| {
                                    !s.is_empty()
                                        && s.len() <= 48
                                        && !s.chars().any(crate::profiles::has_unsafe_text_char)
                                })
                                .ok_or_else(|| {
                                    (-32602, "mission must be a safe string".to_owned())
                                })?;
                            let body = match args.get("body") {
                                None => None,
                                Some(Value::String(s))
                                    if s.len() <= 48
                                        && !s
                                            .chars()
                                            .any(crate::profiles::has_unsafe_text_char) =>
                                {
                                    Some(s.as_str())
                                }
                                _ => return Err((-32602, "body must be a safe string".to_owned())),
                            };
                            let p = match args.get("pressure_pa") {
                                None => None,
                                Some(v) => {
                                    Some(v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                                        (-32602, "pressure_pa must be finite".to_owned())
                                    })?)
                                }
                            };
                            let no_joke = match args.get("no_joke") {
                                None => false,
                                Some(Value::Bool(b)) => *b,
                                _ => return Err((-32602, "no_joke must be boolean".to_owned())),
                            };
                            crate::missions::render_what_if(
                                mission,
                                crate::missions::MissionFormat::Json,
                                no_joke,
                                None,
                                body,
                                p,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "field_schlieren" => {
                    if args
                        .keys()
                        .any(|k| !matches!(k.as_str(), "case" | "cells" | "colormap"))
                    {
                        Err((-32602, "unknown argument for field_schlieren".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let case_name = match args.get("case") {
                                None => "sod-shock-tube",
                                Some(Value::String(s))
                                    if s.len() <= 48
                                        && !s
                                            .chars()
                                            .any(crate::profiles::has_unsafe_text_char) =>
                                {
                                    s.as_str()
                                }
                                _ => return Err((-32602, "case must be a safe string".to_owned())),
                            };
                            let cells = match args.get("cells") {
                                None => 120usize,
                                Some(v) => {
                                    let val = v.as_u64().ok_or_else(|| {
                                        (-32602, "cells must be an integer".to_owned())
                                    })?;
                                    if !(40..=800).contains(&val) {
                                        return Err((
                                            -32602,
                                            "cells must be in 40..=800".to_owned(),
                                        ));
                                    }
                                    val as usize
                                }
                            };
                            let cmap = match args.get("colormap") {
                                None => "cividis",
                                Some(Value::String(s)) => s.as_str(),
                                _ => return Err((-32602, "colormap must be string".to_owned())),
                            };
                            crate::acoustics_lab::field_schlieren_json(
                                case_name,
                                cells,
                                fart_core::field::RiemannFlux::Hllc,
                                cmap,
                                None,
                                false,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "acoustics_array" => {
                    if args
                        .keys()
                        .any(|k| !matches!(k.as_str(), "freq_hz" | "dipole_x"))
                    {
                        Err((-32602, "unknown argument for acoustics_array".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let f = match args.get("freq_hz") {
                                None => 2_000.0,
                                Some(v) => v
                                    .as_f64()
                                    .filter(|x| x.is_finite())
                                    .ok_or_else(|| (-32602, "freq_hz must be finite".to_owned()))?,
                            };
                            let dx = match args.get("dipole_x") {
                                None => 0.0,
                                Some(v) => {
                                    v.as_f64().filter(|x| x.is_finite()).ok_or_else(|| {
                                        (-32602, "dipole_x must be finite".to_owned())
                                    })?
                                }
                            };
                            crate::acoustics_lab::acoustics_array_json(
                                [0.15, -0.10],
                                f,
                                dx,
                                "viridis",
                                None,
                                false,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "expand_rarefied" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "kn" | "length_over_radius" | "run_tpmc" | "seed" | "preset"
                        )
                    }) {
                        Err((-32602, "unknown argument for expand_rarefied".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let opt_f = |k: &str, d: f64| -> Result<f64, (i32, String)> {
                                match args.get(k) {
                                    None => Ok(d),
                                    Some(v) => v
                                        .as_f64()
                                        .filter(|x| x.is_finite())
                                        .ok_or_else(|| (-32602, format!("{k} must be finite"))),
                                }
                            };
                            let kn = opt_f("kn", 0.03)?;
                            let lr = opt_f("length_over_radius", 1.0)?;
                            let run_tpmc = match args.get("run_tpmc") {
                                None => false,
                                Some(v) => v.as_bool().ok_or_else(|| {
                                    (-32602, "run_tpmc must be boolean".to_owned())
                                })?,
                            };
                            let seed = match args.get("seed") {
                                None => 42u64,
                                Some(v) => v
                                    .as_u64()
                                    .ok_or_else(|| (-32602, "seed must be u64".to_owned()))?,
                            };
                            let preset = match args.get("preset") {
                                None => None,
                                Some(Value::String(s))
                                    if s.len() <= 48
                                        && !s
                                            .chars()
                                            .any(crate::profiles::has_unsafe_text_char) =>
                                {
                                    Some(s.as_str())
                                }
                                _ => {
                                    return Err((-32602, "preset must be safe string".to_owned()));
                                }
                            };
                            crate::expansions::rarefied_pack_json(kn, lr, run_tpmc, seed, preset)
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "expand_strong_gravity" => {
                    if args.keys().any(|k| {
                        !matches!(
                            k.as_str(),
                            "mass_solar"
                                | "r_over_rs"
                                | "source_length_m"
                                | "parker"
                                | "temperature_k"
                                | "mu"
                        )
                    }) {
                        Err((
                            -32602,
                            "unknown argument for expand_strong_gravity".to_owned(),
                        ))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let opt_f = |k: &str, d: f64| -> Result<f64, (i32, String)> {
                                match args.get(k) {
                                    None => Ok(d),
                                    Some(v) => v
                                        .as_f64()
                                        .filter(|x| x.is_finite())
                                        .ok_or_else(|| (-32602, format!("{k} must be finite"))),
                                }
                            };
                            let parker = match args.get("parker") {
                                None => false,
                                Some(v) => v
                                    .as_bool()
                                    .ok_or_else(|| (-32602, "parker must be boolean".to_owned()))?,
                            };
                            let mass = opt_f("mass_solar", if parker { 1.0 } else { 4.3e6 })?;
                            if parker {
                                let temp = opt_f("temperature_k", 1.5e6)?;
                                let mu = opt_f("mu", 0.6)?;
                                crate::expansions::parker_wind_json(mass, temp, mu)
                                    .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                            } else {
                                let r_over_rs = opt_f("r_over_rs", 10.0)?;
                                let ell = opt_f("source_length_m", 0.1)?;
                                crate::expansions::strong_gravity_pack_json(
                                    mass, r_over_rs, ell, 200.0, 0.5,
                                )
                                .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                            }
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                "study_eval" => {
                    if args.keys().any(|k| {
                        !matches!(k.as_str(), "design" | "from_block" | "blocks" | "carry")
                    }) {
                        Err((-32602, "unknown argument for study_eval".to_owned()))
                    } else {
                        let res = (|| -> Result<String, (i32, String)> {
                            let d_obj = args
                                .get("design")
                                .and_then(Value::as_object)
                                .ok_or_else(|| (-32602, "design must be an object".to_owned()))?;
                            if d_obj.keys().any(|k| {
                                !matches!(
                                    k.as_str(),
                                    "sampler"
                                        | "observable"
                                        | "total_blocks"
                                        | "block_size"
                                        | "seed"
                                        | "threads"
                                )
                            }) {
                                return Err((-32602, "unknown field in design".to_owned()));
                            }
                            let sampler = match d_obj.get("sampler") {
                                None => crate::batch::BatchSampler::Sobol,
                                Some(v) => {
                                    crate::batch::BatchSampler::parse(v.as_str().ok_or_else(
                                        || (-32602, "sampler must be string".to_owned()),
                                    )?)
                                    .map_err(|e| (-32602, e))?
                                }
                            };
                            let observable = match d_obj.get("observable") {
                                None => crate::batch::BatchObservable::T99S,
                                Some(v) => {
                                    crate::batch::BatchObservable::parse(v.as_str().ok_or_else(
                                        || (-32602, "observable must be string".to_owned()),
                                    )?)
                                    .map_err(|e| (-32602, e))?
                                }
                            };
                            let total_blocks = match d_obj.get("total_blocks") {
                                None => 4usize,
                                Some(v) => v
                                    .as_u64()
                                    .and_then(|n| usize::try_from(n).ok())
                                    .ok_or_else(|| {
                                        (-32602, "total_blocks must be integer".to_owned())
                                    })?,
                            };
                            let block_size = match d_obj.get("block_size") {
                                None => 256usize,
                                Some(v) => v
                                    .as_u64()
                                    .and_then(|n| usize::try_from(n).ok())
                                    .ok_or_else(|| {
                                        (-32602, "block_size must be integer".to_owned())
                                    })?,
                            };
                            let seed = match d_obj.get("seed") {
                                None => 42_u64,
                                Some(v) => v
                                    .as_u64()
                                    .ok_or_else(|| (-32602, "seed must be u64".to_owned()))?,
                            };
                            let threads = match d_obj.get("threads") {
                                None => 4usize,
                                Some(v) => v
                                    .as_u64()
                                    .and_then(|n| usize::try_from(n).ok())
                                    .ok_or_else(|| {
                                        (-32602, "threads must be integer".to_owned())
                                    })?,
                            };
                            let design = crate::batch::StudyDesign {
                                sampler,
                                observable,
                                total_blocks,
                                block_size,
                                seed,
                                threads,
                            };
                            let from_block = match args.get("from_block") {
                                None => 0usize,
                                Some(v) => v
                                    .as_u64()
                                    .and_then(|n| usize::try_from(n).ok())
                                    .ok_or_else(|| {
                                        (-32602, "from_block must be integer".to_owned())
                                    })?,
                            };
                            let blocks = match args.get("blocks") {
                                None => 1usize,
                                Some(v) => v
                                    .as_u64()
                                    .and_then(|n| usize::try_from(n).ok())
                                    .ok_or_else(|| (-32602, "blocks must be integer".to_owned()))?,
                            };
                            let carry = match args.get("carry") {
                                None | Some(Value::Null) => None,
                                Some(Value::Object(c)) => {
                                    if c.keys().any(|k| {
                                        !matches!(
                                            k.as_str(),
                                            "design_digest"
                                                | "next_block"
                                                | "rows_done"
                                                | "sum"
                                                | "sum_sq"
                                                | "min"
                                                | "max"
                                                | "chained_digest"
                                        )
                                    }) {
                                        return Err((-32602, "unknown field in carry".to_owned()));
                                    }
                                    let get_str = |k: &str| -> Result<String, (i32, String)> {
                                        c.get(k)
                                            .and_then(Value::as_str)
                                            .map(str::to_owned)
                                            .ok_or_else(|| {
                                                (-32602, format!("carry.{k} must be string"))
                                            })
                                    };
                                    let get_u = |k: &str| -> Result<usize, (i32, String)> {
                                        c.get(k)
                                            .and_then(Value::as_u64)
                                            .and_then(|n| usize::try_from(n).ok())
                                            .ok_or_else(|| {
                                                (-32602, format!("carry.{k} must be integer"))
                                            })
                                    };
                                    let get_f = |k: &str| -> Result<f64, (i32, String)> {
                                        c.get(k).and_then(Value::as_f64).ok_or_else(|| {
                                            (-32602, format!("carry.{k} must be number"))
                                        })
                                    };
                                    Some(crate::batch::StudyCarry {
                                        design_digest: get_str("design_digest")?,
                                        next_block: get_u("next_block")?,
                                        rows_done: get_u("rows_done")?,
                                        sum: get_f("sum")?,
                                        sum_sq: get_f("sum_sq")?,
                                        min: get_f("min")?,
                                        max: get_f("max")?,
                                        chained_digest: get_str("chained_digest")?,
                                    })
                                }
                                Some(_) => {
                                    return Err((-32602, "carry must be an object".to_owned()));
                                }
                            };
                            crate::batch::evaluate_study_block_json(
                                &design, from_block, blocks, carry,
                            )
                            .map_err(|e| (-32602, crate::profiles::sanitize_token(&e)))
                        })();
                        res.map(|text| json!({"content": [{"type": "text", "text": text}]}))
                    }
                }
                _ => Err((-32601, "unknown tool".to_owned())),
            }
        }
        _ => Err((-32601, "method not found".to_owned())),
    };

    match result {
        Ok(res) => json!({"jsonrpc": "2.0", "id": id, "result": res}).to_string(),
        Err((code, msg)) => {
            json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": msg}}).to_string()
        }
    }
}

/// Emit the A2A `1.0` Agent Card describing F.A.R.T. Lab's scientific skills,
/// streaming & spectator support, and explicit scientific-honesty boundaries.
pub fn a2a_agent_card_json() -> String {
    json!({
        "protocolVersion": A2A_PROTOCOL_VERSION,
        "name": "F.A.R.T. Lab Scientific Continuum Agent",
        "version": env!("CARGO_PKG_VERSION"),
        "description": "Deterministic continuum fluid-acoustics laboratory with explicit conservation ledgers, typed refusals, and G0-G4 challenges.",
        "capabilities": {
            "streaming": true,
            "pushNotifications": false,
            "stateTransitionHistory": true,
            "readOnlySpectator": true
        },
        "skills": [
            {"id": "coupled-blowdown", "name": "Coupled Reservoir-Restriction Blowdown"},
            {"id": "reference-pfft", "name": "Reference Pfft (ref:rp1:v1) Metrology"},
            {"id": "campaign-challenges", "name": "G0-G4 & C-Sharp Correspondence Authoritative Evaluation"}
        ],
        "scientificHonesty": {
            "empiricalValidationClaimed": false,
            "hiddenGroundTruthProtected": true
        }
    })
    .to_string()
}

/// Execute a bounded A2A `1.0` task (`tasks/send`, `tasks/sendSubscribe`,
/// `tasks/cancel`, or `spectator`) over `GeneralizedPlayService`.
pub fn run_a2a_task_json(
    method: &str,
    challenge_id: &str,
    overpressure_pa: f64,
) -> Result<String, String> {
    let mut svc = GeneralizedPlayService::new("a2a-session", challenge_id)?;
    let op = svc.issue_handle(PlayRole::Operator, 10);
    let spec = svc.issue_handle(PlayRole::Spectator, 10);
    let task_id = "task-1";
    svc.submit_task(&op.token, task_id)
        .map_err(|e| e.to_owned())?;

    match method {
        "tasks/cancel" => {
            let st = svc
                .cancel_task(&op.token, task_id)
                .map_err(|e| e.to_owned())?;
            Ok(json!({
                "protocolVersion": A2A_PROTOCOL_VERSION,
                "taskId": task_id,
                "state": st.as_str()
            })
            .to_string())
        }
        "spectator" => {
            let delta = svc
                .get_masked_delta(
                    &spec.token,
                    &["revision", "challenge", "hidden_target_overpressure_pa"],
                )
                .map_err(|e| e.to_owned())?;
            Ok(json!({
                "protocolVersion": A2A_PROTOCOL_VERSION,
                "taskId": task_id,
                "spectatorView": delta
            })
            .to_string())
        }
        "tasks/send" | "tasks/sendSubscribe" => {
            svc.commit_overpressure(&op.token, "a2a-idem-1", overpressure_pa)
                .map_err(|e| e.to_owned())?;
            let eval = svc
                .evaluate_challenge(&op.token, task_id)
                .map_err(|e| e.to_owned())?;
            let events = if method == "tasks/sendSubscribe" {
                json!(["submitted", "working", "completed"])
            } else {
                Value::Null
            };
            Ok(json!({
                "protocolVersion": A2A_PROTOCOL_VERSION,
                "taskId": task_id,
                "state": "completed",
                "streamEvents": events,
                "evaluation": {
                    "challenge_id": eval.challenge_id,
                    "passed": eval.passed,
                    "elapsed_s": eval.elapsed_s,
                    "relative_error_band": eval.relative_error_band,
                    "evaluation_signature": eval.evaluation_signature
                }
            })
            .to_string())
        }
        _ => Err(
            "unknown A2A method; use tasks/send, tasks/sendSubscribe, tasks/cancel, or spectator"
                .to_owned(),
        ),
    }
}

/// Lowercase hex-encoded SHA-256 digest of `bytes`.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
