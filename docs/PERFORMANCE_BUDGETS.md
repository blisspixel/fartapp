# Performance, Hardware, and Resource Budgets

F.A.R.T. Lab targets deterministic, CPU-only, offline execution on modest
hardware so every laboratory experiment, audio render, archive verification, and
benchmark run remains accessible without specialized GPUs or cloud services.

## 1. Minimum CPU-only hardware targets

| Resource | Minimum Target (1.0 CLI & 2.0 TUI) | Optional 3.0 Native Enclosure / 3D Field |
| --- | --- | --- |
| CPU | Any 64-bit x86_64 or arm64 CPU (2 cores, 1.5 GHz+) | 4 cores, 2.0 GHz+ |
| RAM | 256 MiB available process memory | 1 GiB available (3D FV / Godot scene) |
| Storage | < 50 MiB installed binaries + fixtures | < 250 MiB including Godot export & archives |
| Audio hardware | None required (deterministic offline WAV synthesis) | Optional OS audio playback device |
| Network | Zero network required for all core, TUI, audio, and radio flows | Optional explicit `fart update verify` bundle fetch |

## 2. Latency and memory budgets

| Operation | Target Budget (CPU-only) | Enforcement |
| --- | --- | --- |
| CLI startup (`fart version`, `fart help`) | < 25 ms | Zero lazy network/plugin loading |
| Ordinary `fart quick` (`ref:rp1:v1` + WAV synthesis) | < 150 ms, < 32 MiB RSS | `O(count + H)` sonification cursor and bounded buffer sizing |
| Coupled blowdown `walk refine` (1e-10 relative tolerance) | < 100 ms | Regularized Gauss-Kronrod quadrature (max 1,000,000 evals hard cap) |
| `.fart` archive verification (`fart archive verify`) | < 50 ms | Bounded 64 KiB–8 MiB input ceilings before tree allocation |
| 1D / axisymmetric Euler FV benchmark (`fart field benchmark`) | < 200 ms | Bounded grid sizes and fixed-order conservative loops |
| 3D Euler FV enclosure check (`fart field 3d`) | < 500 ms (6x6x6 default) | Explicit CFL guard and step cap |
| Optional update verification (`fart update verify`) | < 20 ms | Pure-Rust SHA-256 & TUF expiry/version checks |
| Optional procedural radio / Symphony WAV export | < 500 ms per 6 s clip | Sample-rate cap and local 4× BS.1770-5 digital ceiling limiter (not ITU-T H.872 ear-exposure assessment) |

## 3. Ranked play fairness budgets (never wall-clock timed)

Ranked challenges (`G0`–`G4`, `C-Sharp Correspondence`, and `G5` Consortium)
strictly prohibit wall-clock speed penalties so disabled players, screen-reader
users, and slow CPU-only machines compete on identical terms:

- **Attempts budget:** Bounded by explicit session `max_attempts` (never seconds).
- **Actions / branches / checkpoints:** Counted in logical session ticks only.
- **Solver work & fidelity:** Accounted by deterministic evaluation counts and
  declared tolerances, never wall-clock duration.
- **Accessibility parity:** `--screen-reader`, `--ascii`, and `--no-joke` carry
  zero score or evaluation penalties, verified in
  `crates/fart-services/tests/wave13_assurance.rs`.

## 4. Measured release worker baseline (`scripts/benchmark_worker.py`)

Measured on Windows 11 (`10.0.26300-SP0`, `AMD64`, 32 logical CPUs) against the
release `fart.exe` binary (`40` iterations of off-grid continuous `eval_bench`,
plus multiverse, De Laval normal-shock nozzle, and Hohmann orbital checks):

| Workload / Metric | Measured Baseline | Budget / Contract |
| --- | --- | --- |
| Worker cold start (warm OS cache, spawn + `ping`) | `9.36 ms` | `< 25 ms` |
| Off-grid `eval_bench` (median / p95 / max) | `21.87 ms` / `23.17 ms` / `23.82 ms` | `< 150 ms` |
| Invalid out-of-domain input rejection | `0.13 ms` | Zero silent clamping |
| Multiverse `eval_universe` (`earth-standard`) | `1.64 ms` | `< 25 ms` |
| De Laval `eval_nozzle` (`shock-inside-bell`, 33 stations + RK `Z`) | `0.78 ms` | `< 25 ms` |
| Tsiolkovsky + Hohmann `eval_mission` (`earth` LEO->GEO) | `0.18 ms` | `< 25 ms` |
| Peak process working set (RSS) | `5.77–6.43 MiB` | `< 32 MiB` |
| Cancellation, invalid-recovery & no-occurrence conformance | Verified (`true`) | Mandatory |

Reproduce on any machine with `python scripts/benchmark_worker.py <path-to-fart> 40`.
The in-process Rust `fart-gdext` library (`NativeEnclosureBridge::eval_offgrid_bench_json`,
`eval_universe_json`, `eval_nozzle_json`) shares the identical `fart-services`
solvers in pure safe Rust; live Godot C-ABI GDExtension DLL loading and `egui`
client comparisons remain tracked under [ROADMAP.md](../ROADMAP.md#live-desktop-decision).
