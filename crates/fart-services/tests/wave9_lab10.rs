//! Service tests for Wave 9: field benchmarks, Bernstein quadrature certificate,
//! C-ABI contract, bounded ML surrogate, Explorer/Lab/Research depth views,
//! `fart doctor`, `fart config` completions/manpage, and TUF anti-rollback verifier.

use fart_services::lab10::{
    DepthView, RiemannFlux, field_abi_contract_json, field_benchmark_json, generate_config_asset,
    parse_ed25519_pubkey_hex, quadrature_certificate_json, render_depth_view, run_doctor_json,
    sign_tuf_update_bundle, surrogate_card_json, surrogate_predict_json, verify_tuf_update_bundle,
    verify_tuf_update_bundle_with_keys,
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

    // TUF verifier requires cryptographic Ed25519 signatures against pinned keys,
    // plus role links, anti-rollback floor, expiry, and SHA-256 digest checks.
    let payload = b"signed-release-tarball";
    let mut h = Sha256::new();
    h.update(payload);
    let sha: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
    let targets = format!(r#"{{"expires_tick":100,"sha256":"{sha}","version":2}}"#);
    let targets_sha: String = Sha256::digest(targets.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let snapshot =
        format!(r#"{{"expires_tick":100,"targets_sha256":"{targets_sha}","version":2}}"#);
    let snapshot_sha: String = Sha256::digest(snapshot.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    let unsigned_meta = format!(
        r#"{{"root":{{"expires_tick":100,"version":1}},"timestamp":{{"expires_tick":100,"snapshot_sha256":"{snapshot_sha}","version":2}},"snapshot":{snapshot},"targets":{targets}}}"#
    );
    // Unsigned digest-valid bundle MUST be refused.
    assert!(verify_tuf_update_bundle(&unsigned_meta, payload, 2, 50).is_err());

    let seed_a = *b"test-ed25519-pinned-key-seed-001";
    let seed_b = *b"test-ed25519-unknown-key-seed002";
    let (signed_meta, pub_a_hex, _) =
        sign_tuf_update_bundle(&unsigned_meta, &seed_a).expect("sign a");
    let (_, pub_b_hex, _) = sign_tuf_update_bundle(&unsigned_meta, &seed_b).expect("sign b");
    let pin_a = parse_ed25519_pubkey_hex(&pub_a_hex).expect("parse a");
    let pin_b = parse_ed25519_pubkey_hex(&pub_b_hex).expect("parse b");

    // 1. Valid signature against pinned key succeeds with cryptographic_signatures_verified=true.
    let ok = verify_tuf_update_bundle_with_keys(
        &signed_meta,
        payload,
        2,
        50,
        std::slice::from_ref(&pin_a),
    )
    .expect("tuf ok");
    assert!(ok.contains("\"verified\":true"));
    assert!(ok.contains("\"cryptographic_signatures_verified\":true"));

    // 2. Unpinned/unknown key MUST be refused even though bundle is digest-valid and validly signed by A.
    assert!(verify_tuf_update_bundle(&signed_meta, payload, 2, 50).is_err());
    assert!(verify_tuf_update_bundle_with_keys(&signed_meta, payload, 2, 50, &[pin_b]).is_err());
    assert!(verify_tuf_update_bundle_with_keys(&signed_meta, payload, 2, 50, &[]).is_err());

    // 3. Tampered signature MUST be refused.
    let mut parsed_sig: serde_json::Value = serde_json::from_str(&signed_meta).unwrap();
    let orig_sig = parsed_sig["signatures"][0]["sig"]
        .as_str()
        .unwrap()
        .to_owned();
    let flipped = if let Some(rest) = orig_sig.strip_prefix('0') {
        format!("1{rest}")
    } else {
        format!("0{}", &orig_sig[1..])
    };
    parsed_sig["signatures"][0]["sig"] = serde_json::Value::String(flipped);
    assert!(
        verify_tuf_update_bundle_with_keys(
            &parsed_sig.to_string(),
            payload,
            2,
            50,
            std::slice::from_ref(&pin_a),
        )
        .is_err()
    );

    // 4. Tampered payload, rollback, expiry, missing roles, and severed links all fail.
    assert!(
        verify_tuf_update_bundle_with_keys(
            &signed_meta,
            b"tampered",
            2,
            50,
            std::slice::from_ref(&pin_a),
        )
        .is_err()
    );
    assert!(
        verify_tuf_update_bundle_with_keys(
            &signed_meta,
            payload,
            3,
            50,
            std::slice::from_ref(&pin_a),
        )
        .is_err()
    );
    assert!(
        verify_tuf_update_bundle_with_keys(
            &signed_meta,
            payload,
            2,
            100,
            std::slice::from_ref(&pin_a),
        )
        .is_err()
    );
    assert!(
        verify_tuf_update_bundle_with_keys(
            &signed_meta,
            payload,
            2,
            101,
            std::slice::from_ref(&pin_a),
        )
        .is_err()
    );
    assert!(
        verify_tuf_update_bundle_with_keys("{}", payload, 1, 1, std::slice::from_ref(&pin_a))
            .is_err()
    );
    let severed = format!(
        r#"{{"root":{{"version":1}},"timestamp":{{"version":2,"expires_tick":100}},"snapshot":{{"version":2}},"targets":{{"version":2,"sha256":"{sha}"}}}}"#
    );
    let (signed_severed, _, _) = sign_tuf_update_bundle(&severed, &seed_a).expect("sign severed");
    assert!(verify_tuf_update_bundle_with_keys(&signed_severed, payload, 2, 50, &[pin_a]).is_err());
    assert!(parse_ed25519_pubkey_hex("zzzz").is_err());
}
