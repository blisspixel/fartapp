//! Service tests for Wave 9: field benchmarks, Bernstein quadrature certificate,
//! C-ABI contract, bounded ML surrogate, Explorer/Lab/Research depth views,
//! `fart doctor`, `fart config` completions/manpage, and TUF anti-rollback verifier.

use fart_services::lab10::{
    DepthView, RiemannFlux, field_abi_contract_json, field_benchmark_json, generate_config_asset,
    quadrature_certificate_json, render_depth_view, run_doctor_json, surrogate_card_json,
    surrogate_predict_json, verify_tuf_update_bundle,
};
use sha2::{Digest, Sha256};

#[test]
fn wave9_field_surrogate_depth_views_doctor_config_and_tuf_verify() {
    let sod = field_benchmark_json("sod-shock-tube", RiemannFlux::Hllc).expect("sod");
    assert!(sod.contains("\"passed\":true"));
    let cert = quadrature_certificate_json(15.0, 7).expect("cert");
    assert!(cert.contains("Trefethen"));
    assert!(field_abi_contract_json().contains("fart_field_cabi.h"));

    let card = surrogate_card_json();
    assert!(card.contains("surrogate.isothermal-tau-rational/v1"));
    assert!(surrogate_predict_json(0.95, 1.4).contains("in_domain"));
    assert!(surrogate_predict_json(0.10, 1.4).contains("out_of_distribution_refused"));

    for (name, view) in [
        ("explorer", DepthView::Explorer),
        ("lab", DepthView::Lab),
        ("research", DepthView::Research),
    ] {
        assert_eq!(DepthView::parse(name), Some(view));
        let rendered = render_depth_view(view).expect("view");
        assert!(!rendered.is_empty());
    }
    assert!(DepthView::parse("bogus").is_none());

    let doc = run_doctor_json();
    assert!(doc.contains("\"healthy\":true"));

    for asset in ["show", "bash", "zsh", "fish", "powershell", "manpage"] {
        assert!(!generate_config_asset(asset).unwrap().is_empty());
    }
    assert!(generate_config_asset("bad").is_err());

    // TUF verifier passes valid bundle and catches rollback, expiry, missing role, and digest tampering.
    let payload = b"signed-release-tarball";
    let mut h = Sha256::new();
    h.update(payload);
    let sha: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let meta = format!(
        r#"{{"root":{{"version":1}},"timestamp":{{"expires_tick":100}},"snapshot":{{"version":2}},"targets":{{"version":2,"sha256":"{sha}"}}}}"#
    );
    let ok = verify_tuf_update_bundle(&meta, payload, 2, 50).expect("tuf ok");
    assert!(ok.contains("\"verified\":true"));
    assert!(verify_tuf_update_bundle(&meta, payload, 3, 50).is_err()); // rollback
    assert!(verify_tuf_update_bundle(&meta, payload, 2, 101).is_err()); // expired
    assert!(verify_tuf_update_bundle(&meta, b"tampered", 2, 50).is_err()); // digest mismatch
    assert!(verify_tuf_update_bundle("{}", payload, 1, 1).is_err()); // missing roles
}
