//! Wave 12 ratification tests: capability-driven inspection without fake zeros
//! or sentinel Earth fields, Draft 2020-12 schema corpus integrity, and C-ABI
//! reference presence.

use std::fs;
use std::path::Path;

use fart_services::capability::{LawContextRef, inspect_capabilities};
use serde_json::Value;

#[test]
fn capability_inspection_never_emits_fake_earth_sentinels_and_schemas_parse() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");

    // Non-Earth / no-occurrence law contexts must never emit fake Earth discharge fields.
    for (id, ver) in [
        ("conformance.relation.atemporal", "v0alpha1"),
        ("conformance.no-occurrence", "v0alpha1"),
    ] {
        let ctx = LawContextRef::new(id, ver).unwrap();
        let v = inspect_capabilities(&ctx);
        let raw = v.to_string();
        assert_eq!(v["schema"], "fart.capability-service-report/v1");
        assert!(!raw.contains("earth_discharge_extension"));
        assert!(!raw.contains("aperture_area_m2"));
    }

    // All 6 Draft 2020-12 schemas parse cleanly.
    for name in [
        "capability-report.v1.schema.json",
        "rp1-reference.v1.schema.json",
        "lab-record.v1.schema.json",
        "catalog-registration.v1.schema.json",
        "play-session.v1.schema.json",
        "agent-mcp-a2a.v1.schema.json",
    ] {
        let p = root.join("testdata/schemas").join(name);
        let v: Value = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap();
        assert_eq!(v["$schema"], "https://json-schema.org/draft/2020-12/schema");
    }

    // Real C11 C-ABI reference source and CMakeLists exist alongside include/fart_field_cabi.h.
    assert!(root.join("include/fart_field_cabi.h").is_file());
    assert!(root.join("native/kokkos/fart_field_cabi_ref.c").is_file());
    assert!(root.join("native/kokkos/CMakeLists.txt").is_file());
}
