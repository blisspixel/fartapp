//! Native Rust repository policy, assurance metadata, and LLVM coverage
//! verification (`#92`), porting all six `internal/repoquality` checks plus
//! `rust-coverage` without external binaries or external crates.
//!
//! Zero unsafe code, bounded reads (`4 MiB` policy / `32 MiB` coverage/media),
//! symlink-escape confinement, and fail-closed seeded-defect detection.

use crate::agent_play::sha256_hex;
use crate::json::{Limits, document};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::{self, OpenOptions};
use std::io::Read;
use std::path::{Component, Path, PathBuf};

/// Policy file read ceiling (`4 MiB`), matching `internal/repoquality`.
pub const MAX_POLICY_FILE_BYTES: u64 = 4 * 1024 * 1024;
/// Coverage export and media file read ceiling (`32 MiB`).
pub const MAX_LARGE_FILE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_PLUGIN_BYTES: u64 = 65_536;
const MAX_ASSURANCE_SOURCE_FILES: usize = 512;
const MAX_ASSURANCE_SOURCE_BYTES: usize = 32 * 1024 * 1024;

/// Ordered workspace crates enforced by `check_rust_coverage`.
pub const RUST_COVERAGE_CRATES: [&str; 6] = [
    "fart-domain",
    "fart-core",
    "fart-services",
    "fart-tui",
    "fart-gdext",
    "fart-cli",
];

const ALLOWED_NPM_LICENSES: &[&str] = &[
    "(BSD-2-Clause OR MIT OR Apache-2.0)",
    "Apache-2.0",
    "BlueOak-1.0.0",
    "BSD-2-Clause",
    "BSD-3-Clause",
    "ISC",
    "MIT",
    "PSF-2.0",
    "Python-2.0",
];

const PLUGIN_SCHEMA: &str = "https://agent-plugins.org/schemas/1.0.0/plugin.schema.json";
const RECIPE_SCHEMA: &str = "fart.agent-cli-recipes/v0alpha1";
const PLUGIN_SKILL_PATH: &str = "skills/fartapp-lab/SKILL.md";
const PLUGIN_RECIPES_PATH: &str = "skills/fartapp-lab/recipes.json";
const ASSURANCE_REGISTRY_SCHEMA: &str = "fart.assurance-registry/v0alpha1";
const ASSURANCE_REGISTRY_PATH: &str = "internal/assurance/registry.json";
const ASSURANCE_GENERATED_PATH: &str = "docs/INVARIANTS.md";

/// Result of one repository policy or coverage verification pass.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PolicyCheckResult {
    /// Human-readable verification summary lines.
    pub report: String,
    /// Policy violations detected; empty iff check passed cleanly.
    pub failures: Vec<String>,
}

/// Locate the repository root by walking ancestors until `Cargo.toml` and `go.mod` / `crates/` exist.
pub fn find_repository_root(start: &Path) -> Result<PathBuf, String> {
    let abs = fs::canonicalize(start).map_err(|e| format!("cannot resolve path: {e}"))?;
    let mut cur = if abs.is_dir() {
        abs
    } else {
        abs.parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| "cannot resolve start parent".to_owned())?
    };
    loop {
        if cur.join("Cargo.toml").is_file() && cur.join("crates").is_dir() {
            return Ok(cur);
        }
        if !cur.pop() {
            return Err("working directory is not inside the fartapp repository".to_owned());
        }
    }
}

fn read_regular_bounded(path: &Path, limit: u64) -> Result<Vec<u8>, String> {
    let meta =
        fs::symlink_metadata(path).map_err(|e| format!("cannot stat '{}': {e}", path.display()))?;
    if meta.file_type().is_symlink() || !meta.is_file() {
        return Err(format!(
            "expected regular file (non-symlink): '{}'",
            path.display()
        ));
    }
    if meta.len() > limit {
        return Err(format!(
            "file exceeds {limit} byte limit: '{}'",
            path.display()
        ));
    }
    let mut opts = OpenOptions::new();
    opts.read(true);
    #[cfg(target_os = "macos")]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK (0x0004) | O_NOFOLLOW (0x0100) on Darwin
        opts.custom_flags(0x0004 | 0x0100);
    }
    #[cfg(all(target_os = "linux", any(target_arch = "x86_64", target_arch = "x86")))]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK (0x0800) | O_NOFOLLOW (0x20000) on Linux x86/x86_64
        opts.custom_flags(0x0800 | 0x20000);
    }
    #[cfg(all(target_os = "linux", any(target_arch = "aarch64", target_arch = "arm")))]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        // O_NONBLOCK (0x0800) | O_NOFOLLOW (0x10000) on Linux arm/aarch64
        opts.custom_flags(0x0800 | 0x10000);
    }
    let file = opts
        .open(path)
        .map_err(|e| format!("cannot open '{}': {e}", path.display()))?;
    let fd_meta = file
        .metadata()
        .map_err(|e| format!("cannot stat open descriptor '{}': {e}", path.display()))?;
    if !fd_meta.is_file() {
        return Err(format!(
            "opened descriptor is not a regular file: '{}'",
            path.display()
        ));
    }
    if fd_meta.len() > limit {
        return Err(format!(
            "file exceeds {limit} byte limit: '{}'",
            path.display()
        ));
    }
    let mut buf = Vec::with_capacity(fd_meta.len() as usize);
    file.take(limit + 1)
        .read_to_end(&mut buf)
        .map_err(|e| format!("cannot read '{}': {e}", path.display()))?;
    if (buf.len() as u64) > limit {
        return Err(format!(
            "file exceeds {limit} byte limit while reading: '{}'",
            path.display()
        ));
    }
    Ok(buf)
}

fn read_policy_json_value(path: &Path, limit: u64, limits: Limits) -> Result<Value, String> {
    let bytes = read_regular_bounded(path, limit)?;
    document(&bytes, limits).map_err(|d| {
        format!(
            "invalid policy JSON in '{}': {} at {}",
            path.display(),
            d.reason_code,
            d.path
        )
    })
}

fn contained_relative(root: &Path, candidate: &Path) -> Result<String, String> {
    let canon_root =
        fs::canonicalize(root).map_err(|e| format!("cannot canonicalize root: {e}"))?;
    let mut cur = candidate.to_path_buf();
    let mut missing: Vec<String> = Vec::new();
    let resolved = loop {
        if let Ok(c) = fs::canonicalize(&cur) {
            let mut out = c;
            for seg in missing.iter().rev() {
                out.push(seg);
            }
            break out;
        }
        let lstat = fs::symlink_metadata(&cur);
        if lstat.as_ref().is_ok_and(|m| m.file_type().is_symlink()) {
            return Err("dangling symlink escapes repository containment".to_owned());
        }
        if lstat.is_ok() {
            return Err("unreadable path component".to_owned());
        }
        let name = cur
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or_else(|| "path escapes repository root".to_owned())?
            .to_owned();
        missing.push(name);
        if !cur.pop() {
            return Err("path escapes repository root".to_owned());
        }
    };
    let rel = resolved
        .strip_prefix(&canon_root)
        .map_err(|_| "path escapes the repository root".to_owned())?;
    let mut parts = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(p) => parts.push(
                p.to_str()
                    .ok_or_else(|| "non-UTF-8 path component".to_owned())?,
            ),
            Component::CurDir => {}
            _ => return Err("path contains disallowed traversal component".to_owned()),
        }
    }
    Ok(parts.join("/"))
}

fn validate_repo_rel_path(rel: &str) -> Result<PathBuf, String> {
    if rel.is_empty()
        || rel == "."
        || rel.starts_with('/')
        || rel.ends_with('/')
        || rel.contains('\\')
        || rel.contains(':')
        || rel.contains('\0')
        || rel.contains("//")
    {
        return Err(format!("invalid repository-relative path: {rel:?}"));
    }
    let mut pb = PathBuf::new();
    for seg in rel.split('/') {
        if seg.is_empty() || seg == "." || seg == ".." {
            return Err(format!("invalid path segment in {rel:?}"));
        }
        pb.push(seg);
    }
    Ok(pb)
}

fn skip_walk_dir(rel_slash: &str) -> bool {
    for prefix in [
        "node_modules",
        "vendor",
        "target",
        "artifacts",
        ".git",
        ".steward/DECISIONS",
    ] {
        if rel_slash == prefix || rel_slash.starts_with(&format!("{prefix}/")) {
            return true;
        }
    }
    false
}

const MAX_WALK_DEPTH: usize = 64;
const MAX_WALK_FILES: usize = 50_000;

fn walk_files(root: &Path, dir: &Path, out: &mut Vec<(PathBuf, String)>) -> Result<(), String> {
    walk_files_bounded(root, dir, 0, out)
}

fn walk_files_bounded(
    root: &Path,
    dir: &Path,
    depth: usize,
    out: &mut Vec<(PathBuf, String)>,
) -> Result<(), String> {
    if depth > MAX_WALK_DEPTH {
        return Err(format!(
            "directory traversal exceeds depth cap ({MAX_WALK_DEPTH}) at '{}'",
            dir.display()
        ));
    }
    let entries =
        fs::read_dir(dir).map_err(|e| format!("cannot read directory '{}': {e}", dir.display()))?;
    let mut paths: Vec<PathBuf> = Vec::new();
    for entry_res in entries {
        let de = entry_res
            .map_err(|e| format!("cannot read directory entry in '{}': {e}", dir.display()))?;
        paths.push(de.path());
    }
    paths.sort();
    for path in paths {
        let rel = contained_relative(root, &path)?;
        if skip_walk_dir(&rel) {
            continue;
        }
        let meta = fs::symlink_metadata(&path)
            .map_err(|e| format!("cannot stat '{}': {e}", path.display()))?;
        if meta.file_type().is_symlink() {
            return Err(format!("disallowed symlink in tree: {rel:?}"));
        }
        if meta.is_dir() {
            walk_files_bounded(root, &path, depth + 1, out)?;
        } else if meta.is_file() {
            if out.len() >= MAX_WALK_FILES {
                return Err(format!(
                    "repository file traversal exceeds {MAX_WALK_FILES} file limit"
                ));
            }
            out.push((path, rel));
        }
    }
    Ok(())
}

/// Run all six ported repository policy checks (dependencies, links, media, plugin, assurance, workflows).
pub fn check_repository(root: &Path) -> Result<PolicyCheckResult, String> {
    let mut report = String::new();
    let mut failures = Vec::new();
    for (name, check_fn) in [
        (
            "dependencies",
            check_dependencies as fn(&Path) -> Result<PolicyCheckResult, String>,
        ),
        ("links", check_links),
        ("media", check_media),
        ("plugin", check_plugin),
        ("assurance", check_assurance),
        ("workflows", check_workflows),
    ] {
        let res = check_fn(root).map_err(|e| format!("{name}: {e}"))?;
        report.push_str(&res.report);
        failures.extend(res.failures);
    }
    Ok(PolicyCheckResult { report, failures })
}

/// Render JSON summary (`fart.repoquality-report/v1`) for CLI `--format json`.
pub fn repository_report_json(root: &Path, res: &PolicyCheckResult) -> String {
    json!({
        "schema": "fart.repoquality-report/v1",
        "root": root.display().to_string(),
        "passed": res.failures.is_empty(),
        "failure_count": res.failures.len(),
        "failures": res.failures,
        "report_lines": res.report.lines().collect::<Vec<_>>()
    })
    .to_string()
}

// ============================================================================
// 1. Dependency policy (`package-lock.json` v3 strict audit + workspace Cargo check)
// ============================================================================

fn valid_strict_sha512_integrity(val: &str) -> bool {
    let Some(b64) = val.strip_prefix("sha512-") else {
        return false;
    };
    let Some(raw) = decode_base64_strict(b64) else {
        return false;
    };
    raw.len() == 64 && encode_base64_strict(&raw) == b64
}

fn decode_base64_strict(input: &str) -> Option<Vec<u8>> {
    let bytes = input.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(4) {
        return None;
    }
    let val = |b: u8| -> Option<u8> {
        match b {
            b'A'..=b'Z' => Some(b - b'A'),
            b'a'..=b'z' => Some(b - b'a' + 26),
            b'0'..=b'9' => Some(b - b'0' + 52),
            b'+' => Some(62),
            b'/' => Some(63),
            _ => None,
        }
    };
    let mut out = Vec::with_capacity(bytes.len() / 4 * 3);
    for (ci, chunk) in bytes.as_chunks::<4>().0.iter().enumerate() {
        let is_last = (ci + 1) * 4 == bytes.len();
        let a = val(chunk[0])?;
        let b = val(chunk[1])?;
        let pad2 = chunk[2] == b'=';
        let pad3 = chunk[3] == b'=';
        if (pad2 && !pad3) || ((pad2 || pad3) && !is_last) {
            return None;
        }
        let c = if pad2 { 0 } else { val(chunk[2])? };
        let d = if pad3 { 0 } else { val(chunk[3])? };
        out.push((a << 2) | (b >> 4));
        if !pad2 {
            out.push(((b & 0x0f) << 4) | (c >> 2));
        }
        if !pad3 {
            out.push(((c & 0x03) << 6) | d);
        }
    }
    Some(out)
}

fn encode_base64_strict(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((triple >> 18) & 0x3f) as usize] as char);
        out.push(TABLE[((triple >> 12) & 0x3f) as usize] as char);
        out.push(if chunk.len() > 1 {
            TABLE[((triple >> 6) & 0x3f) as usize] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[(triple & 0x3f) as usize] as char
        } else {
            '='
        });
    }
    out
}

/// Audit `package-lock.json` licenses, dev-only isolation, scripts, SHA-512 integrity, and registry origin.
pub fn check_dependencies(root: &Path) -> Result<PolicyCheckResult, String> {
    let lock_path = root.join("package-lock.json");
    let doc = read_policy_json_value(
        &lock_path,
        MAX_POLICY_FILE_BYTES,
        Limits {
            nodes: 32_768,
            array: 4096,
            journal: 64,
        },
    )?;
    let obj = doc
        .as_object()
        .ok_or_else(|| "invalid package-lock.json root object".to_owned())?;
    let mut failures = Vec::new();
    let lock_ver = obj
        .get("lockfileVersion")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    if lock_ver != 3 {
        failures.push(format!("unsupported npm lockfile version: {lock_ver}"));
    }
    let Some(pkgs) = obj.get("packages").and_then(Value::as_object) else {
        failures.push("npm lockfile is missing packages map".to_owned());
        return Ok(PolicyCheckResult {
            report: "dependency policy check failed\n".to_owned(),
            failures,
        });
    };
    if !pkgs.contains_key("") {
        failures.push("npm lockfile is missing the root package".to_owned());
    }
    let mut package_count = 0usize;
    let mut license_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut names: Vec<&String> = pkgs.keys().collect();
    names.sort();
    for name in names {
        if name.is_empty() {
            continue;
        }
        package_count += 1;
        let Some(pkg) = pkgs.get(name).and_then(Value::as_object) else {
            failures.push(format!("invalid npm package entry: {name}"));
            continue;
        };
        let license = pkg.get("license").and_then(Value::as_str).unwrap_or("");
        if ALLOWED_NPM_LICENSES.contains(&license) {
            *license_counts.entry(license.to_owned()).or_insert(0) += 1;
        } else {
            failures.push(format!("unreviewed npm license {license}: {name}"));
        }
        if !pkg.get("dev").and_then(Value::as_bool).unwrap_or(false) {
            failures.push(format!("npm package is not development-only: {name}"));
        }
        if pkg
            .get("hasInstallScript")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            failures.push(format!("npm install script is not permitted: {name}"));
        }
        let integrity = pkg.get("integrity").and_then(Value::as_str).unwrap_or("");
        if !valid_strict_sha512_integrity(integrity) {
            failures.push(format!("missing or invalid npm integrity: {name}"));
        }
        let resolved = pkg.get("resolved").and_then(Value::as_str).unwrap_or("");
        if !resolved.starts_with("https://registry.npmjs.org/") {
            failures.push(format!("unexpected npm source: {name}"));
        }
    }
    // Check go.mod if present (verify no forbidden external requires in Go-free mode without invoking `go`).
    let go_mod_path = root.join("go.mod");
    if go_mod_path.is_file() {
        let go_mod = read_regular_bounded(&go_mod_path, MAX_POLICY_FILE_BYTES)?;
        let go_mod_str =
            std::str::from_utf8(&go_mod).map_err(|_| "go.mod is not valid UTF-8".to_owned())?;
        for raw_line in go_mod_str.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            let directive = line
                .split(|c: char| c.is_whitespace() || c == '(')
                .next()
                .unwrap_or("");
            if matches!(directive, "require" | "replace" | "tool") {
                failures.push(format!(
                    "external Go directive disallowed without manifest: {line}"
                ));
            }
        }
    }
    let summary: Vec<String> = license_counts
        .into_iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    let report = format!(
        "dependency policy verified: {package_count} npm development packages ({}); Go-free check passed\n",
        summary.join(", ")
    );
    Ok(PolicyCheckResult { report, failures })
}

// ============================================================================
// 2. Local Markdown Links & GFM Heading Anchors
// ============================================================================

fn strip_code_fences(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let mut fence_char: Option<char> = None;
    let mut fence_len = 0usize;
    for raw in content.lines() {
        let line = raw.trim_end_matches('\r');
        let trimmed = line.trim_start_matches([' ', '\t']);
        if let Some(fc) = fence_char {
            let count = trimmed.chars().take_while(|&c| c == fc).count();
            if count >= fence_len && trimmed[fc.len_utf8() * count..].trim().is_empty() {
                fence_char = None;
                fence_len = 0;
            }
        } else {
            let first = trimmed.chars().next();
            if matches!(first, Some('`' | '~')) {
                let fc = first.unwrap();
                let count = trimmed.chars().take_while(|&c| c == fc).count();
                let rest = &trimmed[fc.len_utf8() * count..];
                if count >= 3 && (fc == '~' || !rest.contains('`')) {
                    fence_char = Some(fc);
                    fence_len = count;
                    continue;
                }
            }
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn strip_inline_code_spans(content: &str) -> String {
    let mut out = String::with_capacity(content.len());
    let bytes = content.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        if bytes[i] == b'`' {
            let mut ticks = 0usize;
            while i + ticks < bytes.len() && bytes[i + ticks] == b'`' {
                ticks += 1;
            }
            let start = i + ticks;
            let mut j = start;
            let mut closed = None;
            while j + ticks <= bytes.len() {
                if bytes[j..].iter().take_while(|&&b| b == b'`').count() == ticks
                    && (j + ticks == bytes.len() || bytes[j + ticks] != b'`')
                {
                    closed = Some(j + ticks);
                    break;
                }
                if bytes[j] == b'`' {
                    while j < bytes.len() && bytes[j] == b'`' {
                        j += 1;
                    }
                } else {
                    j += 1;
                }
            }
            if let Some(end) = closed {
                i = end;
                continue;
            }
            out.push_str(&content[i..i + ticks]);
            i += ticks;
        } else {
            let ch = content[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn strip_inline_markdown_links(heading: &str) -> String {
    let mut out = String::with_capacity(heading.len());
    let mut i = 0usize;
    let b = heading.as_bytes();
    while i < b.len() {
        if b[i] == b'['
            && let Some(close_br) = heading[i + 1..].find(']')
        {
            let text_end = i + 1 + close_br;
            if heading[text_end + 1..].starts_with('(')
                && let Some(close_par) = heading[text_end + 2..].find(')')
            {
                out.push_str(&heading[i + 1..text_end]);
                i = text_end + 2 + close_par + 1;
                continue;
            }
        }
        let ch = heading[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn gfm_heading_slug(raw_heading: &str) -> String {
    let cleaned = strip_inline_markdown_links(raw_heading);
    let mut slug = String::new();
    for ch in cleaned.to_lowercase().chars() {
        if ch.is_alphanumeric() || ch == '-' || ch == '_' {
            slug.push(ch);
        } else if ch == ' ' {
            slug.push('-');
        }
    }
    slug
}

fn collect_markdown_anchors(content: &str) -> BTreeSet<String> {
    let mut anchors = BTreeSet::new();
    let mut counts: HashMap<String, usize> = HashMap::new();
    let stripped = strip_code_fences(content);
    for line in stripped.lines() {
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        if !(1..=6).contains(&hashes) {
            continue;
        }
        let rest = &line[hashes..];
        if !rest.starts_with([' ', '\t']) {
            continue;
        }
        let heading = rest.trim_matches([' ', '\t', '#']);
        if heading.is_empty() {
            continue;
        }
        let base = gfm_heading_slug(heading);
        if base.is_empty() {
            continue;
        }
        let n = *counts.get(&base).unwrap_or(&0);
        counts.insert(base.clone(), n + 1);
        let slug = if n > 0 { format!("{base}-{n}") } else { base };
        anchors.insert(slug);
    }
    anchors
}

fn extract_markdown_link_targets(scannable: &str) -> Vec<String> {
    let mut targets = Vec::new();
    let mut i = 0usize;
    let b = scannable.as_bytes();
    while i < b.len() {
        if b[i] == b'[' {
            let mut j = i + 1;
            let mut escaped = false;
            while j < b.len() {
                if escaped {
                    escaped = false;
                } else if b[j] == b'\\' {
                    escaped = true;
                } else if b[j] == b']' {
                    break;
                }
                j += 1;
            }
            if j + 1 < b.len() && b[j] == b']' && b[j + 1] == b'(' {
                let mut k = j + 2;
                if k < b.len() && b[k] == b'<' {
                    if let Some(rel_end) = scannable[k + 1..].find('>') {
                        targets.push(scannable[k + 1..k + 1 + rel_end].to_owned());
                        i = k + 1 + rel_end + 1;
                        continue;
                    }
                } else {
                    while k < b.len() && b[k] != b')' && !b[k].is_ascii_whitespace() {
                        k += 1;
                    }
                    if k > j + 2 {
                        targets.push(scannable[j + 2..k].to_owned());
                        i = k;
                        continue;
                    }
                }
            }
        }
        let ch = scannable[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    targets
}

fn url_percent_decode(s: &str) -> Result<String, ()> {
    let mut out = Vec::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        if b[i] == b'%' {
            if i + 2 >= b.len() {
                return Err(());
            }
            let hex_s = std::str::from_utf8(&b[i + 1..i + 3]).map_err(|_| ())?;
            let byte = u8::from_str_radix(hex_s, 16).map_err(|_| ())?;
            out.push(byte);
            i += 3;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    String::from_utf8(out).map_err(|_| ())
}

/// Verify all local Markdown file links and same-file / cross-file heading anchors.
pub fn check_links(root: &Path) -> Result<PolicyCheckResult, String> {
    let mut all_files = Vec::new();
    walk_files(root, root, &mut all_files)?;
    let mut md_files: Vec<(PathBuf, String)> = all_files
        .into_iter()
        .filter(|(p, _)| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("md"))
        })
        .collect();
    md_files.sort_by(|a, b| a.1.cmp(&b.1));

    let mut anchor_cache: HashMap<PathBuf, BTreeSet<String>> = HashMap::new();
    let mut failures = Vec::new();
    let mut checked_links = 0usize;
    let file_count = md_files.len();

    for (path, rel) in &md_files {
        let data = read_regular_bounded(path, MAX_POLICY_FILE_BYTES)?;
        let content = String::from_utf8_lossy(&data).into_owned();
        anchor_cache
            .entry(path.clone())
            .or_insert_with(|| collect_markdown_anchors(&content));
        let scannable = strip_inline_code_spans(&strip_code_fences(&content));
        for target in extract_markdown_link_targets(&scannable) {
            let lower = target.to_ascii_lowercase();
            if lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("mailto:")
            {
                continue;
            }
            let (raw_path, fragment) = match target.split_once('#') {
                Some((p, f)) => (p, Some(f)),
                None => (target.as_str(), None),
            };
            let path_part = raw_path.split_once('?').map_or(raw_path, |(p, _)| p);
            if path_part.trim().is_empty() {
                if let Some(frag) = fragment
                    && !frag.is_empty()
                {
                    checked_links += 1;
                    let Ok(dec) = url_percent_decode(frag) else {
                        failures.push(format!("invalid anchor in {rel:?}: {target:?}"));
                        continue;
                    };
                    if !anchor_cache[path].contains(&dec.to_lowercase()) {
                        failures.push(format!("missing local anchor: {rel:?} -> {target:?}"));
                    }
                }
                continue;
            }
            let Ok(decoded) = url_percent_decode(path_part) else {
                failures.push(format!("invalid local link in {rel:?}: {target:?}"));
                continue;
            };
            if decoded.starts_with('/')
                || decoded.contains('\\')
                || decoded.contains(':')
                || decoded.contains('\0')
            {
                failures.push(format!("invalid local link in {rel:?}: {target:?}"));
                continue;
            }
            let parent = path.parent().unwrap_or(root);
            let mut candidate = parent.to_path_buf();
            for comp in decoded.split('/') {
                if comp == "." || comp.is_empty() {
                    continue;
                }
                candidate.push(comp);
            }
            checked_links += 1;
            if contained_relative(root, &candidate).is_err() {
                failures.push(format!(
                    "local link escapes repository: {rel:?} -> {target:?}"
                ));
                continue;
            }
            let Ok(meta) = fs::symlink_metadata(&candidate) else {
                failures.push(format!("missing local link: {rel:?} -> {target:?}"));
                continue;
            };
            if meta.file_type().is_symlink() {
                failures.push(format!("symlink target disallowed: {rel:?} -> {target:?}"));
                continue;
            }
            if let Some(frag) = fragment
                && !frag.is_empty()
                && meta.is_file()
                && candidate
                    .extension()
                    .and_then(|e| e.to_str())
                    .is_some_and(|e| e.eq_ignore_ascii_case("md"))
            {
                let Ok(dec_frag) = url_percent_decode(frag) else {
                    failures.push(format!("invalid anchor in {rel:?}: {target:?}"));
                    continue;
                };
                let canon_cand = fs::canonicalize(&candidate).unwrap_or(candidate);
                if !anchor_cache.contains_key(&canon_cand) {
                    let raw = read_regular_bounded(&canon_cand, MAX_POLICY_FILE_BYTES)?;
                    let txt = String::from_utf8_lossy(&raw);
                    anchor_cache.insert(canon_cand.clone(), collect_markdown_anchors(&txt));
                }
                if !anchor_cache[&canon_cand].contains(&dec_frag.to_lowercase()) {
                    failures.push(format!("missing cross-file anchor: {rel:?} -> {target:?}"));
                }
            }
        }
    }

    Ok(PolicyCheckResult {
        report: format!(
            "local Markdown links verified: {checked_links} links in {file_count} files\n"
        ),
        failures,
    })
}

// ============================================================================
// 3. Media Manifest & Pure-Rust Image Dimension Verification
// ============================================================================

fn read_image_dimensions(path: &Path) -> Result<(i64, i64), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let data = read_regular_bounded(path, MAX_LARGE_FILE_BYTES)?;
    match ext.as_str() {
        "png" => {
            if data.len() < 24 || &data[..8] != b"\x89PNG\r\n\x1a\n" || &data[12..16] != b"IHDR" {
                return Err(format!("invalid PNG header {}", path.display()));
            }
            let w = u32::from_be_bytes([data[16], data[17], data[18], data[19]]) as i64;
            let h = u32::from_be_bytes([data[20], data[21], data[22], data[23]]) as i64;
            if w <= 0 || h <= 0 {
                return Err(format!("invalid PNG dimensions {}", path.display()));
            }
            Ok((w, h))
        }
        "svg" => {
            let txt = std::str::from_utf8(&data)
                .map_err(|_| format!("invalid UTF-8 SVG document {}", path.display()))?;
            let svg_start = txt
                .find("<svg")
                .ok_or_else(|| format!("missing <svg> root in {}", path.display()))?;
            let tag_end = txt[svg_start..]
                .find('>')
                .ok_or_else(|| format!("unterminated <svg> tag in {}", path.display()))?;
            let tag = &txt[svg_start..svg_start + tag_end + 1];
            let parse_attr = |attr: &str| -> Option<i64> {
                let needle = format!("{attr}=\"");
                let pos = tag.find(&needle)? + needle.len();
                let end = tag[pos..].find('"')?;
                tag[pos..pos + end].parse::<i64>().ok()
            };
            let w = parse_attr("width")
                .ok_or_else(|| format!("SVG has no integer width: {}", path.display()))?;
            let h = parse_attr("height")
                .ok_or_else(|| format!("SVG has no integer height: {}", path.display()))?;
            if w <= 0 || h <= 0 {
                return Err(format!(
                    "SVG has non-positive dimensions: {}",
                    path.display()
                ));
            }
            Ok((w, h))
        }
        "webp" => {
            if data.len() < 20 || &data[0..4] != b"RIFF" || &data[8..12] != b"WEBP" {
                return Err(format!("invalid WebP header: {}", path.display()));
            }
            let file_size = u32::from_le_bytes([data[4], data[5], data[6], data[7]]) as usize + 8;
            let chunk_size = u32::from_le_bytes([data[16], data[17], data[18], data[19]]) as usize;
            if file_size != data.len()
                || !file_size.is_multiple_of(2)
                || chunk_size + (chunk_size % 2) > file_size - 20
            {
                return Err(format!("invalid WebP container size: {}", path.display()));
            }
            match &data[12..16] {
                b"VP8X" => {
                    if data.len() < 30 || chunk_size != 10 {
                        return Err(format!("invalid extended WebP header: {}", path.display()));
                    }
                    let w = 1
                        + (data[24] as i64 | ((data[25] as i64) << 8) | ((data[26] as i64) << 16));
                    let h = 1
                        + (data[27] as i64 | ((data[28] as i64) << 8) | ((data[29] as i64) << 16));
                    Ok((w, h))
                }
                b"VP8 " => {
                    if data.len() < 30
                        || chunk_size < 10
                        || (data[20] & 1) != 0
                        || data[23] != 0x9d
                        || data[24] != 0x01
                        || data[25] != 0x2a
                    {
                        return Err(format!("invalid lossy WebP header: {}", path.display()));
                    }
                    let w = (u16::from_le_bytes([data[26], data[27]]) & 0x3fff) as i64;
                    let h = (u16::from_le_bytes([data[28], data[29]]) & 0x3fff) as i64;
                    if w <= 0 || h <= 0 {
                        return Err(format!("invalid lossy WebP dimensions: {}", path.display()));
                    }
                    Ok((w, h))
                }
                b"VP8L" => {
                    if data.len() < 25
                        || chunk_size < 5
                        || data[20] != 0x2f
                        || (data[24] & 0xe0) != 0
                    {
                        return Err(format!("invalid lossless WebP header: {}", path.display()));
                    }
                    let w = 1 + (data[21] as i64) + (((data[22] & 0x3f) as i64) << 8);
                    let h = 1
                        + (((data[22] & 0xc0) >> 6) as i64)
                        + ((data[23] as i64) << 2)
                        + (((data[24] & 0x0f) as i64) << 10);
                    Ok((w, h))
                }
                _ => Err(format!("unsupported WebP chunk: {}", path.display())),
            }
        }
        _ => Err(format!("unsupported media extension: {}", path.display())),
    }
}

fn is_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

/// Verify `docs/media/manifest.json` bytes, SHA-256, dimensions, provenance, references, and orphan absence.
pub fn check_media(root: &Path) -> Result<PolicyCheckResult, String> {
    let media_root = root.join("docs").join("media");
    let brand_root = root.join("brand").join("source");
    let manifest_path = media_root.join("manifest.json");
    contained_relative(root, &manifest_path)?;
    let doc = read_policy_json_value(
        &manifest_path,
        MAX_POLICY_FILE_BYTES,
        Limits {
            nodes: 16_384,
            array: 4096,
            journal: 64,
        },
    )?;
    let obj = doc
        .as_object()
        .ok_or_else(|| "invalid media manifest root".to_owned())?;
    let mut failures = Vec::new();
    let sv = obj
        .get("schemaVersion")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    if sv != 2 {
        failures.push(format!("unsupported media manifest schema: {sv}"));
    }
    let Some(assets) = obj.get("assets").and_then(Value::as_array) else {
        failures.push("media manifest is missing an assets array".to_owned());
        return Ok(PolicyCheckResult {
            report: "media manifest failed\n".to_owned(),
            failures,
        });
    };
    let mut registered = BTreeSet::new();
    for entry in assets {
        let Some(asset) = entry.as_object() else {
            failures.push("invalid media asset object".to_owned());
            continue;
        };
        let norm = asset.get("path").and_then(Value::as_str).unwrap_or("");
        let Ok(rel_pb) = validate_repo_rel_path(norm) else {
            failures.push(format!("invalid asset path: {norm}"));
            continue;
        };
        if !registered.insert(norm.to_owned()) {
            failures.push(format!("duplicate media manifest path: {norm}"));
            continue;
        }
        let absolute = root.join(rel_pb);
        if contained_relative(root, &absolute).is_err() {
            failures.push(format!("asset path escapes repository: {norm}"));
            continue;
        }
        if contained_relative(&media_root, &absolute).is_err()
            && contained_relative(&brand_root, &absolute).is_err()
        {
            failures.push(format!("asset path escapes approved roots: {norm}"));
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&absolute) else {
            failures.push(format!("missing media file: {norm}"));
            continue;
        };
        if meta.file_type().is_symlink() || !meta.is_file() {
            failures.push(format!("missing media file: {norm}"));
            continue;
        }
        let expected_bytes = asset.get("bytes").and_then(Value::as_u64).unwrap_or(0);
        let max_bytes = asset.get("maxBytes").and_then(Value::as_u64).unwrap_or(0);
        let width = asset.get("width").and_then(Value::as_i64).unwrap_or(0);
        let height = asset.get("height").and_then(Value::as_i64).unwrap_or(0);
        if meta.len() != expected_bytes {
            failures.push(format!(
                "byte count drift for {norm}: expected {expected_bytes}, got {}",
                meta.len()
            ));
        }
        if meta.len() > max_bytes {
            failures.push(format!(
                "byte budget exceeded for {norm}: {} > {max_bytes}",
                meta.len()
            ));
        }
        if width <= 0 || height <= 0 || expected_bytes == 0 || max_bytes == 0 {
            failures.push(format!(
                "media dimensions and byte budgets must be positive: {norm}"
            ));
        }
        match read_image_dimensions(&absolute) {
            Err(e) => failures.push(e),
            Ok((w, h)) => {
                if w != width || h != height {
                    failures.push(format!(
                        "dimension drift for {norm}: expected {width}x{height}, got {w}x{h}"
                    ));
                }
            }
        }
        let bytes = read_regular_bounded(&absolute, MAX_LARGE_FILE_BYTES)?;
        let digest = sha256_hex(&bytes);
        let want_sha = asset.get("sha256").and_then(Value::as_str).unwrap_or("");
        if !digest.eq_ignore_ascii_case(want_sha) {
            failures.push(format!("SHA-256 drift for {norm}"));
        }
        if !is_hex64(want_sha) {
            failures.push(format!("invalid SHA-256 format for {norm}"));
        }
        let alt = asset.get("alt").and_then(Value::as_str).unwrap_or("");
        if alt.trim().is_empty() {
            failures.push(format!("missing alt text for {norm}"));
        }
        let status = asset.get("status").and_then(Value::as_str).unwrap_or("");
        if status != "current" && status != "planned" {
            failures.push(format!("invalid status for {norm}: {status}"));
        }
        for field in [
            "origin",
            "license",
            "rightsStatus",
            "rightsBasis",
            "rightsReviewedAt",
            "reviewerRole",
        ] {
            let v = asset.get(field).and_then(Value::as_str).unwrap_or("");
            if v.trim().is_empty() {
                failures.push(format!("missing {field} for {norm}"));
            }
        }
        if asset
            .get("rightsStatus")
            .and_then(Value::as_str)
            .unwrap_or("")
            != "approved-for-public-repository"
        {
            failures.push(format!(
                "asset is not approved for public repository: {norm}"
            ));
        }
        if !asset.get("replacementHistory").is_some_and(Value::is_array) {
            failures.push(format!("missing replacementHistory for {norm}"));
        }
        let origin = asset.get("origin").and_then(Value::as_str).unwrap_or("");
        if origin == "project-generated-concept" {
            let Some(prov) = asset.get("provenance").and_then(Value::as_object) else {
                failures.push(format!("missing provenance for {norm}"));
                continue;
            };
            for pf in [
                "generator",
                "model",
                "generatedAt",
                "sanitizedPrompt",
                "sourceAssetSha256",
                "postProcessing",
            ] {
                if prov
                    .get(pf)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .is_empty()
                {
                    failures.push(format!("missing provenance.{pf} for {norm}"));
                }
            }
            if !is_hex64(
                prov.get("sourceAssetSha256")
                    .and_then(Value::as_str)
                    .unwrap_or(""),
            ) {
                failures.push(format!("invalid provenance source hash for {norm}"));
            }
            if let Some(inputs) = prov.get("inputAssets").and_then(Value::as_array) {
                for inp in inputs {
                    let Some(io) = inp.as_object() else { continue };
                    if !is_hex64(io.get("sha256").and_then(Value::as_str).unwrap_or("")) {
                        failures.push(format!("invalid provenance input hash for {norm}"));
                    }
                    if io
                        .get("role")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .is_empty()
                    {
                        failures.push(format!("missing provenance input role for {norm}"));
                    }
                    if io
                        .get("repositoryPathAtGeneration")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .trim()
                        .is_empty()
                    {
                        failures.push(format!("missing provenance input identity for {norm}"));
                    }
                }
            } else {
                failures.push(format!("missing provenance.inputAssets for {norm}"));
            }
        } else if asset
            .get("sourceRevision")
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .is_empty()
        {
            failures.push(format!("missing sourceRevision for {norm}"));
        }
        if let Some(refs) = asset.get("referencedBy").and_then(Value::as_array) {
            for r in refs {
                let rstr = r.as_str().unwrap_or("");
                let Ok(r_pb) = validate_repo_rel_path(rstr) else {
                    failures.push(format!("invalid reference path {rstr} for {norm}"));
                    continue;
                };
                let rp = root.join(r_pb);
                if contained_relative(root, &rp).is_err() {
                    failures.push(format!("reference escapes repository: {rstr} for {norm}"));
                    continue;
                }
                match read_regular_bounded(&rp, MAX_POLICY_FILE_BYTES) {
                    Err(_) => failures.push(format!("missing reference file {rstr} for {norm}")),
                    Ok(txt_bytes) => {
                        if !String::from_utf8_lossy(&txt_bytes).contains(norm) {
                            failures.push(format!("{rstr} does not reference {norm}"));
                        }
                    }
                }
            }
        }
    }

    for asset_root in [&media_root, &brand_root] {
        if !asset_root.exists() {
            continue;
        }
        let mut files = Vec::new();
        walk_files(root, asset_root, &mut files)?;
        for (p, rel) in files {
            let fname = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if fname == "README.md" || fname == "manifest.json" {
                continue;
            }
            if !registered.contains(&rel) {
                failures.push(format!("orphan media file: {rel}"));
            }
        }
    }

    Ok(PolicyCheckResult {
        report: format!("media manifest verified: {} assets\n", registered.len()),
        failures,
    })
}

// ============================================================================
// 4. GitHub Actions SHA Pin Verification
// ============================================================================

fn strip_yaml_comment(line: &str) -> &str {
    let bytes = line.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'#' && (i == 0 || bytes[i - 1] == b' ' || bytes[i - 1] == b'\t') {
            return &line[..i];
        }
    }
    line
}

fn extract_yaml_uses_refs(line: &str) -> (Vec<String>, bool) {
    let mut out = Vec::new();
    let mut pending = false;
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return (out, pending);
    }
    let mut rest = trimmed;
    while !rest.is_empty() {
        let idx = rest.find("uses");
        let Some(pos) = idx else { break };
        let before = &rest[..pos];
        let valid_prefix =
            before.is_empty() || before.ends_with([' ', '\t', '-', '{', '[', ',', '"', '\'']);
        let after = &rest[pos + 4..];
        let after_q = after
            .strip_prefix('"')
            .or_else(|| after.strip_prefix('\''))
            .unwrap_or(after);
        let after_ws = after_q.trim_start_matches([' ', '\t']);
        if valid_prefix && let Some(after_colon) = after_ws.strip_prefix(':') {
            let mut rhs = after_colon.trim_start_matches([' ', '\t']);
            if rhs.starts_with('&') {
                rhs = rhs
                    .split_once([' ', '\t'])
                    .map_or("", |(_, tail)| tail)
                    .trim_start_matches([' ', '\t']);
            }
            if rhs.is_empty() || rhs.starts_with(['|', '>']) {
                pending = true;
                rest = "";
                continue;
            }
            let tok_end = rhs
                .find(|c: char| c.is_whitespace() || matches!(c, '}' | ']' | ',' | '#'))
                .unwrap_or(rhs.len());
            let tok = rhs[..tok_end].trim_matches(|c| c == '"' || c == '\'');
            if !tok.is_empty() {
                out.push(tok.to_owned());
            } else {
                pending = true;
            }
            rest = &rhs[tok_end..];
        } else {
            rest = after;
        }
    }
    (out, pending)
}

/// Verify all workflow/action references under `.github/workflows` and `.github/actions` are SHA pinned.
pub fn check_workflows(root: &Path) -> Result<PolicyCheckResult, String> {
    let mut files = Vec::new();
    for sub in [
        root.join(".github").join("workflows"),
        root.join(".github").join("actions"),
    ] {
        if !sub.exists() {
            continue;
        }
        let mut found = Vec::new();
        walk_files(root, &sub, &mut found)?;
        for (p, rel) in found {
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("yml") || e.eq_ignore_ascii_case("yaml"))
            {
                files.push((p, rel));
            }
        }
    }
    files.sort_by(|a, b| a.1.cmp(&b.1));
    let mut failures = Vec::new();
    let mut checked_pins = 0usize;
    for (full, rel) in &files {
        let data = read_regular_bounded(full, MAX_POLICY_FILE_BYTES)?;
        let text =
            std::str::from_utf8(&data).map_err(|_| format!("workflow {rel} is not valid UTF-8"))?;
        let mut pending_uses_indent: Option<usize> = None;
        for raw in text.lines() {
            let clean_raw = raw.trim_end_matches('\r');
            let code = strip_yaml_comment(clean_raw);
            let mut line_refs = Vec::new();
            if let Some(parent_ind) = pending_uses_indent {
                if !code.trim().is_empty() {
                    let cur_ind = code
                        .bytes()
                        .take_while(|&b| b == b' ' || b == b'\t')
                        .count();
                    pending_uses_indent = None;
                    if cur_ind > parent_ind {
                        let tok = code
                            .trim()
                            .trim_matches(|c| c == '"' || c == '\'')
                            .trim_end_matches([',', '}', ']']);
                        if tok.is_empty() {
                            failures.push(format!("empty multi-line uses: value in {rel:?}"));
                        } else {
                            line_refs.push(tok.to_owned());
                        }
                    } else {
                        failures.push(format!("missing value for uses: in {rel:?}"));
                        let (refs, pend) = extract_yaml_uses_refs(code);
                        line_refs.extend(refs);
                        if pend {
                            pending_uses_indent = Some(cur_ind);
                        }
                    }
                }
            } else {
                let (refs, pend) = extract_yaml_uses_refs(code);
                line_refs.extend(refs);
                if pend {
                    pending_uses_indent = Some(
                        code.find("uses")
                            .unwrap_or_else(|| code.bytes().take_while(|&b| b == b' ').count()),
                    );
                }
            }
            for rf in line_refs {
                if rf.starts_with("./") {
                    continue;
                }
                checked_pins += 1;
                if rf.starts_with("docker://") {
                    let ok = rf.rsplit_once("@sha256:").is_some_and(|(_, hex)| {
                        is_hex64(hex) && hex.bytes().all(|b| !b.is_ascii_uppercase())
                    });
                    if !ok {
                        failures.push(format!(
                            "unpinned docker action in {rel:?}: {rf:?} (expected @sha256:<64-hex>)"
                        ));
                    }
                    continue;
                }
                let ok = rf.split_once('@').is_some_and(|(_, ver)| {
                    ver.len() == 40 && ver.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                });
                if !ok {
                    failures.push(format!(
                        "unpinned workflow action in {rel:?}: {rf:?} (expected 40-hex commit SHA)"
                    ));
                }
            }
        }
        if pending_uses_indent.is_some() {
            failures.push(format!("trailing empty uses: directive in {rel:?}"));
        }
    }
    Ok(PolicyCheckResult {
        report: format!(
            "workflow action pins verified: {checked_pins} pins in {} files\n",
            files.len()
        ),
        failures,
    })
}

// ============================================================================
// 5. Portable Agent Plugin Verification
// ============================================================================

fn valid_plugin_name(name: &str, allow_periods: bool) -> bool {
    if name.is_empty() || name.len() > 64 || name.contains("--") || name.contains("..") {
        return false;
    }
    for (idx, ch) in name.char_indices() {
        if matches!(ch, 'a'..='z' | '0'..='9') {
            continue;
        }
        let end_char = idx + ch.len_utf8() == name.len();
        if idx == 0 || end_char || (ch != '-' && (!allow_periods || ch != '.')) {
            return false;
        }
    }
    true
}

fn read_plugin_json(root: &Path, rel: &str) -> Result<Value, String> {
    let pb = validate_repo_rel_path(rel)?;
    let full = root.join(pb);
    contained_relative(root, &full)?;
    let bytes = read_regular_bounded(&full, MAX_PLUGIN_BYTES)?;
    std::str::from_utf8(&bytes).map_err(|_| format!("{rel}: invalid UTF-8"))?;
    document(
        &bytes,
        Limits {
            nodes: 4096,
            array: 256,
            journal: 16,
        },
    )
    .map_err(|d| format!("{rel}: invalid JSON: {} at {}", d.reason_code, d.path))
}

/// Verify Agent Plugins 1.0.0 manifest, bounded SKILL.md frontmatter, and CLI recipes.
pub fn check_plugin(root: &Path) -> Result<PolicyCheckResult, String> {
    let manifest_val = read_plugin_json(root, "plugin.json")?;
    let mobj = manifest_val
        .as_object()
        .ok_or_else(|| "plugin.json: root must be object".to_owned())?;
    for k in mobj.keys() {
        if !matches!(
            k.as_str(),
            "$schema" | "name" | "version" | "description" | "repository" | "license"
        ) {
            return Err(format!("plugin.json: unknown field {k:?}"));
        }
    }
    let schema = mobj.get("$schema").and_then(Value::as_str).unwrap_or("");
    let name = mobj.get("name").and_then(Value::as_str).unwrap_or("");
    let version = mobj.get("version").and_then(Value::as_str).unwrap_or("");
    let desc = mobj
        .get("description")
        .and_then(Value::as_str)
        .unwrap_or("");
    let repo = mobj.get("repository").and_then(Value::as_str).unwrap_or("");
    let lic = mobj.get("license").and_then(Value::as_str).unwrap_or("");
    if schema != PLUGIN_SCHEMA || !valid_plugin_name(name, true) {
        return Err("plugin.json: invalid Agent Plugins 1.0.0 schema or name".to_owned());
    }
    if name != "fartapp"
        || version.trim().is_empty()
        || desc.trim().is_empty()
        || repo != "https://github.com/blisspixel/fartapp"
        || lic != "Apache-2.0"
    {
        return Err("plugin.json: incomplete or incorrect project metadata".to_owned());
    }
    if fs::symlink_metadata(root.join("mcp.json")).is_ok() {
        return Err("skill-only package must not contain mcp.json".to_owned());
    }
    let skills_dir = root.join("skills");
    contained_relative(root, &skills_dir)?;
    let skill_entries: Vec<String> = fs::read_dir(&skills_dir)
        .map_err(|e| format!("cannot read skills/: {e}"))?
        .filter_map(|e| e.ok().and_then(|de| de.file_name().into_string().ok()))
        .collect();
    if skill_entries != ["fartapp-lab"] {
        return Err("skill-only package requires exactly skills/fartapp-lab".to_owned());
    }
    let skill_full = root.join(validate_repo_rel_path(PLUGIN_SKILL_PATH)?);
    contained_relative(root, &skill_full)?;
    let skill_bytes = read_regular_bounded(&skill_full, MAX_PLUGIN_BYTES)?;
    let skill_txt = std::str::from_utf8(&skill_bytes)
        .map_err(|_| format!("{PLUGIN_SKILL_PATH}: invalid UTF-8"))?
        .replace("\r\n", "\n");
    let Some(rest) = skill_txt.strip_prefix("---\n") else {
        return Err(format!("{PLUGIN_SKILL_PATH}: missing YAML frontmatter"));
    };
    let Some((meta_blk, body)) = rest.split_once("\n---\n") else {
        return Err(format!("{PLUGIN_SKILL_PATH}: missing frontmatter boundary"));
    };
    if body.trim().is_empty() {
        return Err(format!("{PLUGIN_SKILL_PATH}: empty skill body"));
    }
    let mut meta_fields: HashMap<String, String> = HashMap::new();
    for line in meta_blk.lines() {
        let Some((k, raw_v)) = line.split_once(": ") else {
            return Err(format!("{PLUGIN_SKILL_PATH}: malformed frontmatter line"));
        };
        let limit = match k {
            "name" => 64usize,
            "description" => 1024usize,
            _ => {
                return Err(format!(
                    "{PLUGIN_SKILL_PATH}: unknown frontmatter field {k}"
                ));
            }
        };
        let parsed: String = serde_json::from_str(raw_v).map_err(|_| {
            format!("{PLUGIN_SKILL_PATH}: frontmatter {k} must be JSON-quoted string")
        })?;
        if parsed.trim().is_empty() || parsed.chars().count() > limit {
            return Err(format!(
                "{PLUGIN_SKILL_PATH}: bounded non-empty {k} required"
            ));
        }
        if meta_fields.insert(k.to_owned(), parsed).is_some() {
            return Err(format!("{PLUGIN_SKILL_PATH}: duplicate frontmatter {k}"));
        }
    }
    if meta_fields.get("name").map(String::as_str) != Some("fartapp-lab")
        || !meta_fields.contains_key("description")
    {
        return Err(format!("{PLUGIN_SKILL_PATH}: missing required metadata"));
    }

    let rec_val = read_plugin_json(root, PLUGIN_RECIPES_PATH)?;
    let robj = rec_val
        .as_object()
        .ok_or_else(|| "recipes root must be object".to_owned())?;
    if robj.get("schema").and_then(Value::as_str) != Some(RECIPE_SCHEMA)
        || robj.get("working_directory").and_then(Value::as_str) != Some("plugin-root")
    {
        return Err("invalid CLI recipe schema or working_directory".to_owned());
    }
    let recipes = robj
        .get("recipes")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty() && a.len() <= 32)
        .ok_or_else(|| "invalid CLI recipe array".to_owned())?;
    let mut seen_ids = BTreeSet::new();
    for r in recipes {
        let rmap = r
            .as_object()
            .ok_or_else(|| "recipe entry must be object".to_owned())?;
        for k in rmap.keys() {
            if !matches!(k.as_str(), "id" | "args" | "input_argument" | "expect") {
                return Err(format!("unknown recipe field {k}"));
            }
        }
        let id = rmap.get("id").and_then(Value::as_str).unwrap_or("");
        if !valid_plugin_name(id, false) || !seen_ids.insert(id.to_owned()) {
            return Err(format!("invalid or duplicate recipe id: {id:?}"));
        }
        let args: Vec<&str> = rmap
            .get("args")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("recipe {id}: missing args"))?
            .iter()
            .map(|v| {
                v.as_str()
                    .ok_or_else(|| format!("recipe {id}: arg not string"))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if args.len() < 4
            || args.len() > 9
            || args[args.len() - 2] != "--format"
            || args[args.len() - 1] != "json"
        {
            return Err(format!(
                "recipe {id}: expected args ending in --format json"
            ));
        }
        let op = format!("{} {}", args[0], args[1]);
        let needs_input = !matches!(
            op.as_str(),
            "law list" | "law inspect" | "assurance inspect"
        );
        let valid_op = !needs_input
            || matches!(
                op.as_str(),
                "scenario validate"
                    | "reservoir predict"
                    | "restriction predict"
                    | "restriction history"
                    | "walk predict"
                    | "walk simulate"
                    | "walk inspect"
                    | "walk explain"
                    | "walk branch"
                    | "walk certify"
                    | "walk witness"
                    | "walk reconstruct"
                    | "walk refine"
            );
        if !valid_op {
            return Err(format!("recipe {id}: unsupported operation {op}"));
        }
        let want_arity = if op == "law list" {
            4
        } else if op == "walk refine" {
            9
        } else {
            5
        };
        if args.len() != want_arity {
            return Err(format!("recipe {id}: unexpected argument count"));
        }
        if op == "walk refine" {
            let rel: f64 = args[4]
                .parse()
                .map_err(|_| format!("recipe {id}: invalid relative tolerance"))?;
            let budget: i64 = args[6]
                .parse()
                .map_err(|_| format!("recipe {id}: invalid budget"))?;
            if args[3] != "--relative-tolerance"
                || args[5] != "--max-evaluations"
                || !rel.is_finite()
                || !(1e-12..=0.1).contains(&rel)
                || !(15..=1_000_000).contains(&budget)
            {
                return Err(format!("recipe {id}: bounded walk refine options required"));
            }
        }
        if needs_input {
            if rmap.get("input_argument").and_then(Value::as_i64) != Some(2)
                || !args[2].starts_with("testdata/")
                || !args[2].ends_with(".json")
            {
                return Err(format!(
                    "recipe {id}: input_argument must point to testdata/*.json"
                ));
            }
            let fix_pb = validate_repo_rel_path(args[2])?;
            let fix_path = root.join(fix_pb);
            contained_relative(root, &fix_path)?;
            read_regular_bounded(&fix_path, MAX_PLUGIN_BYTES)?;
        } else if rmap.contains_key("input_argument") {
            return Err(format!(
                "recipe {id}: catalog commands take no input_argument"
            ));
        }
        let expect = rmap
            .get("expect")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("recipe {id}: missing expect"))?;
        let ec = expect
            .get("exit_code")
            .and_then(Value::as_i64)
            .ok_or_else(|| format!("recipe {id}: missing exit_code"))?;
        let eq = expect
            .get("equals")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("recipe {id}: missing equals"))?;
        if !(0..=1).contains(&ec) || eq.is_empty() || eq.len() > 32 {
            return Err(format!("recipe {id}: invalid expect contract"));
        }
        let out_schema = eq.get("/schema").and_then(Value::as_str).unwrap_or("");
        if !out_schema.starts_with("fart.") {
            return Err(format!("recipe {id}: expect /schema must start with fart."));
        }
        for ptr in eq.keys() {
            if ptr.len() > 256 || !ptr.starts_with('/') || ptr.contains(['~', '\0', '\r', '\n']) {
                return Err(format!("recipe {id}: invalid pointer {ptr:?}"));
            }
        }
    }

    Ok(PolicyCheckResult {
        report: format!(
            "portable agent plugin verified: Agent Plugins 1.0.0, 1 skill, {} CLI recipes\n",
            recipes.len()
        ),
        failures: Vec::new(),
    })
}

// ============================================================================
// 6. Assurance Metadata Validation (No Go Compiler Execution Required)
// ============================================================================

fn strip_c_style_comments(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    let b = src.as_bytes();
    let mut i = 0usize;
    let mut in_str = false;
    let mut block_depth = 0usize;
    while i < b.len() {
        if block_depth > 0 {
            if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
                block_depth += 1;
                i += 2;
            } else if i + 1 < b.len() && b[i] == b'*' && b[i + 1] == b'/' {
                block_depth -= 1;
                i += 2;
            } else {
                if b[i] == b'\n' {
                    out.push('\n');
                }
                i += 1;
            }
            continue;
        }
        if in_str {
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            if ch == '\\' && i + 1 < b.len() {
                let next_ch = src[i + 1..].chars().next().unwrap();
                out.push(next_ch);
                i += 1 + next_ch.len_utf8();
            } else {
                if ch == '"' {
                    in_str = false;
                }
                i += ch.len_utf8();
            }
            continue;
        }
        if b[i] == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'/' {
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
        } else if i + 1 < b.len() && b[i] == b'/' && b[i + 1] == b'*' {
            block_depth = 1;
            i += 2;
        } else {
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            i += ch.len_utf8();
        }
    }
    out
}

fn has_nonempty_braced_body(after_open_brace: &str) -> bool {
    let b = after_open_brace.as_bytes();
    let mut i = 0usize;
    let mut depth = 1usize;
    let mut has_token = false;
    while i < b.len() {
        match b[i] {
            b'"' => {
                has_token = true;
                i += 1;
                while i < b.len() {
                    if b[i] == b'\\' && i + 1 < b.len() {
                        i += 2;
                    } else if b[i] == b'"' {
                        i += 1;
                        break;
                    } else {
                        i += 1;
                    }
                }
            }
            b'`' => {
                has_token = true;
                i += 1;
                while i < b.len() && b[i] != b'`' {
                    i += 1;
                }
                if i < b.len() {
                    i += 1;
                }
            }
            b'\'' => {
                has_token = true;
                // Handle single-quoted Go rune/byte literal ('{', '\n') vs Rust lifetimes ('a).
                if i + 2 < b.len() && b[i + 1] == b'\\' && i + 3 < b.len() && b[i + 3] == b'\'' {
                    i += 4;
                } else if i + 2 < b.len() && b[i + 2] == b'\'' {
                    i += 3;
                } else {
                    i += 1;
                }
            }
            b'{' => {
                depth += 1;
                i += 1;
            }
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return has_token;
                }
                i += 1;
            }
            b' ' | b'\t' | b'\r' | b'\n' => {
                i += 1;
            }
            _ => {
                has_token = true;
                i += 1;
            }
        }
    }
    false
}

fn has_rust_assurance_test(src: &str, name: &str) -> bool {
    let norm = src.replace("\r\n", "\n");
    let clean = strip_c_style_comments(&norm);
    let lines: Vec<&str> = clean.lines().collect();
    let mut matches = 0usize;
    let mut valid_body = false;
    for (idx, line) in lines.iter().enumerate() {
        let tr = line.trim();
        let after_pub = tr.strip_prefix("pub ").map_or(tr, str::trim_start);
        let Some(after_fn) = after_pub.strip_prefix("fn ") else {
            continue;
        };
        let Some(after_name) = after_name_exact(after_fn.trim_start(), name) else {
            continue;
        };
        let sig = after_name.trim_start();
        if !sig.starts_with('(') {
            continue;
        }
        let Some(after_parens) = sig[1..].trim_start().strip_prefix(')') else {
            continue;
        };
        if !after_parens.trim_start().starts_with('{') {
            continue;
        }
        // Check preceding attributes contain `#[test]`
        let mut saw_test_attr = false;
        let mut back = idx;
        while back > 0 {
            back -= 1;
            let prev = lines[back].trim();
            if prev.starts_with("#[") {
                if prev == "#[test]" {
                    saw_test_attr = true;
                }
            } else {
                break;
            }
        }
        if !saw_test_attr {
            continue;
        }
        matches += 1;
        let offset = clean.lines().take(idx).map(|l| l.len() + 1).sum::<usize>();
        if let Some(brace_pos) = clean[offset..].find('{') {
            valid_body = has_nonempty_braced_body(&clean[offset + brace_pos + 1..]);
        }
    }
    matches == 1 && valid_body
}

fn after_name_exact<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let rest = text.strip_prefix(name)?;
    match rest.chars().next() {
        Some(c) if c.is_ascii_alphanumeric() || c == '_' => None,
        _ => Some(rest),
    }
}

fn has_go_assurance_test(src: &str, name: &str) -> bool {
    let clean = strip_c_style_comments(src);
    if !clean.contains("\"testing\"") {
        return false;
    }
    let want_param = if name.starts_with("Fuzz") {
        "*testing.F"
    } else {
        "*testing.T"
    };
    let mut matches = 0usize;
    let mut valid_body = false;
    let mut pos = 0usize;
    while let Some(rel) = clean[pos..].find("func ") {
        let abs = pos + rel;
        let line_start = clean[..abs].rfind('\n').map_or(0, |i| i + 1);
        if clean[line_start..abs].trim().is_empty()
            && let Some(after_name) = after_name_exact(clean[abs + 5..].trim_start(), name)
        {
            let paren = after_name.trim_start();
            if let Some(inner_start) = paren.strip_prefix('(')
                && let Some(close) = inner_start.find(')')
            {
                let param = inner_start[..close].trim();
                let after_close = inner_start[close + 1..].trim_start();
                if param.ends_with(want_param)
                    && let Some(after_open) = after_close.strip_prefix('{')
                {
                    matches += 1;
                    valid_body = has_nonempty_braced_body(after_open);
                }
            }
        }
        pos = abs + 5;
    }
    matches == 1 && valid_body
}

fn is_valid_id(s: &str) -> bool {
    let Some((prefix, num)) = s.split_once('-') else {
        return false;
    };
    (2..=8).contains(&prefix.len())
        && prefix.bytes().all(|b| b.is_ascii_uppercase())
        && num.len() == 3
        && num.bytes().all(|b| b.is_ascii_digit())
}

fn is_valid_milestone(s: &str) -> bool {
    let Some(rest) = s.strip_prefix('v') else {
        return false;
    };
    let Some((maj, min)) = rest.split_once('.') else {
        return false;
    };
    (1..=2).contains(&maj.len())
        && maj.bytes().all(|b| b.is_ascii_digit())
        && (1..=2).contains(&min.len())
        && min.bytes().all(|b| b.is_ascii_digit())
}

fn markdown_escape_assurance(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '\\' => out.push_str("\\\\"),
            '`' => out.push_str("\\`"),
            '*' => out.push_str("\\*"),
            '_' => out.push_str("\\_"),
            '[' => out.push_str("\\["),
            ']' => out.push_str("\\]"),
            '|' => out.push_str("\\|"),
            _ => out.push(ch),
        }
    }
    out
}

/// Validate `internal/assurance/registry.json` metadata without executing Go tests.
pub fn check_assurance(root: &Path) -> Result<PolicyCheckResult, String> {
    let mut cache: HashMap<String, Vec<u8>> = HashMap::new();
    let mut total_bytes = 0usize;
    let mut load = |rel: &str, max: u64| -> Result<Vec<u8>, String> {
        if let Some(cached) = cache.get(rel) {
            return Ok(cached.clone());
        }
        if cache.len() >= MAX_ASSURANCE_SOURCE_FILES {
            return Err(format!(
                "assurance source count exceeds {MAX_ASSURANCE_SOURCE_FILES}"
            ));
        }
        let pb = validate_repo_rel_path(rel)?;
        let full = root.join(pb);
        let canon_rel = contained_relative(root, &full)?;
        if canon_rel != rel {
            return Err(format!("assurance source alias is not canonical: {rel}"));
        }
        let bytes = read_regular_bounded(&full, max)?;
        if bytes.len() > MAX_ASSURANCE_SOURCE_BYTES - total_bytes {
            return Err("assurance source byte limit exceeded".to_owned());
        }
        total_bytes += bytes.len();
        cache.insert(rel.to_owned(), bytes.clone());
        Ok(bytes)
    };

    let reg_bytes = load(ASSURANCE_REGISTRY_PATH, 1 << 20)?;
    let reg_val = document(
        &reg_bytes,
        Limits {
            nodes: 16_384,
            array: 512,
            journal: 64,
        },
    )
    .map_err(|d| format!("invalid assurance registry JSON: {}", d.reason_code))?;
    let robj = reg_val
        .as_object()
        .ok_or_else(|| "assurance registry must be an object".to_owned())?;
    if robj.get("schema").and_then(Value::as_str) != Some(ASSURANCE_REGISTRY_SCHEMA) {
        return Err("invalid assurance registry schema".to_owned());
    }
    let invariants_raw = robj
        .get("invariants")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty() && a.len() <= 256)
        .ok_or_else(|| "invalid assurance invariant list".to_owned())?;

    let bench_md = String::from_utf8(load("docs/VERIFICATION.md", MAX_POLICY_FILE_BYTES)?)
        .map_err(|_| "docs/VERIFICATION.md invalid UTF-8".to_owned())?;
    let mut benchmark_ids = BTreeSet::new();
    for line in bench_md.lines() {
        if let Some(after_pipe) = line.strip_prefix("| ")
            && let Some((id_tok, _)) = after_pipe.split_once(" |")
            && is_valid_id(id_tok)
            && !benchmark_ids.insert(id_tok.to_owned())
        {
            return Err(format!("duplicate verification benchmark ID: {id_tok}"));
        }
    }

    let roadmap_md = String::from_utf8(load("ROADMAP.md", MAX_POLICY_FILE_BYTES)?)
        .map_err(|_| "ROADMAP.md invalid UTF-8".to_owned())?;
    let mut milestones = BTreeSet::new();
    for line in roadmap_md.lines() {
        if let Some(after_h) = line.strip_prefix("## ")
            && let Some((ms, _)) = after_h.split_once(':')
            && is_valid_milestone(ms)
            && !milestones.insert(ms.to_owned())
        {
            return Err(format!("duplicate roadmap milestone: {ms}"));
        }
    }

    let mut invariants: Vec<&serde_json::Map<String, Value>> = Vec::new();
    let mut seen_ids = BTreeSet::new();
    let mut unique_go_checks = BTreeSet::new();
    let mut unique_rust_checks = BTreeSet::new();
    let (mut executable, mut planned) = (0usize, 0usize);

    for inv_v in invariants_raw {
        let inv = inv_v
            .as_object()
            .ok_or_else(|| "invariant entry must be object".to_owned())?;
        let id = inv.get("id").and_then(Value::as_str).unwrap_or("");
        let ms = inv.get("milestone").and_then(Value::as_str).unwrap_or("");
        let lc = inv.get("lifecycle").and_then(Value::as_str).unwrap_or("");
        if !is_valid_id(id) || !seen_ids.insert(id.to_owned()) {
            return Err(format!("invalid or duplicate invariant ID: {id}"));
        }
        if !is_valid_milestone(ms) || !milestones.contains(ms) {
            return Err(format!("{id}: missing roadmap milestone {ms}"));
        }
        match lc {
            "executable-candidate" => executable += 1,
            "design-candidate" => planned += 1,
            _ => return Err(format!("{id}: unsupported lifecycle {lc}")),
        }
        for group in ["evidence", "counterexamples"] {
            let arr = inv
                .get(group)
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{id}: missing {group}"))?;
            if group == "evidence" && arr.is_empty() {
                return Err(format!("{id}: missing evidence references"));
            }
            if lc == "executable-candidate" && arr.is_empty() {
                return Err(format!("{id}: executable candidate requires {group}"));
            }
            for item in arr {
                let p = item.get("path").and_then(Value::as_str).unwrap_or("");
                load(p, MAX_POLICY_FILE_BYTES).map_err(|e| format!("{id} {group}: {e}"))?;
            }
        }
        if let Some(brefs) = inv.get("related_benchmarks").and_then(Value::as_array) {
            for b in brefs {
                let bid = b.get("id").and_then(Value::as_str).unwrap_or("");
                if !benchmark_ids.contains(bid) {
                    return Err(format!(
                        "{id}: missing separate verification benchmark {bid}"
                    ));
                }
            }
        }
        let checks = inv
            .get("checks")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{id}: missing checks"))?;
        if lc == "executable-candidate" && checks.is_empty() {
            return Err(format!(
                "{id}: executable candidate requires declared checks"
            ));
        }
        for c in checks {
            let file = c.get("file").and_then(Value::as_str).unwrap_or("");
            let name = c.get("name").and_then(Value::as_str).unwrap_or("");
            let raw = load(file, MAX_POLICY_FILE_BYTES).map_err(|e| format!("{id} check: {e}"))?;
            let src = std::str::from_utf8(&raw)
                .map_err(|_| format!("{id}: non-UTF-8 check file {file}"))?;
            if file.ends_with(".rs") {
                if !has_rust_assurance_test(src, name) {
                    return Err(format!(
                        "{id}: {file} lacks one real Rust #[test] declaration {name}"
                    ));
                }
                unique_rust_checks.insert(format!("{file}:{name}"));
            } else if file.ends_with("_test.go") {
                if !has_go_assurance_test(src, name) {
                    return Err(format!(
                        "{id}: {file} lacks one real Go test declaration {name}"
                    ));
                }
                unique_go_checks.insert(format!("{file}:{name}"));
            } else {
                return Err(format!("{id}: unsupported check file {file}"));
            }
        }
        invariants.push(inv);
    }

    invariants.sort_by(|a, b| {
        a.get("id")
            .and_then(Value::as_str)
            .unwrap_or("")
            .cmp(b.get("id").and_then(Value::as_str).unwrap_or(""))
    });
    let expected_md = render_invariants_markdown(&invariants);
    let retained_md = String::from_utf8(load(ASSURANCE_GENERATED_PATH, MAX_POLICY_FILE_BYTES)?)
        .map_err(|_| "docs/INVARIANTS.md invalid UTF-8".to_owned())?
        .replace("\r\n", "\n");
    let mut failures = Vec::new();
    if retained_md != expected_md {
        failures.push("generated invariant reference drift in docs/INVARIANTS.md".to_owned());
    }

    let report = if !unique_rust_checks.is_empty() {
        format!(
            "assurance metadata references verified: {} invariants ({executable} executable candidates, {planned} design candidates), {} distinct Go declarations and {} distinct Rust checks; checks not executed\n",
            executable + planned,
            unique_go_checks.len(),
            unique_rust_checks.len()
        )
    } else {
        format!(
            "assurance metadata references verified: {} invariants ({executable} executable candidates, {planned} design candidates), {} distinct Go declarations; checks not executed\n",
            executable + planned,
            unique_go_checks.len()
        )
    };
    Ok(PolicyCheckResult { report, failures })
}

fn render_invariants_markdown(invariants: &[&serde_json::Map<String, Value>]) -> String {
    use std::fmt::Write as _;
    let mut out = String::from(
        "# Invariant reference\n\nGenerated from [the canonical registry](../internal/assurance/registry.json).\nDo not edit this file directly. See [assurance semantics and maintenance](ASSURANCE.md).\n\nThese are declared metadata and evidence references. Checks have not been executed\nby this rendering, and applicability to a case has not been evaluated. Lifecycle\nis an internal candidate status, not a passing result or a ratification decision.\nOwners name repository responsibilities, not approving people. Verification\nbenchmarks occupy a separate namespace; shared IDs do not establish equivalence.\n\n| ID | Lifecycle | Owner responsibility | Milestone | Invariant |\n| --- | --- | --- | --- | --- |\n",
    );
    for inv in invariants {
        let id = inv["id"].as_str().unwrap_or("");
        let lc = inv["lifecycle"].as_str().unwrap_or("");
        let own = inv["owner"].as_str().unwrap_or("");
        let ms = inv["milestone"].as_str().unwrap_or("");
        let st = inv["statement"].as_str().unwrap_or("");
        let _ = writeln!(
            out,
            "| [{id}](#{}) | {lc} | {own} | {ms} | {} |",
            id.to_ascii_lowercase(),
            markdown_escape_assurance(st)
        );
    }
    for inv in invariants {
        let id = inv["id"].as_str().unwrap_or("");
        let lc = inv["lifecycle"].as_str().unwrap_or("");
        let own = inv["owner"].as_str().unwrap_or("");
        let ms = inv["milestone"].as_str().unwrap_or("");
        let st = inv["statement"].as_str().unwrap_or("");
        let app = inv["applicability"].as_str().unwrap_or("");
        let tol_id = inv["tolerance"]["id"].as_str().unwrap_or("");
        let tol_desc = inv["tolerance"]["description"].as_str().unwrap_or("");
        let dir = inv["direction"].as_str().unwrap_or("");
        let _ = write!(
            out,
            "\n## {id}\n\n{}\n\nLifecycle: `{lc}`. Owner responsibility: `{own}`. Milestone: `{ms}`.\n\nApplicability: {}\n\nTolerance profile `{tol_id}`: {}\n\nOpen direction: {}\n\nDeclared Go checks:\n\n",
            markdown_escape_assurance(st),
            markdown_escape_assurance(app),
            markdown_escape_assurance(tol_desc),
            markdown_escape_assurance(dir)
        );
        let checks = inv["checks"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        if checks.is_empty() {
            out.push_str("No executable check declared; implementation remains planned.\n");
        } else {
            for c in checks {
                let cid = c["id"].as_str().unwrap_or("");
                let cname = c["name"].as_str().unwrap_or("");
                let cfile = c["file"].as_str().unwrap_or("");
                let cpkg = c["package"].as_str().unwrap_or("");
                let _ = writeln!(
                    out,
                    "- `{cid}`: `{cname}` in [{cfile}](../{cfile}), package `{cpkg}`."
                );
            }
        }
        for (title, key) in [
            ("Evidence references", "evidence"),
            ("Counterexample references", "counterexamples"),
        ] {
            let _ = write!(out, "\n{title}:\n\n");
            let items = inv[key].as_array().map(Vec::as_slice).unwrap_or(&[]);
            if items.is_empty() {
                out.push_str("None declared; this evidence remains open.\n");
            } else {
                for r in items {
                    let rp = r["path"].as_str().unwrap_or("");
                    let rd = r["description"].as_str().unwrap_or("");
                    let _ = writeln!(out, "- [{rp}](../{rp}): {}", markdown_escape_assurance(rd));
                }
            }
        }
        out.push_str("\nSeparate verification benchmarks:\n\n");
        let bms = inv["related_benchmarks"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        if bms.is_empty() {
            out.push_str("No relationship declared.\n");
        } else {
            for bm in bms {
                let ns = bm["namespace"].as_str().unwrap_or("");
                let bid = bm["id"].as_str().unwrap_or("");
                let rel = bm["relationship"].as_str().unwrap_or("");
                let scope = bm["scope"].as_str().unwrap_or("");
                let _ = writeln!(
                    out,
                    "- `{ns}:{bid}`, `{rel}`: {}",
                    markdown_escape_assurance(scope)
                );
            }
        }
    }
    out
}

// ============================================================================
// 7. Rust LLVM Coverage Threshold Enforcement (`rust-coverage`)
// ============================================================================

fn normalize_cov_key(path: &Path) -> String {
    let raw = path.to_string_lossy().replace('\\', "/");
    if cfg!(windows) {
        raw.to_ascii_lowercase()
    } else {
        raw
    }
}

fn collect_rust_sources(root: &Path) -> Result<HashMap<String, &'static str>, String> {
    let mut sources = HashMap::new();
    for crate_name in RUST_COVERAGE_CRATES {
        let rel_dir = format!("crates/{crate_name}/src");
        let dir = root.join(validate_repo_rel_path(&rel_dir)?);
        let canon = contained_relative(root, &dir)?;
        if !canon.eq_ignore_ascii_case(&rel_dir) {
            return Err(format!("source directory aliases location: {rel_dir}"));
        }
        let meta = fs::symlink_metadata(&dir)
            .map_err(|_| format!("missing regular Rust source directory: {rel_dir}"))?;
        if meta.file_type().is_symlink() || !meta.is_dir() {
            return Err(format!("missing regular Rust source directory: {rel_dir}"));
        }
        let mut found = Vec::new();
        walk_files(root, &dir, &mut found)?;
        let mut crate_rs = 0usize;
        for (p, _) in found {
            if p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("rs"))
            {
                let canon_p = fs::canonicalize(&p).unwrap_or(p);
                sources.insert(normalize_cov_key(&canon_p), crate_name);
                crate_rs += 1;
            }
        }
        if crate_rs == 0 {
            return Err(format!("crate {crate_name} has no Rust source files"));
        }
    }
    Ok(sources)
}

fn is_rust_owned_source_rel(rel_slash: &str) -> bool {
    let lower = if cfg!(windows) {
        rel_slash.to_ascii_lowercase()
    } else {
        rel_slash.to_owned()
    };
    RUST_COVERAGE_CRATES
        .iter()
        .any(|c| lower.starts_with(&format!("crates/{c}/src/")) && lower.ends_with(".rs"))
}

fn pct_below_threshold(covered: u64, count: u64, minimum_pct: f64) -> bool {
    if count == 0 || !minimum_pct.is_finite() {
        return true;
    }
    let lhs = (covered as f64) * 100.0;
    let rhs = minimum_pct * (count as f64);
    lhs + 1e-12 < rhs
}

/// Enforce complete-source LLVM Rust coverage (`>= min_aggregate` overall, `>= min_crate` per crate).
pub fn check_rust_coverage(
    root: &Path,
    profile_path: &Path,
    min_aggregate: f64,
    min_crate: f64,
) -> Result<PolicyCheckResult, String> {
    if !min_aggregate.is_finite()
        || !(0.0..=100.0).contains(&min_aggregate)
        || !min_crate.is_finite()
        || !(0.0..=100.0).contains(&min_crate)
    {
        return Err("coverage minima must be finite in [0, 100]".to_owned());
    }
    let canon_root = fs::canonicalize(root).map_err(|e| format!("cannot resolve root: {e}"))?;
    let root_key = normalize_cov_key(&canon_root);
    let sources = collect_rust_sources(&canon_root)?;
    let full_profile = if profile_path.is_absolute() {
        profile_path.to_path_buf()
    } else {
        canon_root.join(profile_path)
    };
    let doc = read_policy_json_value(
        &full_profile,
        MAX_POLICY_FILE_BYTES,
        Limits {
            nodes: 65_536,
            array: 8192,
            journal: 64,
        },
    )?;
    let obj = doc
        .as_object()
        .ok_or_else(|| "LLVM coverage JSON root must be object".to_owned())?;
    if obj.get("type").and_then(Value::as_str) != Some("llvm.coverage.json.export")
        || obj.get("version").and_then(Value::as_str) != Some("3.1.0")
    {
        return Err("expected LLVM coverage JSON export version 3.1.0".to_owned());
    }
    let data = obj
        .get("data")
        .and_then(Value::as_array)
        .filter(|a| !a.is_empty())
        .ok_or_else(|| "expected nonempty LLVM coverage data array".to_owned())?;

    let mut seen = BTreeSet::new();
    let mut accounted = BTreeSet::new();
    let mut crates: HashMap<&'static str, (u64, u64)> = HashMap::new();
    let (mut total_count, mut total_covered) = (0_u64, 0_u64);

    for block in data {
        let Some(files) = block.get("files").and_then(Value::as_array) else {
            continue;
        };
        for f in files {
            let fname = f
                .get("filename")
                .and_then(Value::as_str)
                .ok_or_else(|| "missing filename in coverage export".to_owned())?;
            if fname.is_empty()
                || fname.chars().any(char::is_control)
                || fname.starts_with(r"\\?\")
                || fname.starts_with(r"\\.\")
            {
                return Err(format!("invalid coverage filename {fname:?}"));
            }
            let lines = f
                .get("summary")
                .and_then(|s| s.get("lines"))
                .and_then(Value::as_object)
                .ok_or_else(|| format!("missing summary.lines for {fname:?}"))?;
            let count = lines
                .get("count")
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("invalid count for {fname:?}"))?;
            let covered = lines
                .get("covered")
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("invalid covered for {fname:?}"))?;
            if covered > count {
                return Err(format!("covered > count for {fname:?}"));
            }
            let p = Path::new(fname);
            let local = if p.is_absolute() {
                fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
            } else {
                canon_root.join(validate_repo_rel_path(fname)?)
            };
            let key = normalize_cov_key(&local);
            if !seen.insert(key.clone()) {
                return Err(format!("duplicate coverage file {fname:?}"));
            }
            if let Some(&crate_name) = sources.get(&key) {
                accounted.insert(key);
                let entry = crates.entry(crate_name).or_insert((0, 0));
                entry.0 = entry
                    .0
                    .checked_add(count)
                    .ok_or_else(|| "crate line total overflow".to_owned())?;
                entry.1 += covered;
                total_count = total_count
                    .checked_add(count)
                    .ok_or_else(|| "coverage line total overflow".to_owned())?;
                total_covered += covered;
            } else if let Some(rel) = key
                .strip_prefix(&root_key)
                .map(|r| r.trim_start_matches('/'))
                && is_rust_owned_source_rel(rel)
            {
                return Err(format!(
                    "covered Rust source is absent from the source tree: {fname:?}"
                ));
            }
        }
    }

    let missing: Vec<&String> = sources.keys().filter(|k| !accounted.contains(*k)).collect();
    if !missing.is_empty() {
        return Err(format!(
            "coverage evidence omits {} Rust source files, first: {:?}",
            missing.len(),
            missing[0]
        ));
    }

    let mut report = String::new();
    let mut failures = Vec::new();
    for crate_name in RUST_COVERAGE_CRATES {
        let (cnt, cov) = crates.get(crate_name).copied().unwrap_or((0, 0));
        if cnt == 0 {
            return Err(format!(
                "crate {crate_name} has no executable line evidence"
            ));
        }
        let pct = 100.0 * (cov as f64) / (cnt as f64);
        report.push_str(&format!(
            "Rust crate line coverage: {crate_name} {pct:.1}% ({cov}/{cnt})\n"
        ));
        if pct_below_threshold(cov, cnt, min_crate) {
            failures.push(format!(
                "{crate_name} has {cov}/{cnt} covered lines, below {min_crate}% minimum"
            ));
        }
    }
    let agg_pct = if total_count == 0 {
        0.0
    } else {
        100.0 * (total_covered as f64) / (total_count as f64)
    };
    report.push_str(&format!(
        "aggregate Rust source line coverage: {agg_pct:.1}% ({total_covered}/{total_count})\n"
    ));
    if pct_below_threshold(total_covered, total_count, min_aggregate) {
        failures.push(format!(
            "aggregate has {total_covered}/{total_count} covered lines, below {min_aggregate}% minimum"
        ));
    }
    Ok(PolicyCheckResult { report, failures })
}
