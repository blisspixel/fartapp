//! Wave 18 CLI handlers: `fart catalog` (#110) read-only workspace/task index.

use std::ffi::OsString;
use std::io::Write;

use fart_services::workspace_catalog::{
    WorkspaceId, catalog_json, catalog_screen_reader, catalog_text,
};

use crate::{diagnostic, has_help_flag, help, output};

/// Execute `fart catalog [--workspace ID] [--format text|json|sr]`.
pub(super) fn run_catalog_cmd(
    args: &[OsString],
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> u8 {
    if has_help_flag(args) {
        return output(help::CATALOG.as_bytes(), stdout, stderr);
    }
    let mut filter: Option<WorkspaceId> = None;
    let mut format = "text";
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].to_str().unwrap_or("");
        if tok == "--workspace" {
            i += 1;
            let Some(val) = args.get(i).and_then(|s| s.to_str()) else {
                return diagnostic(
                    stderr,
                    "catalog: --workspace requires play|bench|analyze|library|settings\n",
                );
            };
            let Some(ws) = WorkspaceId::parse(val) else {
                return diagnostic(
                    stderr,
                    "catalog: unknown workspace; use play|bench|analyze|library|settings\n",
                );
            };
            filter = Some(ws);
        } else if let Some(val) = tok.strip_prefix("--workspace=") {
            let Some(ws) = WorkspaceId::parse(val) else {
                return diagnostic(
                    stderr,
                    "catalog: unknown workspace; use play|bench|analyze|library|settings\n",
                );
            };
            filter = Some(ws);
        } else if tok == "--format" {
            i += 1;
            match args.get(i).and_then(|s| s.to_str()) {
                Some("text") => format = "text",
                Some("json") => format = "json",
                Some("sr") => format = "sr",
                _ => return diagnostic(stderr, "catalog: --format requires text, json, or sr\n"),
            }
        } else if let Some(val) = tok.strip_prefix("--format=") {
            match val {
                "text" => format = "text",
                "json" => format = "json",
                "sr" => format = "sr",
                _ => return diagnostic(stderr, "catalog: --format requires text, json, or sr\n"),
            }
        } else {
            return diagnostic(
                stderr,
                "usage: fart catalog [--workspace play|bench|analyze|library|settings] [--format text|json|sr]\n",
            );
        }
        i += 1;
    }

    let rendered = match format {
        "json" => format!("{}\n", catalog_json(filter)),
        "sr" => catalog_screen_reader(filter),
        _ => catalog_text(filter),
    };
    output(rendered.as_bytes(), stdout, stderr)
}
