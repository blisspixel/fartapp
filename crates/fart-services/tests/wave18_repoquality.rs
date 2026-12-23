//! Wave 18 tests for Rust `repoquality` (`#92`): live repository equivalence
//! and fail-closed seeded-defect verification across every ported policy gate.

use fart_services::repoquality::{
    RUST_COVERAGE_CRATES, check_assurance, check_dependencies, check_links, check_media,
    check_plugin, check_repository, check_rust_coverage, check_workflows, find_repository_root,
    repository_report_json,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

struct TempRepo(PathBuf);

impl TempRepo {
    fn new(tag: &str) -> Self {
        static SEQ: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "fart-rq-{tag}-{}-{}",
            std::process::id(),
            SEQ.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir_all(&dir).expect("mkdir");
        Self(dir)
    }

    fn write(&self, rel: &str, body: &[u8]) {
        let full = self.0.join(rel);
        if let Some(p) = full.parent() {
            fs::create_dir_all(p).expect("mkdirs");
        }
        fs::write(full, body).expect("write");
    }
}

impl Drop for TempRepo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn minimal_png_bytes() -> Vec<u8> {
    // Valid 2x2 RGBA PNG container (only header/IHDR needed by dimension checker + valid file bytes).
    let mut bytes = Vec::new();
    bytes.extend_from_slice(b"\x89PNG\r\n\x1a\n");
    bytes.extend_from_slice(&13u32.to_be_bytes());
    bytes.extend_from_slice(b"IHDR");
    bytes.extend_from_slice(&2u32.to_be_bytes()); // width = 2
    bytes.extend_from_slice(&2u32.to_be_bytes()); // height = 2
    bytes.extend_from_slice(&[8, 6, 0, 0, 0]);
    bytes.extend_from_slice(&[0u8; 4]);
    bytes.extend_from_slice(&0u32.to_be_bytes());
    bytes.extend_from_slice(b"IEND");
    bytes.extend_from_slice(&[0u8; 4]);
    bytes
}

fn sha256_hex_bytes(b: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b);
    h.finalize().iter().map(|x| format!("{x:02x}")).collect()
}

#[test]
fn real_repository_passes_all_rust_repoquality_checks() {
    let root = find_repository_root(Path::new(".")).expect("repo root");
    let res = check_repository(&root).expect("check_repository");
    assert!(
        res.failures.is_empty(),
        "unexpected failures on real repo: {:?}\n{}",
        res.failures,
        res.report
    );
    assert!(res.report.contains("dependency policy verified:"));
    assert!(res.report.contains("local Markdown links verified:"));
    assert!(res.report.contains("media manifest verified:"));
    assert!(res.report.contains("portable agent plugin verified:"));
    assert!(
        res.report
            .contains("assurance metadata references verified:")
    );
    assert!(res.report.contains("workflow action pins verified:"));

    let json_str = repository_report_json(&root, &res);
    let parsed: Value = serde_json::from_str(&json_str).expect("json");
    assert_eq!(parsed["schema"], "fart.repoquality-report/v1");
    assert_eq!(parsed["passed"], true);
}

#[test]
fn seeded_defects_fail_closed_in_every_ported_check() {
    // 1. Links: broken file, missing local anchor, cross-file anchor, escape.
    let links_repo = TempRepo::new("links");
    links_repo.write("Cargo.toml", b"[workspace]\n");
    links_repo.write("docs/target.md", b"# Heading One\n");
    links_repo.write(
        "README.md",
        b"# Top\n[ok](docs/target.md#heading-one) [self](#top)\n",
    );
    assert!(check_links(&links_repo.0).unwrap().failures.is_empty());

    links_repo.write(
        "README.md",
        b"# Top\n[missing](docs/nope.md) [bad-self](#nope) [bad-cross](docs/target.md#bad) [esc](../outside.md)\n",
    );
    let link_fail = check_links(&links_repo.0).unwrap().failures.join("; ");
    assert!(link_fail.contains("missing local link"), "{link_fail}");
    assert!(link_fail.contains("missing local anchor"), "{link_fail}");
    assert!(
        link_fail.contains("missing cross-file anchor"),
        "{link_fail}"
    );
    assert!(link_fail.contains("escapes repository"), "{link_fail}");

    // 2. Dependencies: disallowed license, prod dep, install script, bad integrity.
    let dep_repo = TempRepo::new("deps");
    let valid_sha = "sha512-vpLQEs+VLCr1nU0BXS07maYoFwlDAH0gngQuuttxIwutDFEMHq2blX+8vpgxDdK3J1PwjCJiep77OitTZ4Ll1A==";
    dep_repo.write(
        "package-lock.json",
        format!(
            r#"{{"lockfileVersion":3,"packages":{{"":{{}},"node_modules/ok":{{"dev":true,"license":"MIT","integrity":"{valid_sha}","resolved":"https://registry.npmjs.org/ok/-/ok-1.0.0.tgz"}}}}}}"#
        )
        .as_bytes(),
    );
    assert!(check_dependencies(&dep_repo.0).unwrap().failures.is_empty());

    dep_repo.write(
        "package-lock.json",
        br#"{"lockfileVersion":3,"packages":{"":{},"node_modules/evil":{"dev":false,"license":"GPL-3.0","hasInstallScript":true,"integrity":"sha1-nope","resolved":"https://evil.example/a.tgz"}}}"#,
    );
    dep_repo.write(
        "go.mod",
        b"module example.com/t\nrequire(example.com/bad v1.0.0)\ntool example.com/tool\n",
    );
    let dep_fail = check_dependencies(&dep_repo.0).unwrap().failures.join("; ");
    assert!(dep_fail.contains("unreviewed npm license"), "{dep_fail}");
    assert!(dep_fail.contains("not development-only"), "{dep_fail}");
    assert!(dep_fail.contains("install script"), "{dep_fail}");
    assert!(dep_fail.contains("invalid npm integrity"), "{dep_fail}");
    assert!(dep_fail.contains("unexpected npm source"), "{dep_fail}");
    assert!(dep_fail.contains("require("), "{dep_fail}");
    assert!(dep_fail.contains("tool "), "{dep_fail}");

    // 3. Workflows: mutable tag, unpinned docker action, and multi-line/block-scalar unpinned uses fail closed.
    let wf_repo = TempRepo::new("wf");
    wf_repo.write(
        ".github/workflows/ci.yml",
        b"jobs:\n  a:\n    steps:\n      - uses: actions/checkout@0123456789abcdef0123456789abcdef01234567\n      - uses: ./local\n",
    );
    assert!(check_workflows(&wf_repo.0).unwrap().failures.is_empty());

    wf_repo.write(
        ".github/workflows/bad.yml",
        b"jobs:\n  a:\n    steps:\n      - { uses: actions/checkout@v4 }\n      - uses: docker://alpine:latest\n      - uses:\n          actions/setup-go@v5\n      - uses: >-\n          actions/setup-python@v5\n",
    );
    let wf_fail = check_workflows(&wf_repo.0).unwrap().failures;
    assert_eq!(wf_fail.len(), 4, "{wf_fail:?}");

    // 4. Media: byte drift, sha drift, wrong dimensions, orphan file.
    let media_repo = TempRepo::new("media");
    let png = minimal_png_bytes();
    let digest = sha256_hex_bytes(&png);
    media_repo.write("docs/media/ok.png", &png);
    media_repo.write("README.md", b"docs/media/ok.png\n");
    media_repo.write(
        "docs/media/manifest.json",
        format!(
            r#"{{
              "schemaVersion": 2,
              "assets": [{{
                "path": "docs/media/ok.png",
                "status": "current",
                "width": 2,
                "height": 2,
                "bytes": {},
                "maxBytes": 10000,
                "sha256": "{digest}",
                "origin": "project-authored-vector",
                "alt": "test png",
                "license": "Apache-2.0",
                "rightsStatus": "approved-for-public-repository",
                "rightsBasis": "test",
                "rightsReviewedAt": "2026-12-22",
                "reviewerRole": "test",
                "sourceRevision": "HEAD",
                "replacementHistory": [],
                "referencedBy": ["README.md"]
              }}]
            }}"#,
            png.len()
        )
        .as_bytes(),
    );
    assert!(check_media(&media_repo.0).unwrap().failures.is_empty());

    media_repo.write("docs/media/orphan.png", &png);
    media_repo.write(
        "docs/media/manifest.json",
        format!(
            r#"{{
              "schemaVersion": 2,
              "assets": [{{
                "path": "docs/media/ok.png",
                "status": "current",
                "width": 9,
                "height": 9,
                "bytes": 999,
                "maxBytes": 10,
                "sha256": "{}",
                "origin": "project-authored-vector",
                "alt": "",
                "license": "Apache-2.0",
                "rightsStatus": "approved-for-public-repository",
                "rightsBasis": "test",
                "rightsReviewedAt": "2026-12-22",
                "reviewerRole": "test",
                "sourceRevision": "HEAD",
                "replacementHistory": [],
                "referencedBy": ["README.md"]
              }}]
            }}"#,
            "0".repeat(64)
        )
        .as_bytes(),
    );
    let media_fail = check_media(&media_repo.0).unwrap().failures.join("; ");
    assert!(media_fail.contains("dimension drift"), "{media_fail}");
    assert!(media_fail.contains("byte count drift"), "{media_fail}");
    assert!(media_fail.contains("SHA-256 drift"), "{media_fail}");
    assert!(media_fail.contains("orphan media file"), "{media_fail}");

    // 5. Plugin: valid minimal fixture passes, then forbidden mcp.json & unquoted frontmatter fail.
    let plg_repo = TempRepo::new("plugin");
    plg_repo.write(
        "plugin.json",
        br#"{"$schema":"https://agent-plugins.org/schemas/1.0.0/plugin.schema.json","name":"fartapp","version":"0.9.0-rc.13","description":"test","repository":"https://github.com/blisspixel/fartapp","license":"Apache-2.0"}"#,
    );
    plg_repo.write(
        "skills/fartapp-lab/SKILL.md",
        b"---\nname: \"fartapp-lab\"\ndescription: \"test\"\n---\nBody\n",
    );
    plg_repo.write(
        "skills/fartapp-lab/recipes.json",
        br#"{"schema":"fart.agent-cli-recipes/v0alpha1","working_directory":"plugin-root","recipes":[{"id":"r1","args":["law","list","--format","json"],"expect":{"exit_code":0,"equals":{"/schema":"fart.law-list/v0alpha1"}}}]}"#,
    );
    assert!(check_plugin(&plg_repo.0).unwrap().failures.is_empty());

    plg_repo.write("mcp.json", b"{}");
    assert!(check_plugin(&plg_repo.0).is_err());

    // 6. Assurance metadata: missing Go or Rust test declaration or drift in docs/INVARIANTS.md fails closed.
    let asr_repo = TempRepo::new("assurance");
    asr_repo.write("ROADMAP.md", b"# Roadmap\n## v0.8: Foundation\n");
    asr_repo.write("docs/VERIFICATION.md", b"| CLI-001 | Bench |\n");
    asr_repo.write(
        "internal/cli/ok_test.go",
        b"package cli\nimport \"testing\"\nfunc TestOk(t *testing.T) { _ = t }\n",
    );
    asr_repo.write(
        "crates/fart-cli/tests/ok.rs",
        b"#[test]\nfn rust_ok() { assert_eq!(1, 1); }\n",
    );
    asr_repo.write(
        "internal/assurance/registry.json",
        br#"{
          "schema": "fart.assurance-registry/v0alpha1",
          "invariants": [{
            "id": "CLI-001",
            "statement": "Test ok",
            "owner": "go-cli-oracle",
            "applicability": "Test only",
            "tolerance": {"id": "exact-v0alpha1", "description": "Exact"},
            "lifecycle": "executable-candidate",
            "checks": [
              {"id": "c1", "package": "./internal/cli", "file": "internal/cli/ok_test.go", "name": "TestOk"},
              {"id": "c2", "package": "crate:fart-cli", "file": "crates/fart-cli/tests/ok.rs", "name": "rust_ok"}
            ],
            "evidence": [{"path": "internal/cli/ok_test.go", "description": "go"}],
            "counterexamples": [{"path": "crates/fart-cli/tests/ok.rs", "description": "rust"}],
            "milestone": "v0.8",
            "direction": "keep",
            "related_benchmarks": []
          }]
        }"#,
    );
    // Intentional markdown drift detected first
    asr_repo.write("docs/INVARIANTS.md", b"# Drifted\n");
    let asr_res = check_assurance(&asr_repo.0).unwrap();
    assert!(!asr_res.failures.is_empty());

    // Seed missing Rust #[test]
    asr_repo.write(
        "crates/fart-cli/tests/ok.rs",
        b"// #[test] fn rust_ok() {}\n",
    );
    assert!(check_assurance(&asr_repo.0).is_err());

    // CRLF + multi-byte UTF-8 file with preceding valid function and empty stub fails closed cleanly without panicking.
    asr_repo.write(
        "crates/fart-cli/tests/ok.rs",
        "// café \r\n#[test]\r\nfn prior() { let _x = 1; }\r\n#[test]\r\nfn rust_ok() {}\r\n"
            .as_bytes(),
    );
    assert!(check_assurance(&asr_repo.0).is_err());

    // 7. Rust coverage: detects dropped threshold AND omitted source file.
    let cov_repo = TempRepo::new("cov");
    let mut cov_files = Vec::new();
    for cr in RUST_COVERAGE_CRATES {
        let rel = format!("crates/{cr}/src/lib.rs");
        cov_repo.write(&rel, b"pub fn f() -> u8 { 1 }\n");
        cov_files.push(json!({
            "filename": rel,
            "summary": { "lines": { "count": 100, "covered": 92 } }
        }));
    }
    let prof_ok = json!({
        "type": "llvm.coverage.json.export",
        "version": "3.1.0",
        "data": [{ "files": cov_files }]
    });
    cov_repo.write("cov.json", prof_ok.to_string().as_bytes());
    let cres = check_rust_coverage(&cov_repo.0, Path::new("cov.json"), 90.0, 80.0).unwrap();
    assert!(cres.failures.is_empty(), "{cres:?}");

    cov_files[0]["summary"]["lines"]["covered"] = json!(70);
    let prof_low = json!({
        "type": "llvm.coverage.json.export",
        "version": "3.1.0",
        "data": [{ "files": cov_files }]
    });
    cov_repo.write("cov.json", prof_low.to_string().as_bytes());
    let cres_low = check_rust_coverage(&cov_repo.0, Path::new("cov.json"), 90.0, 80.0).unwrap();
    assert_eq!(cres_low.failures.len(), 2);

    cov_repo.write("crates/fart-core/src/extra.rs", b"pub fn extra() {}\n");
    assert!(check_rust_coverage(&cov_repo.0, Path::new("cov.json"), 90.0, 80.0).is_err());
}
