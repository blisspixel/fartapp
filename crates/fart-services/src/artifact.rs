//! v0.15–v0.16 Plumeprint 2D fingerprints, clean-room 3D watertight manifold
//! Fartflake mesh generator (STL, glTF 2.0 GLB, orthographic verification SVG),
//! and privacy-linted local export cards (`Witness`, `Ledger`, `Boundary`,
//! `Postcard`) with mandatory alt text and open SVG collateral manifests.

use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

static ATOMIC_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

fn xml_escape(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            c => out.push(c),
        }
    }
    out
}

fn stl_safe_token(input: &str) -> String {
    let clean: String = input
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    if clean.is_empty() {
        "mesh".to_owned()
    } else {
        clean
    }
}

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
    let accent = if res.signature.choked_occurred {
        "#E6B85C"
    } else {
        "#58D6D0"
    };
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"200\" height=\"200\" viewBox=\"0 0 200 200\" role=\"img\" aria-label=\"{alt}\">\
<title>Plumeprint {id}</title>\
<rect width=\"200\" height=\"200\" fill=\"#0B0F12\"/>\
<g stroke=\"#1E293B\" stroke-width=\"0.75\" fill=\"none\">\
<circle cx=\"100\" cy=\"100\" r=\"30\"/><circle cx=\"100\" cy=\"100\" r=\"60\"/><circle cx=\"100\" cy=\"100\" r=\"90\"/>\
<line x1=\"10\" y1=\"100\" x2=\"190\" y2=\"100\"/><line x1=\"100\" y1=\"10\" x2=\"100\" y2=\"190\"/>\
</g>\
<polygon points=\"{points_attr}\" fill=\"{accent}\" fill-opacity=\"0.30\" stroke=\"{accent}\" stroke-width=\"2\"/>\
<circle cx=\"100\" cy=\"100\" r=\"3.5\" fill=\"#F2EEE6\"/>\
<text x=\"8\" y=\"192\" fill=\"#94A3B8\" font-family=\"monospace\" font-size=\"8\">{id} | {short}</text>\
</svg>",
        alt = xml_escape(&alt_text),
        id = xml_escape(&patch.preset_id),
        short = &source_physics_digest[..8]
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
    let solid_name = stl_safe_token(&mesh.preset_id);
    let mut out = format!("solid fartflake_{solid_name}\n");
    for &[a, b, c] in &mesh.triangles {
        let (Some(&va), Some(&vb), Some(&vc)) = (
            mesh.vertices.get(a),
            mesh.vertices.get(b),
            mesh.vertices.get(c),
        ) else {
            continue;
        };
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
    out.push_str(&format!("endsolid fartflake_{solid_name}\n"));
    out
}

/// Export a `FartflakeMesh` as a valid binary glTF 2.0 (`.glb`) container
/// (magic `glTF`, version 2, padded JSON + BIN chunks, zero external crates).
pub fn export_glb(mesh: &FartflakeMesh) -> Vec<u8> {
    let mut bin = Vec::new();
    let mut min_v = if mesh.vertices.is_empty() {
        [0.0_f32; 3]
    } else {
        [f32::INFINITY; 3]
    };
    let mut max_v = if mesh.vertices.is_empty() {
        [0.0_f32; 3]
    } else {
        [f32::NEG_INFINITY; 3]
    };
    let max_verts = mesh.vertices.len().min(usize::from(u16::MAX));
    for v in &mesh.vertices[..max_verts] {
        for axis in 0..3 {
            let f = v[axis] as f32;
            min_v[axis] = min_v[axis].min(f);
            max_v[axis] = max_v[axis].max(f);
            bin.extend_from_slice(&f.to_le_bytes());
        }
    }
    let pos_byte_len = bin.len();
    let mut valid_tris = 0usize;
    for &[a, b, c] in &mesh.triangles {
        if a < max_verts
            && b < max_verts
            && c < max_verts
            && let (Ok(ia), Ok(ib), Ok(ic)) = (u16::try_from(a), u16::try_from(b), u16::try_from(c))
        {
            for idx in [ia, ib, ic] {
                bin.extend_from_slice(&idx.to_le_bytes());
            }
            valid_tris += 1;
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
            {"bufferView": 0, "componentType": 5126, "count": max_verts, "type": "VEC3", "min": min_v, "max": max_v},
            {"bufferView": 1, "componentType": 5123, "count": valid_tris * 3, "type": "SCALAR"}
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
    out.extend_from_slice(&u32::try_from(total_len).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(
        &u32::try_from(json_bytes.len())
            .unwrap_or(u32::MAX)
            .to_le_bytes(),
    );
    out.extend_from_slice(&0x4E4F_534A_u32.to_le_bytes()); // "JSON"
    out.extend_from_slice(&json_bytes);
    out.extend_from_slice(&u32::try_from(bin.len()).unwrap_or(u32::MAX).to_le_bytes());
    out.extend_from_slice(&0x004E_4942_u32.to_le_bytes()); // "BIN\0"
    out.extend_from_slice(&bin);
    out
}

/// Export a dual-view (top XY + side XZ) orthographic verification SVG for a Fartflake mesh.
pub fn export_orthographic_svg(mesh: &FartflakeMesh) -> String {
    let mut seen = std::collections::BTreeSet::<(usize, usize)>::new();
    let mut top_lines = String::new();
    let mut side_lines = String::new();
    for &[a, b, c] in &mesh.triangles {
        for (u, v) in [(a, b), (b, c), (c, a)] {
            let edge = if u < v { (u, v) } else { (v, u) };
            if !seen.insert(edge) {
                continue;
            }
            let (Some(&p), Some(&q)) = (mesh.vertices.get(u), mesh.vertices.get(v)) else {
                continue;
            };
            top_lines.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/>",
                p[0] * 1.7 + 100.0,
                p[1] * 1.7 + 100.0,
                q[0] * 1.7 + 100.0,
                q[1] * 1.7 + 100.0
            ));
            side_lines.push_str(&format!(
                "<line x1=\"{:.1}\" y1=\"{:.1}\" x2=\"{:.1}\" y2=\"{:.1}\"/>",
                p[0] * 1.7 + 300.0,
                100.0 - p[2] * 2.4,
                q[0] * 1.7 + 300.0,
                100.0 - q[2] * 2.4
            ));
        }
    }
    let status = if mesh.verification.watertight_manifold {
        "WATERTIGHT"
    } else {
        "OPEN"
    };
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"400\" height=\"200\" viewBox=\"0 0 400 200\" role=\"img\" aria-label=\"{}\">\
<title>Fartflake Orthographic Projection</title>\
<rect width=\"400\" height=\"200\" fill=\"#0B0F12\"/>\
<line x1=\"200\" y1=\"16\" x2=\"200\" y2=\"178\" stroke=\"#34414A\" stroke-width=\"1\"/>\
<text x=\"12\" y=\"14\" fill=\"#94A3B8\" font-family=\"monospace\" font-size=\"9\">TOP (XY)</text>\
<text x=\"212\" y=\"14\" fill=\"#94A3B8\" font-family=\"monospace\" font-size=\"9\">SIDE (XZ)</text>\
<g stroke=\"#58D6D0\" stroke-width=\"1\">{top_lines}</g>\
<g stroke=\"#E6B85C\" stroke-width=\"1\">{side_lines}</g>\
<text x=\"12\" y=\"193\" fill=\"#CBD5E1\" font-family=\"monospace\" font-size=\"8.5\">V={} E={} F={}  chi={}  Vol={:.1} mm^3  {status}</text>\
</svg>",
        xml_escape(&mesh.alt_text),
        mesh.verification.vertex_count,
        mesh.verification.edge_count,
        mesh.verification.face_count,
        mesh.verification.euler_characteristic,
        mesh.verification.signed_volume_mm3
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
    let (title_label, accent, line1, line2) = match kind {
        ExportCardKind::Witness => (
            "Witness Card",
            "#58D6D0",
            format!(
                "Preset: {} | Elapsed: {:.4} s",
                patch.preset_id, res.elapsed_s
            ),
            format!("Witness SHA-256: {}", &digest[..16]),
        ),
        ExportCardKind::Ledger => (
            "Conservation Ledger",
            "#58D6D0",
            format!("Mass discharged: {:.3e} kg", res.mass_out_kg),
            format!(
                "Mass residual: {:.1e} kg (closed)",
                res.ledgers.mass_residual_kg
            ),
        ),
        ExportCardKind::Boundary => (
            "Regime Boundary",
            "#E6B85C",
            format!(
                "Choked: {} | Formation L/D: {:.1}",
                res.signature.choked_occurred,
                res.signature.formation_number.unwrap_or(0.0)
            ),
            format!(
                "Preset: {} | Elapsed: {:.4} s",
                patch.preset_id, res.elapsed_s
            ),
        ),
        ExportCardKind::Postcard => (
            "Lab Postcard",
            "#E6B85C",
            format!("Postcard from F.A.R.T. Lab — {}", patch.preset_id),
            format!(
                "Verified duration: {:.4} s | Mass: {:.3e} kg",
                res.elapsed_s, res.mass_out_kg
            ),
        ),
    };
    let subtitle = format!("{line1} | {line2}");
    let alt_text = format!(
        "F.A.R.T. Lab {} export card for {}: {}. Nonclaim: verified continuum model, not empirical measurement.",
        kind.as_str(),
        patch.preset_id,
        subtitle
    );
    let svg = format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"640\" height=\"240\" viewBox=\"0 0 640 240\" role=\"img\" aria-label=\"{alt}\">\
<title>F.A.R.T. Lab - {title_label}</title>\
<rect width=\"640\" height=\"240\" rx=\"12\" fill=\"#0B0F12\" stroke=\"#34414A\" stroke-width=\"1.5\"/>\
<rect x=\"0\" y=\"0\" width=\"8\" height=\"240\" rx=\"4\" fill=\"{accent}\"/>\
<text x=\"32\" y=\"48\" fill=\"#F2EEE6\" font-family=\"monospace\" font-size=\"21\" font-weight=\"bold\">F.A.R.T. Lab — {title_label}</text>\
<text x=\"32\" y=\"88\" fill=\"{accent}\" font-family=\"monospace\" font-size=\"14\">{l1}</text>\
<text x=\"32\" y=\"114\" fill=\"#CBD5E1\" font-family=\"monospace\" font-size=\"14\">{l2}</text>\
<text x=\"32\" y=\"158\" fill=\"#94A3B8\" font-family=\"monospace\" font-size=\"12\">Model: continuum.quasi-steady-coupled-blowdown</text>\
<text x=\"32\" y=\"180\" fill=\"#94A3B8\" font-family=\"monospace\" font-size=\"12\">Nonclaim: verified software account, not empirical bio data</text>\
<text x=\"32\" y=\"212\" fill=\"#64748B\" font-family=\"monospace\" font-size=\"11\">Digest: {short_digest}  |  Schema: {EXPORT_CARD_SCHEMA}</text>\
<g transform=\"translate(560,115)\" fill=\"none\" stroke=\"{accent}\" stroke-opacity=\"0.55\" stroke-width=\"1.5\">\
<circle r=\"42\" stroke=\"#34414A\"/><circle r=\"24\" stroke-dasharray=\"3 3\"/><circle r=\"4\" fill=\"#F2EEE6\"/>\
</g>\
</svg>",
        alt = xml_escape(&alt_text),
        l1 = xml_escape(&line1),
        l2 = xml_escape(&line2),
        short_digest = &digest[..16]
    );
    let privacy_lint_passed = privacy_lint(&svg) && privacy_lint(&alt_text);
    if !privacy_lint_passed {
        return Err(
            "export card refused: privacy lint detected forbidden host path, email, or secret"
                .to_owned(),
        );
    }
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

/// Automated case-insensitive privacy lint: rejects host paths, URIs, emails,
/// and token-bounded credential patterns without false-positiving on words like `"task-1"`.
pub fn privacy_lint(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    let forbidden = [
        "/users/",
        "/home/",
        "/root/",
        "/tmp/",
        "/var/",
        "/etc/",
        "\\\\",
        "file://",
        "bearer ",
        "basic ",
        "@gmail.",
        "@outlook.",
        "@proton.",
        "ghp_",
        "gho_",
        "ghs_",
        "ghu_",
        "ghr_",
        "github_pat_",
        "-----begin ",
    ];
    if forbidden.iter().any(|tok| lower.contains(tok)) {
        return false;
    }
    let bytes = lower.as_bytes();
    // Reject Windows drive paths (`c:\` / `c:/`) at non-alphanumeric boundaries.
    for i in 0..bytes.len().saturating_sub(2) {
        if bytes[i].is_ascii_alphabetic()
            && bytes[i + 1] == b':'
            && (bytes[i + 2] == b'\\' || bytes[i + 2] == b'/')
            && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric())
        {
            return false;
        }
    }
    // Token-bounded checks for AWS `AKIA...`/`ASIA...` and `sk-...` API keys (won't match `task-1`).
    for (pat, min_tail) in [("akia", 8usize), ("asia", 8usize), ("sk-", 12usize)] {
        let mut start = 0;
        while let Some(pos) = lower[start..].find(pat) {
            let abs = start + pos;
            let boundary_ok = abs == 0 || !bytes[abs - 1].is_ascii_alphanumeric();
            let tail_len = bytes[abs + pat.len()..]
                .iter()
                .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_' || **b == b'-')
                .count();
            if boundary_ok && tail_len >= min_tail {
                return false;
            }
            start = abs + pat.len();
        }
    }
    true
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

/// Atomically publish artifact bytes (SVG/STL/GLB) with no-clobber default,
/// collision-free per-call temp filename, and safe cleanup of only owned temps.
pub fn write_artifact_atomic(dest: &Path, bytes: &[u8], force: bool) -> Result<(), String> {
    let raw = dest.to_string_lossy();
    if dest.as_os_str().is_empty()
        || dest.file_name().is_none()
        || raw.ends_with('/')
        || raw.ends_with('\\')
    {
        return Err("invalid destination file path".to_owned());
    }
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
    let pid = std::process::id();
    let mut tmp = parent.join(".fart-art-tmp");
    let mut created = false;
    let res = (|| -> Result<(), String> {
        let mut opts = OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f_opt = None;
        for _ in 0..16 {
            let seq = ATOMIC_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.subsec_nanos())
                .unwrap_or(0);
            tmp = parent.join(format!(
                ".fart-art-{pid}-{seq}-{nanos:09x}-{}.tmp",
                &dig[..12]
            ));
            match opts.open(&tmp) {
                Ok(f) => {
                    f_opt = Some(f);
                    created = true;
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
        let mut f =
            f_opt.ok_or_else(|| "failed to allocate unique temporary artifact path".to_owned())?;
        f.write_all(bytes).map_err(|e| e.to_string())?;
        f.sync_all().map_err(|e| e.to_string())?;
        drop(f);
        if force {
            #[cfg(windows)]
            {
                let mut last_err = None;
                for attempt in 0..16u64 {
                    match fs::rename(&tmp, dest) {
                        Ok(()) => {
                            last_err = None;
                            break;
                        }
                        Err(e)
                            if (e.kind() == std::io::ErrorKind::PermissionDenied
                                || matches!(e.raw_os_error(), Some(5 | 32 | 33)))
                                && attempt < 15 =>
                        {
                            last_err = Some(e);
                            std::thread::sleep(std::time::Duration::from_millis(
                                15 * (attempt + 1),
                            ));
                        }
                        Err(e) => return Err(e.to_string()),
                    }
                }
                if let Some(e) = last_err {
                    return Err(e.to_string());
                }
            }
            #[cfg(not(windows))]
            fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
            created = false;
        } else {
            fs::hard_link(&tmp, dest).map_err(|e| e.to_string())?;
            let _ = fs::remove_file(&tmp);
            created = false;
        }
        Ok(())
    })();
    if res.is_err() && created {
        let _ = fs::remove_file(&tmp);
    }
    res
}

fn render_terminal_glyph(r_outer: f64, r_inner: f64, choked: bool) -> String {
    let mut out = String::new();
    let extent = r_outer.max(1.0) * 1.05;
    let inner_ch = if choked { '#' } else { '*' };
    for row in -5..=5 {
        for col in -10..=10 {
            if row == 0 && col == 0 {
                out.push('O');
                continue;
            }
            let x = (col as f64 / 10.0) * extent;
            let y = (row as f64 / 5.0) * extent;
            let r = (x * x + y * y).sqrt();
            let ang = y.atan2(x);
            let boundary =
                0.5 * (r_outer + r_inner) + 0.5 * (r_outer - r_inner) * (6.0 * ang).cos();
            if r <= r_inner * 0.65 {
                out.push(inner_ch);
            } else if r <= boundary * 0.85 {
                out.push('+');
            } else if r <= boundary {
                out.push('.');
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
