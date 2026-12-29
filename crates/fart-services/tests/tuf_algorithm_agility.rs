//! Offline qualification tests for algorithm-agile TUF v2 metadata, SHA-384/SHA-512
//! digest agility, FIPS 204 ML-DSA-87 wire/policy readiness, TLS 1.3 minimum
//! enforcement, and TUF Section 5.3 atomic offline root rotation (`#139`).

use fart_services::ed25519::derive_public_key;
use fart_services::lab10::sign_tuf_update_bundle;
use fart_services::tuf_agile::{
    ML_DSA_87_PUBLIC_KEY_BYTES, ML_DSA_87_SIGNATURE_BYTES, MlDsa87Verifier, NativeMlDsa87Verifier,
    TUF_BUNDLE_V2_SCHEMA, TUF_ROOT_V2_SCHEMA, TufDigestAlg, TufSigSuite, TufSuitePolicy,
    TufTrustState, UnavailableMlDsa87Verifier, canonical_bundle_v2_signing_payload,
    canonical_root_v2_signing_payload, default_ml_dsa_87_verifier, derive_ml_dsa_87_public_key,
    key_id_for_raw_pubkey, parse_ed25519_seed_hex, sign_v2_payload_ed25519,
    sign_v2_payload_ml_dsa_87, tuf_agility_policy_json, verify_root_rotation_chain,
    verify_root_rotation_chain_default, verify_tuf_agile_bundle, verify_tuf_agile_bundle_default,
    verify_tuf_agile_bundle_reader, verify_tuf_agile_bundle_reader_default,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256, Sha512};

fn hex_lower(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Deterministic test-only stand-in for a future audited FIPS 204 ML-DSA-87 backend.
///
/// Proves the full 2,592-byte pubkey / 4,627-byte signature wire format, threshold
/// accounting, dual-root rotation, and negative controls without inventing custom
/// lattice cryptography or claiming production PQ verification.
struct TestMlDsa87Double;

impl TestMlDsa87Double {
    fn pubkey_from_label(label: &[u8]) -> [u8; ML_DSA_87_PUBLIC_KEY_BYTES] {
        let mut out = [0_u8; ML_DSA_87_PUBLIC_KEY_BYTES];
        let mut offset = 0usize;
        let mut counter = 0_u32;
        while offset < out.len() {
            let mut h = Sha512::new();
            h.update(b"test-mldsa87-pk:");
            h.update(label);
            h.update(counter.to_le_bytes());
            let block = h.finalize();
            let take = (out.len() - offset).min(block.len());
            out[offset..offset + take].copy_from_slice(&block[..take]);
            offset += take;
            counter += 1;
        }
        out
    }

    fn sign_deterministic(
        pubkey: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES],
        msg: &[u8],
    ) -> [u8; ML_DSA_87_SIGNATURE_BYTES] {
        let mut out = [0_u8; ML_DSA_87_SIGNATURE_BYTES];
        let mut offset = 0usize;
        let mut counter = 0_u32;
        while offset < out.len() {
            let mut h = Sha512::new();
            h.update(b"test-mldsa87-sig:");
            h.update(pubkey);
            h.update(msg);
            h.update(counter.to_le_bytes());
            let block = h.finalize();
            let take = (out.len() - offset).min(block.len());
            out[offset..offset + take].copy_from_slice(&block[..take]);
            offset += take;
            counter += 1;
        }
        out
    }

    fn sig_entry(pubkey: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES], msg: &[u8]) -> Value {
        let sig = Self::sign_deterministic(pubkey, msg);
        json!({
            "key_id": key_id_for_raw_pubkey(pubkey),
            "suite": TufSigSuite::MlDsa87.as_str(),
            "sig": hex_lower(&sig),
        })
    }
}

impl MlDsa87Verifier for TestMlDsa87Double {
    fn backend_status(&self) -> &'static str {
        "test-only-deterministic-double"
    }

    fn verify_ml_dsa_87(
        &self,
        pubkey: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES],
        msg: &[u8],
        sig: &[u8; ML_DSA_87_SIGNATURE_BYTES],
    ) -> Result<bool, String> {
        Ok(&Self::sign_deterministic(pubkey, msg) == sig)
    }
}

fn ed_key_entry(seed: &[u8; 32]) -> Value {
    let pk = derive_public_key(seed);
    json!({
        "key_id": key_id_for_raw_pubkey(&pk),
        "suite": "ed25519",
        "pubkey": hex_lower(&pk),
    })
}

fn pq_key_entry(pk: &[u8; ML_DSA_87_PUBLIC_KEY_BYTES]) -> Value {
    json!({
        "key_id": key_id_for_raw_pubkey(pk),
        "suite": "ml-dsa-87",
        "pubkey": hex_lower(pk),
    })
}

fn make_root_doc(
    version: u64,
    expires_tick: u64,
    suite_policy: &str,
    min_digest_bits: u16,
    threshold: usize,
    keys: Vec<Value>,
) -> Value {
    json!({
        "schema": TUF_ROOT_V2_SCHEMA,
        "version": version,
        "expires_tick": expires_tick,
        "suite_policy": suite_policy,
        "min_digest_bits": min_digest_bits,
        "min_tls_version": "1.3",
        "threshold": threshold,
        "keys": keys,
    })
}

fn attach_sigs(mut doc: Value, sigs: Vec<Value>) -> String {
    doc.as_object_mut()
        .expect("object")
        .insert("signatures".to_owned(), Value::Array(sigs));
    doc.to_string()
}

fn make_v2_bundle(
    root_version: u64,
    role_version: u64,
    expires_tick: u64,
    payload: &[u8],
    digests: &[TufDigestAlg],
) -> Value {
    let build_hashes = |bytes: &[u8]| -> Value {
        let mut map = serde_json::Map::new();
        for &alg in digests {
            map.insert(
                alg.as_str().to_owned(),
                Value::String(alg.digest_hex(bytes)),
            );
        }
        Value::Object(map)
    };
    let targets = json!({
        "version": role_version,
        "expires_tick": expires_tick,
        "hashes": build_hashes(payload),
    });
    let targets_canon = serde_json_canonicalizer::to_string(&targets).expect("canon targets");
    let snapshot = json!({
        "version": role_version,
        "expires_tick": expires_tick,
        "targets_hashes": build_hashes(targets_canon.as_bytes()),
    });
    let snap_canon = serde_json_canonicalizer::to_string(&snapshot).expect("canon snapshot");
    let timestamp = json!({
        "version": role_version,
        "expires_tick": expires_tick,
        "snapshot_hashes": build_hashes(snap_canon.as_bytes()),
    });
    json!({
        "schema": TUF_BUNDLE_V2_SCHEMA,
        "min_tls_version": "1.3",
        "root": { "version": root_version, "expires_tick": expires_tick },
        "timestamp": timestamp,
        "snapshot": snapshot,
        "targets": targets,
    })
}

fn make_v1_bundle(payload: &[u8], seed: &[u8; 32], version: u64, expires_tick: u64) -> String {
    let sha = hex_lower(&Sha256::digest(payload));
    let targets =
        format!(r#"{{"expires_tick":{expires_tick},"sha256":"{sha}","version":{version}}}"#);
    let targets_sha = hex_lower(&Sha256::digest(targets.as_bytes()));
    let snapshot = format!(
        r#"{{"expires_tick":{expires_tick},"targets_sha256":"{targets_sha}","version":{version}}}"#
    );
    let snapshot_sha = hex_lower(&Sha256::digest(snapshot.as_bytes()));
    let unsigned = format!(
        r#"{{"root":{{"expires_tick":{expires_tick},"version":1}},"timestamp":{{"expires_tick":{expires_tick},"snapshot_sha256":"{snapshot_sha}","version":{version}}},"snapshot":{snapshot},"targets":{targets}}}"#
    );
    sign_tuf_update_bundle(&unsigned, seed).expect("sign v1").0
}

#[test]
fn tuf_v2_agility_root_rotation_and_historical_v1_preservation() {
    let ed_seed_1 = *b"fartapp-root-v1-ed25519-seed-001";
    let ed_seed_2 = *b"fartapp-root-v2-ed25519-seed-002";
    let pq_pk_2 = TestMlDsa87Double::pubkey_from_label(b"root-v2-mldsa87");
    let pq_pk_3 = TestMlDsa87Double::pubkey_from_label(b"root-v3-mldsa87");

    // Verify policy JSON and enum helpers.
    let policy_json = tuf_agility_policy_json();
    assert!(policy_json.contains("\"schema\":\"fart.tuf-agility-policy/v1\""));
    assert!(policy_json.contains("\"min_tls_version\":\"1.3\""));
    assert!(policy_json.contains("\"pubkey_bytes\":2592"));
    assert!(policy_json.contains("\"signature_bytes\":4627"));
    assert!(policy_json.contains("\"status\":\"active-pure-rust-fips204\""));
    assert!(policy_json.contains("\"backend_status\":\"native-fips204-ml-dsa-87\""));
    assert!(policy_json.contains("\"key_separation_policy\":\"rfc-10073-section-9.3-enforced\""));
    assert!(policy_json.contains("\"fips_validation_claimed\":false"));
    assert!(policy_json.contains("\"pq_certification_claimed\":false"));
    assert!(policy_json.contains("\"live_pq_keys_issued\":false"));
    assert_eq!(TufSigSuite::parse("ed25519").unwrap(), TufSigSuite::Ed25519);
    assert_eq!(
        TufSigSuite::parse("ml-dsa-87").unwrap(),
        TufSigSuite::MlDsa87
    );
    assert!(TufSigSuite::parse("ed25519+ml-dsa-custom").is_err());
    assert_eq!(TufDigestAlg::parse("sha384").unwrap().bits(), 384);
    assert_eq!(TufDigestAlg::parse("sha512").unwrap().bits(), 512);
    assert!(TufDigestAlg::parse("md5").is_err());
    assert_eq!(
        TufSuitePolicy::parse("dual-transition").unwrap(),
        TufSuitePolicy::DualTransition
    );
    assert!(TufSuitePolicy::parse("custom").is_err());
    assert_eq!(
        parse_ed25519_seed_hex(&hex_lower(&ed_seed_1)).unwrap(),
        ed_seed_1
    );

    // Root v1: LegacyEd25519 + SHA-256 baseline.
    let root_v1_doc = make_root_doc(
        1,
        500,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed_1)],
    );
    let trust_v1 =
        TufTrustState::from_pinned_root_json(&root_v1_doc.to_string()).expect("pin v1 root");

    // Historical v1 bundle verifies cleanly under v1 root with default fail-closed PQ backend.
    let payload = b"fartapp-agile-release-archive-bytes";
    let v1_bundle = make_v1_bundle(payload, &ed_seed_1, 15, 400);
    let v1_ok = verify_tuf_agile_bundle(
        &v1_bundle,
        payload,
        15,
        100,
        &trust_v1,
        &UnavailableMlDsa87Verifier,
    )
    .expect("v1 bundle verifies under v1 root");
    assert!(v1_ok.contains("\"verified\":true"));

    // v2 bundle with SHA-384 + SHA-512 under v1 Ed25519 root also verifies with default backend.
    let bundle_v1_sha384 = make_v2_bundle(
        1,
        16,
        400,
        payload,
        &[TufDigestAlg::Sha384, TufDigestAlg::Sha512],
    );
    let msg_b1 = canonical_bundle_v2_signing_payload(&bundle_v1_sha384).unwrap();
    let signed_b1 = attach_sigs(
        bundle_v1_sha384,
        vec![sign_v2_payload_ed25519(&ed_seed_1, &msg_b1)],
    );
    let b1_ok = verify_tuf_agile_bundle(
        &signed_b1,
        payload,
        16,
        100,
        &trust_v1,
        &UnavailableMlDsa87Verifier,
    )
    .expect("v2 ed25519 + sha384/sha512 bundle ok");
    assert!(b1_ok.contains("\"schema\":\"fart.tuf-update-verification/v2\""));
    assert!(b1_ok.contains("\"pq_backend_status\":\"not-compiled-in\""));
    assert!(b1_ok.contains("\"sha384\""));
    assert!(b1_ok.contains("\"sha512\""));

    // Root v2: DualTransition (Ed25519 + ML-DSA-87, SHA-384 minimum), signed by v1 AND v2 keys.
    let root_v2_unsigned = make_root_doc(
        2,
        600,
        "dual-transition",
        384,
        1,
        vec![ed_key_entry(&ed_seed_2), pq_key_entry(&pq_pk_2)],
    );
    let msg_r2 = canonical_root_v2_signing_payload(&root_v2_unsigned).unwrap();
    let root_v2_signed = attach_sigs(
        root_v2_unsigned,
        vec![
            sign_v2_payload_ed25519(&ed_seed_1, &msg_r2),
            sign_v2_payload_ed25519(&ed_seed_2, &msg_r2),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_r2),
        ],
    );

    // Default UnavailableMlDsa87Verifier MUST refuse rotating into DualTransition (fails closed!).
    let unavail_err = verify_root_rotation_chain(
        &trust_v1,
        &[&root_v2_signed],
        100,
        &UnavailableMlDsa87Verifier,
    )
    .unwrap_err();
    assert!(unavail_err.contains("not compiled in"));

    // Root v3: PostQuantumOnly (ML-DSA-87 only, SHA-512 minimum), signed by v2 (Ed25519 + ML-DSA-87) AND v3 (ML-DSA-87).
    let root_v3_unsigned = make_root_doc(
        3,
        700,
        "post-quantum-only",
        512,
        1,
        vec![pq_key_entry(&pq_pk_3)],
    );
    let msg_r3 = canonical_root_v2_signing_payload(&root_v3_unsigned).unwrap();
    let root_v3_signed = attach_sigs(
        root_v3_unsigned,
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_r3),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_r3),
            TestMlDsa87Double::sig_entry(&pq_pk_3, &msg_r3),
        ],
    );

    // Full two-step rotation v1 -> v2 -> v3 succeeds with TestMlDsa87Double.
    let trust_v2 =
        verify_root_rotation_chain(&trust_v1, &[&root_v2_signed], 100, &TestMlDsa87Double)
            .expect("v1 -> v2 rotation");
    assert_eq!(trust_v2.root.version, 2);
    assert_eq!(trust_v2.rotations_applied, 1);

    let trust_v3 = verify_root_rotation_chain(
        &trust_v1,
        &[&root_v2_signed, &root_v3_signed],
        100,
        &TestMlDsa87Double,
    )
    .expect("v1 -> v2 -> v3 rotation");
    assert_eq!(trust_v3.root.version, 3);
    assert_eq!(trust_v3.rotations_applied, 2);
    assert_eq!(trust_v3.root.suite_policy, TufSuitePolicy::PostQuantumOnly);
    assert_eq!(trust_v3.root.min_digest_bits, 512);

    // Under DualTransition v2, historical v1 bundle is refused (no silent downgrade!).
    let v1_downgrade =
        verify_tuf_agile_bundle(&v1_bundle, payload, 15, 100, &trust_v2, &TestMlDsa87Double)
            .unwrap_err();
    assert!(v1_downgrade.contains("v1 bundle downgrade refused"));

    // Valid DualTransition bundle (both Ed25519 + ML-DSA-87 + SHA-384) verifies cleanly.
    let dual_bundle = make_v2_bundle(2, 20, 500, payload, &[TufDigestAlg::Sha384]);
    let msg_dual = canonical_bundle_v2_signing_payload(&dual_bundle).unwrap();
    let dual_signed = attach_sigs(
        dual_bundle.clone(),
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_dual),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_dual),
        ],
    );
    let dual_ok = verify_tuf_agile_bundle(
        &dual_signed,
        payload,
        20,
        100,
        &trust_v2,
        &TestMlDsa87Double,
    )
    .expect("dual bundle ok");
    assert!(dual_ok.contains("\"suite_policy\":\"dual-transition\""));
    assert!(dual_ok.contains("\"ed25519\""));
    assert!(dual_ok.contains("\"ml-dsa-87\""));

    // Valid PostQuantumOnly bundle (ML-DSA-87 + SHA-512) verifies cleanly under v3.
    let pq_bundle = make_v2_bundle(3, 30, 600, payload, &[TufDigestAlg::Sha512]);
    let msg_pq = canonical_bundle_v2_signing_payload(&pq_bundle).unwrap();
    let pq_signed = attach_sigs(
        pq_bundle,
        vec![TestMlDsa87Double::sig_entry(&pq_pk_3, &msg_pq)],
    );
    let pq_ok =
        verify_tuf_agile_bundle(&pq_signed, payload, 30, 100, &trust_v3, &TestMlDsa87Double)
            .expect("pq-only bundle ok");
    assert!(pq_ok.contains("\"suite_policy\":\"post-quantum-only\""));
    assert!(pq_ok.contains("\"rotations_applied\":2"));
    assert!(pq_ok.contains("\"pq_certification_claimed\":false"));
}

#[test]
fn tuf_v2_negative_controls_fail_closed_and_preserve_atomicity() {
    let ed_seed_1 = *b"fartapp-neg-v1-ed25519-seed-0001";
    let ed_seed_2 = *b"fartapp-neg-v2-ed25519-seed-0002";
    let wrong_seed = *b"fartapp-neg-wrong-ed25519-seed99";
    let pq_pk_2 = TestMlDsa87Double::pubkey_from_label(b"neg-v2-mldsa87");
    let wrong_pq_pk = TestMlDsa87Double::pubkey_from_label(b"neg-wrong-mldsa87");
    let payload = b"negative-control-release-archive";

    let root_v1_doc = make_root_doc(
        1,
        500,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed_1)],
    );
    let trust_v1 = TufTrustState::from_pinned_root_json(&root_v1_doc.to_string()).expect("pin v1");

    let root_v2_unsigned = make_root_doc(
        2,
        600,
        "dual-transition",
        384,
        1,
        vec![ed_key_entry(&ed_seed_2), pq_key_entry(&pq_pk_2)],
    );
    let msg_r2 = canonical_root_v2_signing_payload(&root_v2_unsigned).unwrap();
    let root_v2_signed = attach_sigs(
        root_v2_unsigned.clone(),
        vec![
            sign_v2_payload_ed25519(&ed_seed_1, &msg_r2),
            sign_v2_payload_ed25519(&ed_seed_2, &msg_r2),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_r2),
        ],
    );
    let trust_v2 =
        verify_root_rotation_chain(&trust_v1, &[&root_v2_signed], 100, &TestMlDsa87Double)
            .expect("v1 -> v2");

    // 1. Atomic refusal on failed step 2 of a 2-step chain: trust_v1 stays intact.
    let bad_root_v3 = make_root_doc(
        3,
        700,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed_2)],
    );
    let msg_bad_r3 = canonical_root_v2_signing_payload(&bad_root_v3).unwrap();
    let bad_root_v3_signed = attach_sigs(
        bad_root_v3,
        vec![sign_v2_payload_ed25519(&ed_seed_2, &msg_bad_r3)],
    );
    let downgrade_err = verify_root_rotation_chain(
        &trust_v1,
        &[&root_v2_signed, &bad_root_v3_signed],
        100,
        &TestMlDsa87Double,
    )
    .unwrap_err();
    assert!(downgrade_err.contains("suite policy downgrade refused"));
    assert_eq!(trust_v1.root.version, 1);
    assert_eq!(trust_v1.rotations_applied, 0);

    // 2. Digest downgrade during rotation refused.
    let digest_down_r3 = make_root_doc(
        3,
        700,
        "dual-transition",
        256,
        1,
        vec![ed_key_entry(&ed_seed_2), pq_key_entry(&pq_pk_2)],
    );
    let err = verify_root_rotation_chain(
        &trust_v2,
        &[&attach_sigs(digest_down_r3, vec![])],
        100,
        &TestMlDsa87Double,
    )
    .unwrap_err();
    assert!(err.contains("digest strength downgrade refused"));

    // 3. Version rollback and skipped root version refused.
    let rollback_r2 = attach_sigs(
        make_root_doc(
            1,
            600,
            "legacy-ed25519",
            256,
            1,
            vec![ed_key_entry(&ed_seed_1)],
        ),
        vec![],
    );
    assert!(
        verify_root_rotation_chain(&trust_v1, &[&rollback_r2], 100, &TestMlDsa87Double)
            .unwrap_err()
            .contains("rollback or gap")
    );
    let skipped_r3 = attach_sigs(
        make_root_doc(
            3,
            600,
            "legacy-ed25519",
            256,
            1,
            vec![ed_key_entry(&ed_seed_1)],
        ),
        vec![],
    );
    assert!(
        verify_root_rotation_chain(&trust_v1, &[&skipped_r3], 100, &TestMlDsa87Double)
            .unwrap_err()
            .contains("rollback or gap")
    );

    // 4. Stripped prior-root signature during rotation refused.
    let no_prior_sig = attach_sigs(
        root_v2_unsigned.clone(),
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_r2),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_r2),
        ],
    );
    assert!(
        verify_root_rotation_chain(&trust_v1, &[&no_prior_sig], 100, &TestMlDsa87Double)
            .unwrap_err()
            .contains("prior root v1 authentication failed")
    );

    // 5. Stripped ML-DSA-87 signature on DualTransition bundle refused.
    let dual_bundle = make_v2_bundle(2, 20, 500, payload, &[TufDigestAlg::Sha384]);
    let msg_dual = canonical_bundle_v2_signing_payload(&dual_bundle).unwrap();
    let stripped_pq = attach_sigs(
        dual_bundle.clone(),
        vec![sign_v2_payload_ed25519(&ed_seed_2, &msg_dual)],
    );
    assert!(
        verify_tuf_agile_bundle(
            &stripped_pq,
            payload,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("ml-dsa-87")
    );

    // 6. Stripped Ed25519 signature on DualTransition bundle refused.
    let stripped_ed = attach_sigs(
        dual_bundle.clone(),
        vec![TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_dual)],
    );
    assert!(
        verify_tuf_agile_bundle(
            &stripped_ed,
            payload,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("ed25519")
    );

    // 7. Wrong key (unpinned Ed25519 or unpinned ML-DSA-87) refused.
    let wrong_keys = attach_sigs(
        dual_bundle.clone(),
        vec![
            sign_v2_payload_ed25519(&wrong_seed, &msg_dual),
            TestMlDsa87Double::sig_entry(&wrong_pq_pk, &msg_dual),
        ],
    );
    assert!(
        verify_tuf_agile_bundle(&wrong_keys, payload, 20, 100, &trust_v2, &TestMlDsa87Double)
            .is_err()
    );

    // 8. Tampered ML-DSA-87 signature bytes refused.
    let mut bad_pq_sig = TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_dual);
    let orig = bad_pq_sig["sig"].as_str().unwrap().to_owned();
    let flipped = if let Some(rest) = orig.strip_prefix('0') {
        format!("1{rest}")
    } else {
        format!("0{}", &orig[1..])
    };
    bad_pq_sig["sig"] = Value::String(flipped);
    let tampered_pq = attach_sigs(
        dual_bundle.clone(),
        vec![sign_v2_payload_ed25519(&ed_seed_2, &msg_dual), bad_pq_sig],
    );
    assert!(
        verify_tuf_agile_bundle(
            &tampered_pq,
            payload,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("invalid ml-dsa-87 signature")
    );

    // 9. Unknown signature suite in bundle refused.
    let unknown_suite = attach_sigs(
        dual_bundle.clone(),
        vec![json!({
            "key_id": key_id_for_raw_pubkey(&pq_pk_2),
            "suite": "ml-dsa-44-custom",
            "sig": "aa",
        })],
    );
    assert!(
        verify_tuf_agile_bundle(
            &unknown_suite,
            payload,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("unknown or unsupported signature suite")
    );

    // 10. TLS 1.2 downgrade in root or bundle refused.
    let mut tls12_root = root_v1_doc.clone();
    tls12_root["min_tls_version"] = Value::String("1.2".to_owned());
    assert!(
        TufTrustState::from_pinned_root_json(&tls12_root.to_string())
            .unwrap_err()
            .contains("TLS downgrade refused")
    );
    let mut tls12_bundle = dual_bundle.clone();
    tls12_bundle["min_tls_version"] = Value::String("1.2".to_owned());
    let tls12_signed = attach_sigs(tls12_bundle, vec![]);
    assert!(
        verify_tuf_agile_bundle(
            &tls12_signed,
            payload,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("TLS downgrade refused")
    );

    // 11. SHA-256-only digest downgrade under 384-bit policy refused.
    let weak_digest_bundle = make_v2_bundle(2, 20, 500, payload, &[TufDigestAlg::Sha256]);
    let msg_weak = canonical_bundle_v2_signing_payload(&weak_digest_bundle).unwrap();
    let weak_signed = attach_sigs(
        weak_digest_bundle,
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_weak),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_weak),
        ],
    );
    assert!(
        verify_tuf_agile_bundle(
            &weak_signed,
            payload,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("digest downgrade refused")
    );

    // 12. Valid dual bundle fails on: mismatched package, rollback, expiry, empty/oversized payload, wrong root version.
    let valid_dual = attach_sigs(
        dual_bundle,
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_dual),
            TestMlDsa87Double::sig_entry(&pq_pk_2, &msg_dual),
        ],
    );
    assert!(
        verify_tuf_agile_bundle(
            &valid_dual,
            b"tampered-package-bytes",
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("digest mismatch")
    );
    assert!(
        verify_tuf_agile_bundle(&valid_dual, payload, 21, 100, &trust_v2, &TestMlDsa87Double)
            .unwrap_err()
            .contains("rollback rejected")
    );
    assert!(
        verify_tuf_agile_bundle(&valid_dual, payload, 20, 500, &trust_v2, &TestMlDsa87Double)
            .unwrap_err()
            .contains("expired")
    );
    assert!(
        verify_tuf_agile_bundle(&valid_dual, payload, 20, 600, &trust_v2, &TestMlDsa87Double)
            .unwrap_err()
            .contains("expired")
    );
    assert!(
        verify_tuf_agile_bundle(&valid_dual, b"", 20, 100, &trust_v2, &TestMlDsa87Double)
            .unwrap_err()
            .contains("empty")
    );
    assert!(
        verify_tuf_agile_bundle_reader(
            &valid_dual,
            std::io::Cursor::new(payload),
            8,
            20,
            100,
            &trust_v2,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("exceeds maximum allowed size")
    );

    // 13. Malformed root metadata: wrong key_id, duplicate key_id, post-quantum-only with 256-bit digest, oversized JSON.
    let mut bad_key_id = root_v1_doc.clone();
    bad_key_id["keys"][0]["key_id"] = Value::String("0".repeat(64));
    assert!(
        TufTrustState::from_pinned_root_json(&bad_key_id.to_string())
            .unwrap_err()
            .contains("key_id mismatch")
    );
    let dup_key = make_root_doc(
        1,
        500,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed_1), ed_key_entry(&ed_seed_1)],
    );
    assert!(
        TufTrustState::from_pinned_root_json(&dup_key.to_string())
            .unwrap_err()
            .contains("duplicate key_id")
    );
    let weak_pq_root = make_root_doc(
        1,
        500,
        "post-quantum-only",
        256,
        1,
        vec![pq_key_entry(&pq_pk_2)],
    );
    assert!(
        TufTrustState::from_pinned_root_json(&weak_pq_root.to_string())
            .unwrap_err()
            .contains("min_digest_bits >= 384")
    );
    assert!(
        TufTrustState::from_pinned_root_json(&" ".repeat(300_000))
            .unwrap_err()
            .contains("256 KiB")
    );
    assert!(
        verify_root_rotation_chain(&trust_v1, &[], 500, &TestMlDsa87Double)
            .unwrap_err()
            .contains("expired")
    );
}

#[test]
fn tuf_v2_schema_boundary_and_malformed_field_refusals() {
    let ed_seed = *b"fartapp-edge-ed25519-seed-000001";
    let pq_pk = TestMlDsa87Double::pubkey_from_label(b"edge-mldsa87");
    let payload = b"edge-case-payload";

    let valid_root = make_root_doc(
        1,
        500,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed)],
    );
    let trust = TufTrustState::from_pinned_root_json(&valid_root.to_string()).expect("valid root");

    // Malformed JSON and non-object root.
    assert!(TufTrustState::from_pinned_root_json("{bad").is_err());
    assert!(TufTrustState::from_pinned_root_json("[]").is_err());

    // Root schema and field validation boundaries.
    for mut bad in [
        {
            let mut d = valid_root.clone();
            d["extra"] = json!(true);
            d
        },
        {
            let mut d = valid_root.clone();
            d.as_object_mut().unwrap().remove("schema");
            d
        },
        {
            let mut d = valid_root.clone();
            d["schema"] = json!("fart.tuf-root/v99");
            d
        },
        {
            let mut d = valid_root.clone();
            d["version"] = json!(0);
            d
        },
        {
            let mut d = valid_root.clone();
            d.as_object_mut().unwrap().remove("expires_tick");
            d
        },
        {
            let mut d = valid_root.clone();
            d.as_object_mut().unwrap().remove("suite_policy");
            d
        },
        {
            let mut d = valid_root.clone();
            d["min_digest_bits"] = json!(128);
            d
        },
        {
            let mut d = valid_root.clone();
            d.as_object_mut().unwrap().remove("min_tls_version");
            d
        },
        {
            let mut d = valid_root.clone();
            d["threshold"] = json!(0);
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"] = json!([]);
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"] = json!([123]);
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"][0]["extra"] = json!(1);
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"][0]["suite"] = json!(99);
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"][0]["pubkey"] = json!(99);
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"][0]["pubkey"] = json!("abcd");
            d
        },
        {
            let mut d = valid_root.clone();
            d["keys"][0]["key_id"] = json!("short");
            d
        },
        make_root_doc(
            1,
            500,
            "legacy-ed25519",
            256,
            2,
            vec![ed_key_entry(&ed_seed)],
        ),
        make_root_doc(
            1,
            500,
            "dual-transition",
            384,
            1,
            vec![ed_key_entry(&ed_seed)],
        ),
        make_root_doc(
            1,
            500,
            "post-quantum-only",
            384,
            2,
            vec![pq_key_entry(&pq_pk)],
        ),
    ] {
        assert!(
            TufTrustState::from_pinned_root_json(&bad.to_string()).is_err(),
            "expected malformed root rejection for {bad}"
        );
        let _ = bad.take();
    }

    // Canonicalization helper error branches.
    assert!(canonical_root_v2_signing_payload(&json!([])).is_err());
    assert!(canonical_root_v2_signing_payload(&json!({})).is_err());
    assert!(canonical_bundle_v2_signing_payload(&json!([])).is_err());
    assert!(canonical_bundle_v2_signing_payload(&json!({})).is_err());

    // Rotated root missing signatures array fails closed.
    let no_sigs_r2 = make_root_doc(
        2,
        600,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed)],
    );
    assert!(
        verify_root_rotation_chain(&trust, &[&no_sigs_r2.to_string()], 100, &TestMlDsa87Double)
            .unwrap_err()
            .contains("missing signatures array")
    );

    // Build a valid v2 SHA-256 bundle (exercises TufDigestAlg::Sha256 target branch) and verify it.
    let v2_sha256 = make_v2_bundle(1, 10, 400, payload, &[TufDigestAlg::Sha256]);
    let msg_sha256 = canonical_bundle_v2_signing_payload(&v2_sha256).unwrap();
    let signed_sha256 = attach_sigs(
        v2_sha256.clone(),
        vec![sign_v2_payload_ed25519(&ed_seed, &msg_sha256)],
    );
    let ok_sha256 = verify_tuf_agile_bundle(
        &signed_sha256,
        payload,
        10,
        100,
        &trust,
        &UnavailableMlDsa87Verifier,
    )
    .expect("v2 sha256 bundle ok");
    assert!(ok_sha256.contains("\"sha256\""));

    // Signature array and entry validation failures.
    let mut bad_ed_sig = sign_v2_payload_ed25519(&ed_seed, &msg_sha256);
    bad_ed_sig["sig"] = json!("00".repeat(64));
    let mut suite_mismatch_sig = sign_v2_payload_ed25519(&ed_seed, &msg_sha256);
    suite_mismatch_sig["suite"] = json!("ml-dsa-87");
    suite_mismatch_sig["sig"] = json!("11".repeat(ML_DSA_87_SIGNATURE_BYTES));

    for bad_sigs in [
        vec![],
        vec![json!("not-an-object")],
        vec![json!({"key_id": "00", "suite": "ed25519", "sig": "00", "extra": 1})],
        vec![json!({"key_id": "bad", "suite": "ed25519", "sig": "00"})],
        vec![json!({"key_id": "0".repeat(64), "suite": 1, "sig": "00"})],
        vec![json!({"key_id": "0".repeat(64), "suite": "ed25519", "sig": 1})],
        vec![bad_ed_sig],
        vec![suite_mismatch_sig],
    ] {
        let s = attach_sigs(v2_sha256.clone(), bad_sigs);
        assert!(verify_tuf_agile_bundle(&s, payload, 10, 100, &trust, &TestMlDsa87Double).is_err());
    }

    // PostQuantumOnly insufficient valid PQ signatures branch.
    let pq_root_doc = make_root_doc(
        1,
        500,
        "post-quantum-only",
        384,
        1,
        vec![pq_key_entry(&pq_pk)],
    );
    let pq_trust = TufTrustState::from_pinned_root_json(&pq_root_doc.to_string()).unwrap();
    let pq_bundle_unsigned = make_v2_bundle(1, 10, 400, payload, &[TufDigestAlg::Sha384]);
    let pq_msg = canonical_bundle_v2_signing_payload(&pq_bundle_unsigned).unwrap();
    let pq_wrong_sig = attach_sigs(
        pq_bundle_unsigned.clone(),
        vec![sign_v2_payload_ed25519(&ed_seed, &pq_msg)],
    );
    assert!(
        verify_tuf_agile_bundle(
            &pq_wrong_sig,
            payload,
            10,
            100,
            &pq_trust,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("post-quantum-only requires")
    );

    // Bundle top-level, role, and hash map boundary refusals.
    assert!(verify_tuf_agile_bundle("[]", payload, 10, 100, &trust, &TestMlDsa87Double).is_err());

    let resign = |doc: Value| -> String {
        let msg = canonical_bundle_v2_signing_payload(&doc).unwrap();
        attach_sigs(doc, vec![sign_v2_payload_ed25519(&ed_seed, &msg)])
    };

    for mut bad_doc in [
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d["unknown_top"] = json!(1);
            d.to_string()
        },
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d["schema"] = json!(123);
            d.to_string()
        },
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d["schema"] = json!("fart.tuf-update-bundle/v99");
            d.to_string()
        },
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d.as_object_mut().unwrap().remove("min_tls_version");
            d.to_string()
        },
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d["targets"] = json!([]);
            d.to_string()
        },
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d["targets"]["rogue"] = json!(1);
            d.to_string()
        },
        {
            let mut d = serde_json::from_str::<Value>(&signed_sha256).unwrap();
            d.as_object_mut().unwrap().remove("signatures");
            d.to_string()
        },
        {
            let mut d = v2_sha256.clone();
            d["root"]["version"] = json!(0);
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["root"]["version"] = json!(2);
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["timestamp"]["version"] = json!(0);
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["snapshot"]["version"] = json!(0);
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["targets"]["version"] = json!(0);
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["targets"].as_object_mut().unwrap().remove("expires_tick");
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["timestamp"]["snapshot_hashes"] = json!({});
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["timestamp"]["snapshot_hashes"]["sha256"] = json!("short");
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["timestamp"]["snapshot_hashes"]["sha256"] = json!("0".repeat(64));
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["targets"]["hashes"] = json!({});
            resign(d)
        },
        {
            let mut d = v2_sha256.clone();
            d["targets"]["hashes"]["sha256"] = json!("short");
            resign(d)
        },
    ] {
        assert!(
            verify_tuf_agile_bundle(&bad_doc, payload, 10, 100, &trust, &TestMlDsa87Double)
                .is_err(),
            "expected malformed bundle rejection for {bad_doc}"
        );
        bad_doc.clear();
    }

    // Target digest strength downgrade refused when timestamp/snapshot pass 384-bit but targets only has sha256.
    let trust_384 = TufTrustState::from_pinned_root_json(
        &make_root_doc(
            1,
            500,
            "legacy-ed25519",
            384,
            1,
            vec![ed_key_entry(&ed_seed)],
        )
        .to_string(),
    )
    .unwrap();
    let mut mixed_digest = make_v2_bundle(1, 10, 400, payload, &[TufDigestAlg::Sha384]);
    mixed_digest["targets"]["hashes"] = json!({"sha256": TufDigestAlg::Sha256.digest_hex(payload)});
    let tgt_c = serde_json_canonicalizer::to_string(&mixed_digest["targets"]).unwrap();
    mixed_digest["snapshot"]["targets_hashes"] =
        json!({"sha384": TufDigestAlg::Sha384.digest_hex(tgt_c.as_bytes())});
    let snap_c = serde_json_canonicalizer::to_string(&mixed_digest["snapshot"]).unwrap();
    mixed_digest["timestamp"]["snapshot_hashes"] =
        json!({"sha384": TufDigestAlg::Sha384.digest_hex(snap_c.as_bytes())});
    let mixed_signed = resign(mixed_digest);
    assert!(
        verify_tuf_agile_bundle(
            &mixed_signed,
            payload,
            10,
            100,
            &trust_384,
            &TestMlDsa87Double
        )
        .unwrap_err()
        .contains("target digest downgrade refused")
    );

    // Payload reader I/O failure is reported cleanly.
    struct FailingReader;
    impl std::io::Read for FailingReader {
        fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::other("simulated io error"))
        }
    }
    assert!(
        verify_tuf_agile_bundle_reader(
            &signed_sha256,
            FailingReader,
            1024,
            10,
            100,
            &trust,
            &TestMlDsa87Double,
        )
        .unwrap_err()
        .contains("cannot read target payload")
    );
}

fn flip_single_bit_in_hex(hex: &str, byte_index: usize, bit_mask: u8) -> String {
    let mut bytes = Vec::with_capacity(hex.len() / 2);
    for i in 0..(hex.len() / 2) {
        bytes.push(u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).expect("valid hex"));
    }
    bytes[byte_index] ^= bit_mask;
    hex_lower(&bytes)
}

#[test]
fn native_fips204_mldsa87_end_to_end_rotation_and_target_verification() {
    let verifier = default_ml_dsa_87_verifier();
    assert_eq!(verifier.backend_status(), "native-fips204-ml-dsa-87");
    assert_eq!(
        NativeMlDsa87Verifier.backend_status(),
        "native-fips204-ml-dsa-87"
    );

    let ed_seed_1 = *b"fartapp-fips204-ed25519-root-001";
    let ed_seed_2 = *b"fartapp-fips204-ed25519-root-002";
    let pq_seed_2 = *b"fartapp-fips204-mldsa87-root-002";
    let pq_seed_3 = *b"fartapp-fips204-mldsa87-root-003";
    let pq_wrong_seed = *b"fartapp-fips204-mldsa87-wrong-99";

    let pq_pk_2 = derive_ml_dsa_87_public_key(&pq_seed_2);
    let pq_pk_3 = derive_ml_dsa_87_public_key(&pq_seed_3);
    assert_eq!(pq_pk_2.len(), ML_DSA_87_PUBLIC_KEY_BYTES);
    assert_eq!(pq_pk_3.len(), ML_DSA_87_PUBLIC_KEY_BYTES);
    assert_ne!(pq_pk_2, pq_pk_3);

    // Root v1: LegacyEd25519 baseline.
    let root_v1_doc = make_root_doc(
        1,
        500,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed_1)],
    );
    let trust_v1 =
        TufTrustState::from_pinned_root_json(&root_v1_doc.to_string()).expect("pin v1 root");

    // Root v2: DualTransition (Ed25519 + real FIPS 204 ML-DSA-87, SHA-384 minimum).
    let root_v2_unsigned = make_root_doc(
        2,
        600,
        "dual-transition",
        384,
        1,
        vec![ed_key_entry(&ed_seed_2), pq_key_entry(&pq_pk_2)],
    );
    let msg_r2 = canonical_root_v2_signing_payload(&root_v2_unsigned).expect("root v2 payload");
    let sig_r2_pq = sign_v2_payload_ml_dsa_87(&pq_seed_2, &msg_r2).expect("sign root v2 ml-dsa-87");
    assert_eq!(
        sig_r2_pq["sig"].as_str().unwrap().len(),
        ML_DSA_87_SIGNATURE_BYTES * 2
    );
    let root_v2_signed = attach_sigs(
        root_v2_unsigned,
        vec![
            sign_v2_payload_ed25519(&ed_seed_1, &msg_r2),
            sign_v2_payload_ed25519(&ed_seed_2, &msg_r2),
            sig_r2_pq,
        ],
    );

    // Explicit UnavailableMlDsa87Verifier stub still fails closed.
    assert!(
        verify_root_rotation_chain(
            &trust_v1,
            &[&root_v2_signed],
            100,
            &UnavailableMlDsa87Verifier
        )
        .unwrap_err()
        .contains("not compiled in")
    );

    // Root v3: PostQuantumOnly (real FIPS 204 ML-DSA-87 only, SHA-512 minimum).
    let root_v3_unsigned = make_root_doc(
        3,
        700,
        "post-quantum-only",
        512,
        1,
        vec![pq_key_entry(&pq_pk_3)],
    );
    let msg_r3 = canonical_root_v2_signing_payload(&root_v3_unsigned).expect("root v3 payload");
    let root_v3_signed = attach_sigs(
        root_v3_unsigned,
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_r3),
            sign_v2_payload_ml_dsa_87(&pq_seed_2, &msg_r3).expect("sign r3 with v2 pq"),
            sign_v2_payload_ml_dsa_87(&pq_seed_3, &msg_r3).expect("sign r3 with v3 pq"),
        ],
    );

    // Default native verifier executes v1 -> v2 and v1 -> v2 -> v3 rotations.
    let trust_v2 = verify_root_rotation_chain_default(&trust_v1, &[&root_v2_signed], 100)
        .expect("native v1 -> v2 rotation");
    assert_eq!(trust_v2.root.version, 2);
    assert_eq!(trust_v2.root.suite_policy, TufSuitePolicy::DualTransition);

    let trust_v3 =
        verify_root_rotation_chain_default(&trust_v1, &[&root_v2_signed, &root_v3_signed], 100)
            .expect("native v1 -> v2 -> v3 rotation");
    assert_eq!(trust_v3.root.version, 3);
    assert_eq!(trust_v3.rotations_applied, 2);
    assert_eq!(trust_v3.root.suite_policy, TufSuitePolicy::PostQuantumOnly);

    // Target verification under v2 (dual-transition) with real Ed25519 + ML-DSA-87 signatures.
    let payload = b"fartapp-native-fips204-release-bundle-v0.9.0";
    let dual_bundle = make_v2_bundle(2, 20, 500, payload, &[TufDigestAlg::Sha384]);
    let msg_dual = canonical_bundle_v2_signing_payload(&dual_bundle).expect("dual payload");
    let dual_pq_sig = sign_v2_payload_ml_dsa_87(&pq_seed_2, &msg_dual).expect("sign dual pq");
    let dual_signed = attach_sigs(
        dual_bundle.clone(),
        vec![
            sign_v2_payload_ed25519(&ed_seed_2, &msg_dual),
            dual_pq_sig.clone(),
        ],
    );
    let dual_receipt = verify_tuf_agile_bundle_default(&dual_signed, payload, 20, 100, &trust_v2)
        .expect("native dual-transition bundle verifies");
    assert!(dual_receipt.contains("\"verified\":true"));
    assert!(dual_receipt.contains("\"pq_backend_status\":\"native-fips204-ml-dsa-87\""));
    assert!(dual_receipt.contains("\"fips_validation_claimed\":false"));
    assert!(dual_receipt.contains("\"pq_certification_claimed\":false"));

    // Streaming reader default entrypoint verifies cleanly under v3 (post-quantum-only).
    let pq_bundle = make_v2_bundle(3, 30, 600, payload, &[TufDigestAlg::Sha512]);
    let msg_pq = canonical_bundle_v2_signing_payload(&pq_bundle).expect("pq payload");
    let pq_sig = sign_v2_payload_ml_dsa_87(&pq_seed_3, &msg_pq).expect("sign pq-only");
    let pq_signed = attach_sigs(pq_bundle.clone(), vec![pq_sig.clone()]);
    let pq_receipt = verify_tuf_agile_bundle_reader_default(
        &pq_signed,
        std::io::Cursor::new(payload),
        1024 * 1024,
        30,
        100,
        &trust_v3,
    )
    .expect("native post-quantum-only bundle verifies");
    assert!(pq_receipt.contains("\"suite_policy\":\"post-quantum-only\""));
    assert!(pq_receipt.contains("\"pq_backend_status\":\"native-fips204-ml-dsa-87\""));
    assert!(pq_receipt.contains("\"fips_validation_claimed\":false"));

    // Single-bit signature tamper rejection at start, middle, and end of the 4,627-byte signature.
    for bit_pos in [0usize, 2_313, ML_DSA_87_SIGNATURE_BYTES - 1] {
        let mut tampered_sig = pq_sig.clone();
        let orig_hex = tampered_sig["sig"].as_str().unwrap().to_owned();
        tampered_sig["sig"] = Value::String(flip_single_bit_in_hex(&orig_hex, bit_pos, 0x01));
        let tampered_bundle = attach_sigs(pq_bundle.clone(), vec![tampered_sig]);
        let err = verify_tuf_agile_bundle_default(&tampered_bundle, payload, 30, 100, &trust_v3)
            .unwrap_err();
        assert!(
            err.contains("invalid ml-dsa-87 signature"),
            "expected signature tamper rejection at byte {bit_pos}, got: {err}"
        );
    }

    // Single-bit payload tamper rejection (target bytes flipped by 1 bit).
    let mut tampered_payload = payload.to_vec();
    tampered_payload[7] ^= 0x01;
    let payload_err =
        verify_tuf_agile_bundle_default(&pq_signed, &tampered_payload, 30, 100, &trust_v3)
            .unwrap_err();
    assert!(payload_err.contains("digest mismatch"));

    // Single-bit signed metadata tamper rejection (expires_tick perturbed by 1 without re-signing).
    let mut tampered_meta = pq_bundle.clone();
    tampered_meta["root"]["expires_tick"] = json!(601);
    let tampered_meta_signed = attach_sigs(tampered_meta, vec![pq_sig.clone()]);
    let meta_err =
        verify_tuf_agile_bundle_default(&tampered_meta_signed, payload, 30, 100, &trust_v3)
            .unwrap_err();
    assert!(meta_err.contains("invalid ml-dsa-87 signature"));

    // Wrong-key rejection: unpinned real ML-DSA-87 keypair AND forged signature impersonating pinned key_id.
    let wrong_sig = sign_v2_payload_ml_dsa_87(&pq_wrong_seed, &msg_pq).expect("sign wrong key");
    let wrong_key_bundle = attach_sigs(pq_bundle.clone(), vec![wrong_sig.clone()]);
    assert!(
        verify_tuf_agile_bundle_default(&wrong_key_bundle, payload, 30, 100, &trust_v3)
            .unwrap_err()
            .contains("post-quantum-only requires")
    );
    let mut impersonated_sig = wrong_sig;
    impersonated_sig["key_id"] = Value::String(key_id_for_raw_pubkey(&pq_pk_3));
    let impersonated_bundle = attach_sigs(pq_bundle, vec![impersonated_sig]);
    assert!(
        verify_tuf_agile_bundle_default(&impersonated_bundle, payload, 30, 100, &trust_v3)
            .unwrap_err()
            .contains("invalid ml-dsa-87 signature")
    );
}

#[test]
fn rfc10073_section_9_3_key_separation_enforced() {
    let ed_seed_1 = *b"fartapp-rfc10073-ed25519-key-001";
    let ed_seed_2 = *b"fartapp-rfc10073-ed25519-key-002";
    let pq_seed_2 = *b"fartapp-rfc10073-mldsa87-key-002";
    let ed_pk_1 = derive_public_key(&ed_seed_1);
    let ed_pk_2 = derive_public_key(&ed_seed_2);
    let pq_pk_2 = derive_ml_dsa_87_public_key(&pq_seed_2);
    let payload = b"rfc10073-key-separation-target";

    // 1. Raw Ed25519 key material embedded in an ML-DSA-87 public key inside a dual-transition root is rejected.
    let mut overlapping_pq_pk = pq_pk_2;
    overlapping_pq_pk[..32].copy_from_slice(&ed_pk_2);
    let overlap_root = make_root_doc(
        1,
        500,
        "dual-transition",
        384,
        1,
        vec![ed_key_entry(&ed_seed_2), pq_key_entry(&overlapping_pq_pk)],
    );
    let err = TufTrustState::from_pinned_root_json(&overlap_root.to_string()).unwrap_err();
    assert!(err.contains("RFC 10073 section 9.3"));

    // 2. Incompatible suite keys inside single-suite roots are rejected.
    let legacy_with_pq = make_root_doc(
        1,
        500,
        "legacy-ed25519",
        256,
        1,
        vec![ed_key_entry(&ed_seed_1), pq_key_entry(&pq_pk_2)],
    );
    assert!(
        TufTrustState::from_pinned_root_json(&legacy_with_pq.to_string())
            .unwrap_err()
            .contains("RFC 10073 section 9.3")
    );
    let pq_with_ed = make_root_doc(
        1,
        500,
        "post-quantum-only",
        384,
        1,
        vec![pq_key_entry(&pq_pk_2), ed_key_entry(&ed_seed_1)],
    );
    assert!(
        TufTrustState::from_pinned_root_json(&pq_with_ed.to_string())
            .unwrap_err()
            .contains("RFC 10073 section 9.3")
    );

    // 3. Cross-rotation raw Ed25519 key material reuse inside a rotated root's ML-DSA-87 key is rejected.
    let trust_v1 = TufTrustState::from_pinned_root_json(
        &make_root_doc(
            1,
            500,
            "legacy-ed25519",
            256,
            1,
            vec![ed_key_entry(&ed_seed_1)],
        )
        .to_string(),
    )
    .expect("pin v1");
    let mut cross_rot_pq_pk = pq_pk_2;
    cross_rot_pq_pk[64..96].copy_from_slice(&ed_pk_1);
    let cross_rot_v2 = attach_sigs(
        make_root_doc(
            2,
            600,
            "dual-transition",
            384,
            1,
            vec![ed_key_entry(&ed_seed_2), pq_key_entry(&cross_rot_pq_pk)],
        ),
        vec![],
    );
    assert!(
        verify_root_rotation_chain_default(&trust_v1, &[&cross_rot_v2], 100)
            .unwrap_err()
            .contains("RFC 10073 section 9.3")
    );

    // Build a valid dual-transition root to test bundle signature key-separation rules.
    let trust_dual = TufTrustState::from_pinned_root_json(
        &make_root_doc(
            2,
            600,
            "dual-transition",
            384,
            1,
            vec![ed_key_entry(&ed_seed_2), pq_key_entry(&pq_pk_2)],
        )
        .to_string(),
    )
    .expect("pin dual root");
    let dual_bundle = make_v2_bundle(2, 20, 500, payload, &[TufDigestAlg::Sha384]);
    let msg_dual = canonical_bundle_v2_signing_payload(&dual_bundle).expect("dual msg");
    let valid_ed_sig = sign_v2_payload_ed25519(&ed_seed_2, &msg_dual);
    let valid_pq_sig = sign_v2_payload_ml_dsa_87(&pq_seed_2, &msg_dual).expect("pq sig");

    // 4. Same key_id reused across Ed25519 and ML-DSA-87 slots in a dual-transition bundle is rejected.
    let reused_unpinned_id = "ab".repeat(32);
    let cross_suite_sigs = attach_sigs(
        dual_bundle.clone(),
        vec![
            valid_ed_sig.clone(),
            valid_pq_sig.clone(),
            json!({
                "key_id": reused_unpinned_id,
                "suite": "ed25519",
                "sig": "11".repeat(64),
            }),
            json!({
                "key_id": reused_unpinned_id,
                "suite": "ml-dsa-87",
                "sig": "22".repeat(ML_DSA_87_SIGNATURE_BYTES),
            }),
        ],
    );
    assert!(
        verify_tuf_agile_bundle_default(&cross_suite_sigs, payload, 20, 100, &trust_dual)
            .unwrap_err()
            .contains("reused across incompatible suites")
    );

    // 5. Duplicate signature entry for the same key_id is rejected.
    let dup_key_id_sigs = attach_sigs(
        dual_bundle.clone(),
        vec![
            valid_ed_sig.clone(),
            valid_ed_sig.clone(),
            valid_pq_sig.clone(),
        ],
    );
    assert!(
        verify_tuf_agile_bundle_default(&dup_key_id_sigs, payload, 20, 100, &trust_dual)
            .unwrap_err()
            .contains("duplicate signature for key_id")
    );

    // 6. Duplicate raw signature bytes across two distinct key_ids is rejected.
    let mut cloned_sig_other_id = valid_ed_sig.clone();
    cloned_sig_other_id["key_id"] = Value::String("cd".repeat(32));
    let dup_sig_bytes = attach_sigs(
        dual_bundle,
        vec![valid_ed_sig, cloned_sig_other_id, valid_pq_sig],
    );
    assert!(
        verify_tuf_agile_bundle_default(&dup_sig_bytes, payload, 20, 100, &trust_dual)
            .unwrap_err()
            .contains("duplicate signature bytes")
    );

    // 7. Incompatible suite signature on a legacy-ed25519 bundle is rejected.
    let legacy_bundle = make_v2_bundle(1, 10, 400, payload, &[TufDigestAlg::Sha256]);
    let legacy_msg = canonical_bundle_v2_signing_payload(&legacy_bundle).expect("legacy msg");
    let legacy_with_pq_sig = attach_sigs(
        legacy_bundle,
        vec![
            sign_v2_payload_ed25519(&ed_seed_1, &legacy_msg),
            sign_v2_payload_ml_dsa_87(&pq_seed_2, &legacy_msg).expect("pq sig"),
        ],
    );
    assert!(
        verify_tuf_agile_bundle_default(&legacy_with_pq_sig, payload, 10, 100, &trust_v1)
            .unwrap_err()
            .contains("RFC 10073 section 9.3")
    );
}
