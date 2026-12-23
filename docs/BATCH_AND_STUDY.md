# Parallel Batch Engine, Lazy Spectrograms & MCP Study Continuation

[Research index](research/README.md) · [Verification plan](VERIFICATION.md) · [Agent integration](AGENT_INTEGRATION.md)

Documentation for Wave C3 throughput, projection-on-read architecture, and bounded agent
studies (`#114`, `#115`, `#117`, `#119`).

## 16-lane Goertzel & projection-on-read (`#115`)

- **16-lane Goertzel (`spectrum_16lane`):** Processes four 16-bin groups across each centered
  1,536-sample periodic-Hann frame in `crates/fart-services/src/bench.rs`, executing the exact
  same IEEE-754 operation order per bin as `spectrum_scalar_reference` so all 6,144 `u8`
  spectrogram cells and canonical `record_sha256` digests remain bit-identical.
- **Projection-on-read:** Summary and off-grid interactive callers (`summarize_cancellable`,
  worker `eval_bench` unless `include_spectrum: true`, worksheet bench cells, and
  `fart-gdext` live updates) use `capture_with_options(..., include_spectrum = false, ...)` or
  `solve_bench_scalars(...)`, deferring spectral display rendering until requested explicitly.

## Parallel batch engine (`#117`, `fart batch`, worker `eval_batch`)

- **Deterministic fan-out (`crates/fart-services/src/batch.rs`):** Evaluates verified
  4D bench settings (`sobol` / `philox`) across `1..=32` worker threads via
  `std::thread::scope`, computes accumulators and chained `batch_digest` strictly in row
  index order (`0..rows_evaluated`) so `1` vs `N` thread outputs match bit-for-bit, and keys an
  optional JSON-lines cache (`--cache`) by canonical `input_digest` for zero-cost resume.
- **Tolerance stop (`--tolerance`):** Checks normal-approximation 95% CI relative half-width
  at fixed block boundaries without breaking order determinism.

## Bounded MCP study continuation (`#119`, `study_eval`)

- **Caller-carried stateless state:** `study_eval` evaluates `1..=8` blocks of
  `64..=4096` rows and returns `{ design_digest, study_digest, carry, next_call, estimate,
  replay_command, unverified_carry_notice }`.
- **Anti-drift & honesty:** Changing `block_size` changes `design_digest`; cutting the same
  design into different block-call counts yields the exact same final `study_digest` as
  offline `fart batch`; carried state is explicitly labeled unverified until replayed via
  `replay_command`.
