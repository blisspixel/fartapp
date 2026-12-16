# Security policy

## Supported version

Security fixes are applied to the current default branch. The repository is in
early development, so no older release line is currently supported.

The project's release, semantic versioning, compatibility, deprecation,
supported-platform, and minimum-toolchain policy is published in
[docs/RELEASE_AND_COMPATIBILITY.md](docs/RELEASE_AND_COMPATIBILITY.md). Until
1.0 is tagged, `v0.9.0-rc.*` previews carry no long-term-support promise.

## Reporting a vulnerability

Use GitHub's private vulnerability reporting for this repository. Do not open a
public issue for a suspected vulnerability, exposed secret, malicious archive,
privacy leak, or unsafe content-generation path.

Include:

- The affected commit, file, command, archive, or interface.
- Reproduction steps or a clear source-to-sink trace.
- Expected and observed behavior.
- Impact and required attacker capabilities.
- Any suggested remediation or regression test.

Do not include real credentials, personal data, or harmful payloads when a safe
redacted reproducer is sufficient.

## Security boundaries

Release bundles ship the six-crate safe Rust workspace (`fart`,
`#![forbid(unsafe_code)]`) covering continuum physics, certified `.fart`
archives (`fart.archive/v1`), offline procedural audio, an htop-style terminal
lab (`fart-tui`), a thin native Godot 4 bridge (`fart-gdext`), and local MCP
`2026-07-28` / A2A `1.0` adapters. The dependency-free Go oracle (`fartapp`)
stays in the source tree and in CI as the differential check. It is not part
of the release zip.

Archive, transcript, scenario, TUF metadata, and content-pack readers treat all
imported material as untrusted. Releases preserve offline operation, explicit
atomic no-clobber filesystem writes, bounded memory/stream limits, deterministic
provenance, and zero embedded browser or local web-service architecture.

Optional MCP and A2A adapters are interoperability surfaces, not the desktop
application architecture. Local protocol services start only through an
explicit command. MCP defaults to inherited standard I/O. A2A initially binds
to loopback with a random, role-bound capability kept out of arguments, logs,
archives, and shell history.

Non-loopback service requires TLS, authentication, per-session and per-role
authorization, expiry, quotas, concurrency and size limits, cancellation, and a
separate threat review. Agent Cards, invites, task lists, artifacts, and
spectator streams are scoped to the caller. Imported agent text, lore, lyrics,
archives, resource identifiers, and terminal content are untrusted data.

No game or protocol action grants shell access, loads native code, follows an
arbitrary URL, writes an arbitrary path, or reads credentials. Push
notifications remain disabled until webhook authentication, duplicate delivery,
HTTPS validation, SSRF defenses, rate limits, and retry budgets are verified.
