//! v0.15–v0.16 Plumeprint 2D fingerprints, clean-room 3D watertight manifold
//! Fartflake mesh generator (STL, glTF 2.0 GLB, orthographic verification SVG),
//! and privacy-linted local export cards (`Witness`, `Ledger`, `Boundary`,
//! `Postcard`) with mandatory alt text and open SVG collateral manifests.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;

use fart_core::acoustics::AcousticPreset;
use fart_core::blowdown::simulate_legacy;
use serde_json::json;
use serde_json_canonicalizer::to_string as to_canonical_json;
use sha2::{Digest, Sha256};

/// Schema for `ArtifactProjectionProfile` and artifact metadata.
pub const ARTIFACT_PROJECTION_SCHEMA: &str = "fart.artifact-projection/v1";
/// Schema for local privacy-linted export cards.
pub const EXPORT_CARD_SCHEMA: &str = "fart.export-card/v1";

/// Deterministic 2D Plumeprint contour + accessible terminal glyph.
#[derive(Debug, Clone)]
pub struct PlumeprintArtifact {
    /// Preset identifier.
    pub preset_id: String,
    /// Source physics digest.
    pub source_physics_digest: String,
    /// 6-fold radial vertices `(x, y)` in `[-100, 100]` SVG coordinates.
    pub contour: Vec<(f64, f64)>,
    /// Accessible terminal ASCII glyph (11 rows x 21 cols).
    pub terminal_glyph: String,
    /// Descriptive alt text for screen readers.
    pub alt_text: String,
    /// Deterministic open SVG markup.
    pub svg: String,
    /// SHA-256 of the canonical SVG bytes.
    pub svg_sha256: String,
}

/// Clean-room 3D triangular mesh for a Fartflake artifact.
#[derive(Debug, Clone)]
pub struct FartflakeMesh {
    /// Preset identifier.
    pub preset_id: String,
    /// Source physics digest.
    pub source_physics_digest: String,
    /// True when flat fallback geometry was selected (zero-flow or degenerate input).
    pub flat_fallback: bool,
    /// 3D vertex positions `[x, y, z]` in millimetres.
    pub vertices: Vec<[f64; 3]>,
    /// Counter-clockwise outward-oriented triangle vertex indices.
    pub triangles: Vec<[usize; 3]>,
    /// Verification summary.
    pub verification: MeshVerification,
    /// Descriptive alt text.
    pub alt_text: String,
    /// SHA-256 of the binary GLB payload.
    pub glb_sha256: String,
}

/// Automated manifold, watertightness, orientation, and volume checks.
#[derive(Debug, Clone, PartialEq)]
pub struct MeshVerification {
    /// Vertex count `V`.
    pub vertex_count: usize,
    /// Unique undirected edge count `E`.
    pub edge_count: usize,
    /// Triangle face count `F`.
    pub face_count: usize,
    /// Euler characteristic `V - E + F` (must equal `2` for a closed genus-0 sphere-like manifold).
    pub euler_characteristic: i64,
    /// True iff every directed half-edge has exactly one opposite partner (watertight 2-manifold).
    pub watertight_manifold: bool,
    /// Signed enclosed volume in mm^3 (positive for outward orientation).
    pub signed_volume_mm3: f64,
    /// True iff all finite, non-degenerate, watertight, positive-volume checks pass.
    pub verified: bool,
}

/// Local export card flavor (`Witness`, `Ledger`, `Boundary`, `Postcard`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportCardKind {
    /// Witness summary card with SHA-256 digest & nonclaim.
    Witness,
    /// Conservation ledger card (mass, energy, impulse).
    Ledger,
    /// Physical boundary / choking / vacuum card.
    Boundary,
    /// Compact shareable postcard over `ref:rp1:v1`.
    Postcard,
}

impl ExportCardKind {
    /// Parse a CLI card kind.
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "witness" => Some(Self::Witness),
            "ledger" => Some(Self::Ledger),
            "boundary" => Some(Self::Boundary),
            "postcard" => Some(Self::Postcard),
            _ => None,
        }
    }

    /// Stable wire string.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Witness => "witness",
            Self::Ledger => "ledger",
            Self::Boundary => "boundary",
            Self::Postcard => "postcard",
        }
    }
}

/// Rendered privacy-linted local export card.
#[derive(Debug, Clone)]
pub struct ExportCard {
    /// Schema (`fart.export-card/v1`).
    pub schema: String,
    /// Card flavor.
    pub kind: ExportCardKind,
    /// Preset identifier.
    pub preset_id: String,
    /// Mandatory screen-reader alt text.
    pub alt_text: String,
    /// Open SVG card markup.
    pub svg: String,
    /// Automated privacy-lint result (no personal paths, emails, or secrets).
    pub privacy_lint_passed: bool,
    /// SHA-256 of the rendered SVG.
    pub svg_sha256: String,
}

/// Build a 2D deterministic Plumeprint + terminal glyph + open SVG from a preset.
pub fn build_plumeprint(preset: AcousticPreset) -> Result<PlumeprintArtifact, String> {
    let (morph, patch) = preset.build();
    let res = simulate_legacy(&morph.to_blowdown_config()?).map_err(|e| e.to_string())?;
    let source_physics_digest = physics_digest(
        &patch.preset_id,
        res.elapsed_s,
        res.mass_out_kg,
        res.signature.stroke_length_m,
    )?;

    // 12-vertex 6-fold radial star sculpted deterministically by normalized log(L/D) & choking.
    let ld = res.signature.formation_number.unwrap_or(1.0).max(1.0);
    let r_outer = (55.0 + 10.0 * ld.log10()).clamp(50.0, 92.0);
    let r_inner = if res.signature.choked_occurred {
        r_outer * 0.36
    } else {
        r_outer * 0.54
    };
    let mut contour = Vec::with_capacity(12);
    for i in 0..12 {
        let angle = (i as f64) * std::f64::consts::PI / 6.0;
        let r = if i % 2 == 0 { r_outer } else { r_inner };
        contour.push((r * angle.cos(), r * angle.sin()));
    }

    let points_attr: String = contour
        .iter()
        .map(|(x, y)| format!("{:.2},{:.2}", x + 100.0, y + 100.0))
        .collect::<Vec<_>>()
        .join(" ");
    let alt_text = format!(
        "Six-fold deterministic Plumeprint for {} (elapsed {:.4} s, stroke {:.2} m, choked={}).",
        patch.preset_id,
        res.elapsed_s,
        res.signature.stroke_length_m,
        res.signature.choked_occurred
    );
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 200 200\" role=\"img\" aria-label=\"{alt_text}\">\
<title>Plumeprint {id}</title>\
<rect width=\"200\" height=\"200\" fill=\"#0f172a\"/>\
<polygon points=\"{points_attr}\" fill=\"#38bdf8\" fill-opacity=\"0.35\" stroke=\"#7dd3fc\" stroke-width=\"2\"/>\
<circle cx=\"100\" cy=\"100\" r=\"4\" fill=\"#f8fafc\"/>\
</svg>",
        id = patch.preset_id
    );
    let svg_sha256 = sha256_hex(svg.as_bytes());
    let terminal_glyph = render_terminal_glyph(r_outer, r_inner, res.signature.choked_occurred);

    Ok(PlumeprintArtifact {
        preset_id: patch.preset_id,
        source_physics_digest,
        contour,
        terminal_glyph,
        alt_text,
        svg,
        svg_sha256,
    })
}

/// Grow a clean-room 3D watertight manifold Fartflake mesh (or flat fallback
/// when `flat_fallback` is requested) and run automated manifold + Euler checks.
pub fn grow_fartflake(
    preset: AcousticPreset,
    flat_fallback: bool,
) -> Result<FartflakeMesh, String> {
    let (morph, patch) = preset.build();
    let res = simulate_legacy(&morph.to_blowdown_config()?).map_err(|e| e.to_string())?;
    let source_physics_digest = physics_digest(
        &patch.preset_id,
        res.elapsed_s,
        res.mass_out_kg,
        res.signature.stroke_length_m,
    )?;

    // Build a guaranteed closed, outward-oriented genus-0 12-spoke bipyramid (14 vertices, 24 faces):
    // vertex 0: north apex (0, 0, +z_apex)
    // vertex 1: south apex (0, 0, -z_apex)
    // vertices 2..14: 12 equatorial star ring vertices in CCW order around +Z.
    let ld = res.signature.formation_number.unwrap_or(1.0).max(1.0);
    let r_outer = (22.0 + 4.0 * ld.log10()).clamp(18.0, 42.0);
    let r_inner = if res.signature.choked_occurred {
        r_outer * 0.42
    } else {
        r_outer * 0.62
    };
    let z_apex = if flat_fallback {
        0.5 // Thin flat plaque fallback still maintains closed positive-volume 3D printability.
    } else {
        (6.0 + 18.0 * res.elapsed_s.min(1.0)).clamp(4.0, 24.0)
    };

    let mut vertices = Vec::with_capacity(14);
    vertices.push([0.0, 0.0, z_apex]);
    vertices.push([0.0, 0.0, -z_apex]);
    for i in 0..12 {
        let angle = (i as f64) * std::f64::consts::PI / 6.0;
        let r = if i % 2 == 0 { r_outer } else { r_inner };
        vertices.push([r * angle.cos(), r * angle.sin(), 0.0]);
    }

    let mut triangles = Vec::with_capacity(24);
    for i in 0..12 {
        let cur = 2 + i;
        let next = 2 + ((i + 1) % 12);
        // Upper cap: (north=0, cur, next) -> outward normal points +Z.
        triangles.push([0, cur, next]);
        // Lower cap: (south=1, next, cur) -> outward normal points -Z.
        triangles.push([1, next, cur]);
    }

    let verification = verify_mesh(&vertices, &triangles);
    let alt_text = format!(
        "3D six-fold manifold Fartflake for {} ({} vertices, {} faces, Euler {}, volume {:.1} mm^3, flat_fallback={}).",
        patch.preset_id,
        verification.vertex_count,
        verification.face_count,
        verification.euler_characteristic,
        verification.signed_volume_mm3,
        flat_fallback
    );

    let mut mesh = FartflakeMesh {
        preset_id: patch.preset_id,
        source_physics_digest,
        flat_fallback,
        vertices,
        triangles,
        verification,
        alt_text,
        glb_sha256: String::new(),
    };
    let glb = export_glb(&mesh);
    mesh.glb_sha256 = sha256_hex(&glb);
    Ok(mesh)
}

/// Verify watertight 2-manifold topology, Euler characteristic (`V - E + F == 2`),
/// finite coordinates, and positive outward signed volume.
pub fn verify_mesh(vertices: &[[f64; 3]], triangles: &[[usize; 3]]) -> MeshVerification {
    let mut directed: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut undirected: BTreeMap<(usize, usize), usize> = BTreeMap::new();
    let mut signed_vol6 = 0.0_f64;
    let mut finite = vertices.iter().all(|v| v.iter().all(|c| c.is_finite()));

    for &[a, b, c] in triangles {
        if a >= vertices.len()
            || b >= vertices.len()
            || c >= vertices.len()
            || a == b
            || b == c
            || a == c
        {
            finite = false;
            continue;
        }
        for (u, v) in [(a, b), (b, c), (c, a)] {
            *directed.entry((u, v)).or_insert(0) += 1;
            let key = if u < v { (u, v) } else { (v, u) };
            *undirected.entry(key).or_insert(0) += 1;
        }
        let va = vertices[a];
        let vb = vertices[b];
        let vc = vertices[c];
        let cross = [
            vb[1] * vc[2] - vb[2] * vc[1],
            vb[2] * vc[0] - vb[0] * vc[2],
            vb[0] * vc[1] - vb[1] * vc[0],
        ];
        signed_vol6 += va[0] * cross[0] + va[1] * cross[1] + va[2] * cross[2];
    }

    let watertight = !triangles.is_empty()
        && directed
            .iter()
            .all(|(&(u, v), &cnt)| cnt == 1 && directed.get(&(v, u)) == Some(&1));
    let v_cnt = vertices.len();
    let e_cnt = undirected.len();
    let f_cnt = triangles.len();
    let euler = v_cnt as i64 - e_cnt as i64 + f_cnt as i64;
    let signed_volume_mm3 = signed_vol6 / 6.0;
    let verified = finite && watertight && euler == 2 && signed_volume_mm3 > 0.0;

    MeshVerification {
        vertex_count: v_cnt,
        edge_count: e_cnt,
        face_count: f_cnt,
        euler_characteristic: euler,
        watertight_manifold: watertight,
        signed_volume_mm3,
        verified,
    }
}

/// Export a `FartflakeMesh` as ASCII STL (deterministic, zero external crates).
pub fn export_ascii_stl(mesh: &FartflakeMesh) -> String {
    let mut out = format!("solid fartflake_{}\n", mesh.preset_id);
    for &[a, b, c] in &mesh.triangles {
        let va = mesh.vertices[a];
        let vb = mesh.vertices[b];
        let vc = mesh.vertices[c];
        let e1 = [vb[0] - va[0], vb[1] - va[1], vb[2] - va[2]];
        let e2 = [vc[0] - va[0], vc[1] - va[1], vc[2] - va[2]];
        let nx = e1[1] * e2[2] - e1[2] * e2[1];
        let ny = e1[2] * e2[0] - e1[0] * e2[2];
        let nz = e1[0] * e2[1] - e1[1] * e2[0];
        let len = (nx * nx + ny * ny + nz * nz).sqrt().max(1e-12);
        out.push_str(&format!(
            "  facet normal {:.6e} {:.6e} {:.6e}\n    outer loop\n      vertex {:.6e} {:.6e} {:.6e}\n      vertex {:.6e} {:.6e} {:.6e}\n      vertex {:.6e} {:.6e} {:.6e}\n    endloop\n  endfacet\n",
            nx / len, ny / len, nz / len,
            va[0], va[1], va[2],
            vb[0], vb[1], vb[2],
            vc[0], vc[1], vc[2]
        ));
    }
    out.push_str(&format!("endsolid fartflake_{}\n", mesh.preset_id));
    out
}

/// Export a `FartflakeMesh` as a valid binary glTF 2.0 (`.glb`) container
/// (magic `glTF`, version 2, padded JSON + BIN chunks, zero external crates).
pub fn export_glb(mesh: &FartflakeMesh) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut min_v = [f32::INFINITY; 3];
    let mut max_v = [f32::NEG_INFINITY; 3];
    for v in &mesh.vertices {
        for axis in 0..3 {
            let f = v[axis] as f32;
            min_v[axis] = min_v[axis].min(f);
            max_v[axis] = max_v[axis].max(f);
            bin.extend_from_slice(&f.to_le_bytes());
        }
    }
    let pos_byte_len = bin.len();
    for &[a, b, c] in &mesh.triangles {
        for idx in [a as u16, b as u16, c as u16] {
            bin.extend_from_slice(&idx.to_le_bytes());
        }
    }
    let idx_byte_len = bin.len() - pos_byte_len;
    while !bin.len().is_multiple_of(4) {
        bin.push(0);
    }

    let gltf_json = json!({
        "asset": {"version": "2.0", "generator": "fartapp-clean-room-mesh"},
        "scene": 0,
        "scenes": [{"nodes": [0]}],
        "nodes": [{"mesh": 0, "name": format!("fartflake_{}", mesh.preset_id)}],
        "meshes": [{"primitives": [{"attributes": {"POSITION": 0}, "indices": 1}]}],
        "buffers": [{"byteLength": bin.len()}],
        "bufferViews": [
            {"buffer": 0, "byteOffset": 0, "byteLength": pos_byte_len, "target": 34962},
            {"buffer": 0, "byteOffset": pos_byte_len, "byteLength": idx_byte_len, "target": 34963}
        ],
        "accessors": [
            {"bufferView": 0, "componentType": 5126, "count": mesh.vertices.len(), "type": "VEC3", "min": min_v, "max": max_v},
            {"bufferView": 1, "componentType": 5123, "count": mesh.triangles.len() * 3, "type": "SCALAR"}
        ]
    })
    .to_string();
    let mut json_bytes = gltf_json.into_bytes();
    while !json_bytes.len().is_multiple_of(4) {
        json_bytes.push(b' ');
    }

    let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
    let mut out = Vec::with_capacity(total_len);
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total_len as u32).to_le_bytes());
    out.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(&0x004E_4942_u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin);
    out
}

/// Export a dual-view (top XY + side XZ) orthographic verification SVG for a Fartflake mesh.
pub fn export_orthographic_svg(mesh: &FartflakeMesh) -> String {
    let mut top_lines = String::new();
    let mut side_lines = String::new();
    for &[a, b, c] in &mesh.triangles {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let p = mesh.vertices[u];
            let q = mesh.vertices[v];
            top_lines.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/>",
                p[0] * 1.8 + 100.0,
                p[1] * 1.8 + 100.0,
                q[0] * 1.8 + 100.0,
                q[1] * 1.8 + 100.0
            ));
            side_lines.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/>",
                p[0] * 1.8 + 300.0,
                100.0 - p[2] * 2.5,
                q[0] * 1.8 + 300.0,
                100.0 - q[2] * 2.5
            ));
        }
    }
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 200\" role=\"img\" aria-label=\"{}\">\
<rect width=\"400\" height=\"200\" fill=\"#0f172a\"/>\
<g stroke=\"#38bdf8\" stroke-width=\"1\">{top_lines}</g>\
<g stroke=\"#a78bfa\" stroke-width=\"1\">{side_lines}</g>\
</svg>",
        mesh.alt_text
    )
}

/// Compare two presets' Fartflake geometry and physical signatures.
pub fn compare_fartflakes_json(a: AcousticPreset, b: AcousticPreset) -> Result<String, String> {
    let ma = grow_fartflake(a, false)?;
    let mb = grow_fartflake(b, false)?;
    Ok(json!({
        "schema": ARTIFACT_PROJECTION_SCHEMA,
        "artifact_a": {
            "preset": ma.preset_id,
            "volume_mm3": ma.verification.signed_volume_mm3,
            "euler": ma.verification.euler_characteristic,
            "glb_sha256": ma.glb_sha256
        },
        "artifact_b": {
            "preset": mb.preset_id,
            "volume_mm3": mb.verification.signed_volume_mm3,
            "euler": mb.verification.euler_characteristic,
            "glb_sha256": mb.glb_sha256
        },
        "volume_ratio_b_over_a": mb.verification.signed_volume_mm3 / ma.verification.signed_volume_mm3.max(1e-12),
        "identical_geometry": ma.glb_sha256 == mb.glb_sha256
    })
    .to_string())
}

/// Render a privacy-linted local export card (`Witness`, `Ledger`, `Boundary`, `Postcard`).
pub fn render_export_card(
    kind: ExportCardKind,
    preset: AcousticPreset,
) -> Result<ExportCard, String> {
    let (morph, patch) = preset.build();
    let res = simulate_legacy(&morph.to_blowdown_config()?).map_err(|e| e.to_string())?;
    let digest = physics_digest(
        &patch.preset_id,
        res.elapsed_s,
        res.mass_out_kg,
        res.signature.stroke_length_m,
    )?;
    let subtitle = match kind {
        ExportCardKind::Witness => {
            format!("Witness {} | sha256 {}", patch.preset_id, &digest[..12])
        }
        ExportCardKind::Ledger => format!(
            "Conservation Ledger | mass_out={:.3e} kg | residual={:.1e}",
            res.mass_out_kg, res.ledgers.mass_residual_kg
        ),
        ExportCardKind::Boundary => format!(
            "Boundary | choked={} | L/D={:.1}",
            res.signature.choked_occurred,
            res.signature.formation_number.unwrap_or(0.0)
        ),
        ExportCardKind::Postcard => format!(
            "Postcard from F.A.R.T. Lab | {} | {:.4} s",
            patch.preset_id, res.elapsed_s
        ),
    };
    let alt_text = format!(
        "F.A.R.T. Lab {} export card for {}: {}. Nonclaim: verified continuum model, not empirical measurement.",
        kind.as_str(),
        patch.preset_id,
        subtitle
    );
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 640 240\" role=\"img\" aria-label=\"{alt_text}\">\
<rect width=\"640\" height=\"240\" rx=\"12\" fill=\"#0f172a\"/>\
<text x=\"28\" y=\"52\" fill=\"#f8fafc\" font-family=\"monospace\" font-size=\"22\">F.A.R.T. Lab — {kind_name}</text>\
<text x=\"28\" y=\"104\" fill=\"#7dd3fc\" font-family=\"monospace\" font-size=\"16\">{subtitle}</text>\
<text x=\"28\" y=\"156\" fill=\"#cbd5e1\" font-family=\"monospace\" font-size=\"13\">Model: continuum.coupled-blowdown | No empirical claim</text>\
<text x=\"28\" y=\"196\" fill=\"#94a3b8\" font-family=\"monospace\" font-size=\"12\">Digest: {short_digest}</text>\
</svg>",
        kind_name = kind.as_str(),
        short_digest = &digest[..16]
    );
    let privacy_lint_passed = privacy_lint(&svg) && privacy_lint(&alt_text);
    let svg_sha256 = sha256_hex(svg.as_bytes());
    Ok(ExportCard {
        schema: EXPORT_CARD_SCHEMA.to_owned(),
        kind,
        preset_id: patch.preset_id,
        alt_text,
        svg,
        privacy_lint_passed,
        svg_sha256,
    })
}

/// Automated privacy lint: rejects host paths, emails, and secrets in exported cards.
pub fn privacy_lint(text: &str) -> bool {
    let forbidden = [
        "C:\\",
        "/Users/",
        "/home/",
        "Bearer ",
        "@gmail.",
        "@outlook.",
        "AKIA",
    ];
    !forbidden.iter().any(|tok| text.contains(tok))
}

impl PlumeprintArtifact {
    /// JSON representation including `ArtifactProjectionProfile` metadata.
    pub fn to_json(&self) -> String {
        json!({
            "schema": ARTIFACT_PROJECTION_SCHEMA,
            "artifact_kind": "plumeprint_2d",
            "preset_id": self.preset_id,
            "source_physics_digest": self.source_physics_digest,
            "vertex_count": self.contour.len(),
            "alt_text": self.alt_text,
            "svg_sha256": self.svg_sha256,
            "nonclaim": "deterministic 2D geometric projection of verified scalars, not 3D CFD"
        })
        .to_string()
    }
}

impl FartflakeMesh {
    /// JSON representation including manifold verification checks.
    pub fn to_json(&self) -> String {
        json!({
            "schema": ARTIFACT_PROJECTION_SCHEMA,
            "artifact_kind": "fartflake_3d_manifold",
            "preset_id": self.preset_id,
            "source_physics_digest": self.source_physics_digest,
            "flat_fallback": self.flat_fallback,
            "verification": {
                "vertex_count": self.verification.vertex_count,
                "edge_count": self.verification.edge_count,
                "face_count": self.verification.face_count,
                "euler_characteristic": self.verification.euler_characteristic,
                "watertight_manifold": self.verification.watertight_manifold,
                "signed_volume_mm3": self.verification.signed_volume_mm3,
                "verified": self.verification.verified
            },
            "alt_text": self.alt_text,
            "glb_sha256": self.glb_sha256,
            "nonclaim": "clean-room 3D geometric projection of verified blowdown scalars"
        })
        .to_string()
    }
}

impl ExportCard {
    /// JSON metadata representation.
    pub fn to_json(&self) -> String {
        json!({
            "schema": self.schema,
            "kind": self.kind.as_str(),
            "preset_id": self.preset_id,
            "alt_text": self.alt_text,
            "privacy_lint_passed": self.privacy_lint_passed,
            "svg_sha256": self.svg_sha256
        })
        .to_string()
    }
}

/// Atomically publish artifact bytes (SVG/STL/GLB) with no-clobber default.
pub fn write_artifact_atomic(dest: &Path, bytes: &[u8], force: bool) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(dest) {
        if meta.is_dir() {
            return Err("destination is a directory".to_owned());
        }
        if !force {
            return Err("destination already exists (use --force to replace)".to_owned());
        }
    }
    let parent = dest
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    let dig = sha256_hex(bytes);
    let tmp = parent.join(format!(
        ".fart-art-{}-{}.tmp",
        std::process::id(),
        &dig[..12]
    ));
    let res = (|| -> Result<(), String> {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| e.to_string())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        if force {
            fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
        } else {
            fs::hard_link(&tmp, dest).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tmp);
        }
        Ok(())
    })();
    if res.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    res
}

fn render_terminal_glyph(r_outer: f64, r_inner: f64, choked: bool) -> String {
    let mut out = String::new();
    let ch = if choked { '#' } else { '*' };
    for row in -5..=5 {
        for col in -10..=10 {
            let x = (col as f64) * 9.0;
            let y = (row as f64) * 18.0;
            let r = (x * x + y * y).sqrt();
            let ang = y.atan2(x);
            let boundary =
                0.5 * (r_outer + r_inner) + 0.5 * (r_outer - r_inner) * (6.0 * ang).cos();
            if r < 12.0 {
                out.push('O');
            } else if r <= boundary {
                out.push(ch);
            } else {
                out.push(' ');
            }
        }
        out.push('\n');
    }
    out
}

fn physics_digest(id: &str, elapsed: f64, mass_out: f64, stroke: f64) -> Result<String, String> {
    let val = json!({
        "preset_id": id,
        "elapsed_s": elapsed,
        "mass_out_kg": mass_out,
        "stroke_length_m": stroke
    });
    let canon = to_canonical_json(&val).map_err(|_| "canonicalize failed")?;
    Ok(sha256_hex(canon.as_bytes()))
}

fn sha256_hex(bytes: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(bytes);
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}
