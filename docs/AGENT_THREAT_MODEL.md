# Agent Protocols, Threat Model, and Benchmark Methodology

This document specifies the agent schemas, MCP `2026-07-28` and A2A `1.0`
compatibility contracts, security threat model, conformance evidence, and
matched-baseline evaluation methodology for F.A.R.T. Lab.

## 1. Supported agent protocol surfaces

- **MCP (`2026-07-28` stdio JSON-RPC):** Exposed via `fart mcp describe` and
  `fart mcp stdio` (`crates/fart-services/src/agent_play.rs`). Supports
  `initialize`, `ping`, `tools/list`, `tools/call` (27 read-only tools across
  valve design, worksheets, equations, world/universe profiles, exact unit
  calc, propulsion/ascent/transfer, FSI/credibility/Sobol, missions, Schlieren
  and acoustics lab, rarefied/strong-gravity, and bounded `study_eval`
  continuations), `resources/list`, and `resources/read` over bounded
  line-delimited stdin/stdout with zero ambient network listening.
- **A2A (`1.0` Agent Card, Tasks, and Spectator):** Exposed via `fart a2a card`
  and `fart a2a task`. Implements `tasks/send`, `tasks/sendSubscribe`,
  `tasks/cancel`, and read-only `spectator` views.
- **Wire schema:** Ratified in [play-session.v1.schema.json](../testdata/schemas/play-session.v1.schema.json)
  and indexed as RFC-003 in [RFC_INDEX.md](RFC_INDEX.md).

## 2. Security threat model

| Threat | Mitigation | Verification |
| --- | --- | --- |
| Ground-truth leakage to challenger or spectator | `ChallengeSpec::hidden_target_overpressure_pa` is private; `get_masked_delta` whitelists public fields only and strips unknown field masks | `crates/fart-services/tests/wave7_services.rs`, `wave13_assurance.rs` |
| Unauthorized mutation by spectator or expired agent | Role-bound `PlayHandle` tokens check logical `expires_at_tick` and reject `PlayRole::Spectator` on every write or evaluation call | `GeneralizedPlayService::verify_handle` |
| Replay / double-spend of challenge attempts | Strict `idempotency_key` deduplication returns cached receipts without duplicating state transitions | `GeneralizedPlayService::commit_overpressure` |
| Unbounded payload or archive exhaustion | Fixed byte ceilings (64 KiB per command/MCP line, 1 MiB session/MCP stream, 8 MiB play transcript, 16 MiB `.fart` archive) enforced before parsing; hostile archive fuzz tests | `crates/fart-services/tests/wave13_assurance.rs` |
| Prompt injection / prose-to-solver bypass | `fart ask --dry-run` compiles prose into an inspectable proposal + SHA-256 receipt without ever mutating state or executing a solver | `crates/fart-services/src/ask.rs` |
| Native UI automation abuse | `fart-gdext` automation driver is opt-in, visibly flagged (`automation_indicator_visible`), and refused when disabled | `crates/fart-gdext/tests/enclosure.rs` |

## 3. Benchmark methodology and matched human baseline

All G0–G4 challenges, the `C-Sharp Correspondence` G4 campaign, and the G5
Consortium benchmark follow strict scientific evaluation hygiene:

1. **Repeated-seed evaluation:** Campaigns execute across multiple deterministic
   Philox4x32-10 seeds to measure variance rather than single-run luck.
2. **Transfer and dropout recovery:** Agents are evaluated on unseen target
   pressure regimes and resumed from mid-session `PlayCheckpoint` branches to
   test state recovery without leaking hidden targets.
3. **Proof-quality scoring:** Passing requires both numerical accuracy within
   `tolerance_rel` and valid signed `SignedEvaluation` receipts with closed
   physics conservation ledgers.
4. **Matched human baseline:** Human and AI agents share identical typed action
   surfaces, identical attempt/branch budgets, identical logical-tick accounting
   (zero wall-clock penalty), and identical read-only visibility rules.
5. **Executable conformance harness:** Verified continuously by
   `crates/fart-services/tests/wave13_assurance.rs`.
