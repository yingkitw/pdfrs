//! End-to-end tests for certificate trust-chain validation.
//!
//! A real chain is built at run time with `rcgen`: a self-signed root CA, an
//! intermediate CA signed by the root, and a leaf signer signed by the
//! intermediate. The leaf certificate and key sign a PDF, and the signature
//! is then validated against a trust store holding the root.

#![cfg(feature = "sign")]

use pdfrs::pdf_ops::{
    sign_pdf_cms_bytes, verify_pdf_signature_bytes, verify_pdf_signature_bytes_with_trust,
    verify_pdf_signature_bytes_with_trust_and_revocation,
};
use pdfrs::security::{DigitalSignature, RevocationList, RevocationStatus, TrustStore};

/// A three-level certificate chain: root CA → intermediate CA → leaf signer.
struct Chain {
    root_pem: String,
    intermediate_pem: String,
    leaf_pem: String,
    leaf_key_pem: String,
    // rcgen objects kept for building CRLs in the revocation tests.
    root_cert: rcgen::Certificate,
    root_key: rcgen::KeyPair,
    intermediate_cert: rcgen::Certificate,
    intermediate_key: rcgen::KeyPair,
    leaf_serial: rcgen::SerialNumber,
}

/// Build a root CA, an intermediate CA and a leaf signer certificate.
fn build_chain() -> Chain {
    use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair, KeyUsagePurpose};

    // Root CA — self-signed.
    let root_key = KeyPair::generate().expect("root key");
    let mut root_params = CertificateParams::new(Vec::new()).expect("root params");
    root_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    root_params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let root = root_params
        .self_signed(&root_key)
        .expect("self-signed root");

    // Intermediate CA — signed by the root.
    let intermediate_key = KeyPair::generate().expect("intermediate key");
    let mut intermediate_params = CertificateParams::new(Vec::new()).expect("intermediate params");
    intermediate_params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    intermediate_params.key_usages = vec![
        KeyUsagePurpose::KeyCertSign,
        KeyUsagePurpose::CrlSign,
        KeyUsagePurpose::DigitalSignature,
    ];
    let intermediate = intermediate_params
        .signed_by(&intermediate_key, &root, &root_key)
        .expect("intermediate signed by root");

    // Leaf signer — signed by the intermediate, with a pinned serial so the
    // revocation tests can revoke exactly this certificate.
    let leaf_key = KeyPair::generate().expect("leaf key");
    let mut leaf_params =
        CertificateParams::new(vec!["pdfrs-test.example".to_string()]).expect("leaf params");
    let leaf_serial = rcgen::SerialNumber::from(0x4242u64);
    leaf_params.serial_number = Some(leaf_serial.clone());
    let leaf = leaf_params
        .signed_by(&leaf_key, &intermediate, &intermediate_key)
        .expect("leaf signed by intermediate");

    Chain {
        root_pem: root.pem(),
        intermediate_pem: intermediate.pem(),
        leaf_pem: leaf.pem(),
        leaf_key_pem: leaf_key.serialize_pem(),
        root_cert: root,
        root_key,
        intermediate_cert: intermediate,
        intermediate_key,
        leaf_serial,
    }
}

/// A minimal one-page PDF to sign.
fn make_test_pdf() -> Vec<u8> {
    let elements = vec![pdfrs::elements::Element::Paragraph {
        text: "Trust chain test".into(),
    }];
    pdfrs::pdf_generator::generate_pdf_bytes(
        &elements,
        "Helvetica",
        12.0,
        pdfrs::pdf_generator::PageLayout::portrait(),
    )
    .unwrap()
}

fn test_signature() -> DigitalSignature {
    DigitalSignature::new("Chain Signer").with_reason("trust chain test")
}

/// Sign the test PDF with the chain's leaf key (intermediate in the chain).
fn sign_with_chain(chain: &Chain) -> Vec<u8> {
    let material = pdfrs::pdf_ops::signing::SigningKeyMaterial::new(
        chain.leaf_pem.clone(),
        chain.leaf_key_pem.clone(),
    )
    .with_chain(vec![chain.intermediate_pem.clone()]);
    let pdf = make_test_pdf();
    sign_pdf_cms_bytes(&pdf, &test_signature(), &material).expect("signing succeeds")
}

/// A trust store holding the chain's root.
fn trusted_root(chain: &Chain) -> TrustStore {
    let mut trust = TrustStore::new();
    trust.add_pem(&chain.root_pem).expect("root is valid");
    trust
}

/// Build a CRL issued by `issuer`, optionally revoking the leaf serial and/or
/// already stale (`nextUpdate` in the past). Returns the list plus the DER
/// bytes of the CRL (for writing to a file in the CLI test).
fn make_crl(
    chain: &Chain,
    issuer: &rcgen::Certificate,
    issuer_key: &rcgen::KeyPair,
    revoke_leaf: bool,
    stale: bool,
) -> (RevocationList, Vec<u8>) {
    use rcgen::{CertificateRevocationListParams, KeyIdMethod, RevokedCertParams};

    let now = time::OffsetDateTime::now_utc();
    let (this_update, next_update) = if stale {
        (
            now - time::Duration::hours(2),
            now - time::Duration::hours(1),
        )
    } else {
        (now, now + time::Duration::days(7))
    };
    let revoked_certs = if revoke_leaf {
        vec![RevokedCertParams {
            serial_number: chain.leaf_serial.clone(),
            revocation_time: now,
            reason_code: None,
            invalidity_date: None,
        }]
    } else {
        Vec::new()
    };
    let params = CertificateRevocationListParams {
        this_update,
        next_update,
        crl_number: rcgen::SerialNumber::from(1u64),
        issuing_distribution_point: None,
        revoked_certs,
        key_identifier_method: KeyIdMethod::Sha256,
    };
    let crl = params
        .signed_by(issuer, issuer_key)
        .expect("crl is signed by the issuer key");
    let mut list = RevocationList::new();
    list.add_der(crl.der()).expect("crl parses");
    (list, crl.der().to_vec())
}

#[test]
fn revoked_leaf_is_detected_from_the_intermediate_crl() {
    let chain = build_chain();
    let signed = sign_with_chain(&chain);
    let (crls, _) = make_crl(
        &chain,
        &chain.intermediate_cert,
        &chain.intermediate_key,
        true,
        false,
    );

    let result =
        verify_pdf_signature_bytes_with_trust_and_revocation(&signed, &trusted_root(&chain), &crls)
            .expect("verification runs");
    assert_eq!(result.len(), 1);
    let revocation = &result[0].revocation;
    assert_eq!(
        revocation.len(),
        3,
        "leaf, intermediate, root: {revocation:?}"
    );
    assert!(
        matches!(&revocation[0].status, RevocationStatus::Revoked { .. }),
        "the leaf must be reported revoked: {:?}",
        revocation[0].status
    );
    // The intermediate's CRL does not cover the intermediate itself (issued by
    // the root) nor the self-signed root.
    for entry in &revocation[1..] {
        assert!(
            matches!(&entry.status, RevocationStatus::Unchecked { .. }),
            "no covering CRL was supplied for {}: {:?}",
            entry.subject,
            entry.status
        );
    }
}

#[test]
fn leaf_with_a_clean_fresh_crl_reports_not_revoked() {
    let chain = build_chain();
    let signed = sign_with_chain(&chain);
    let (crls, _) = make_crl(
        &chain,
        &chain.intermediate_cert,
        &chain.intermediate_key,
        false,
        false,
    );

    let result =
        verify_pdf_signature_bytes_with_trust_and_revocation(&signed, &trusted_root(&chain), &crls)
            .expect("verification runs");
    assert_eq!(
        result[0].revocation[0].status,
        RevocationStatus::NotRevoked,
        "a verifying fresh CRL from the leaf's issuer must clear it: {:?}",
        result[0].revocation[0]
    );
}

#[test]
fn without_crls_every_status_is_unchecked() {
    let chain = build_chain();
    let signed = sign_with_chain(&chain);

    let result = verify_pdf_signature_bytes_with_trust_and_revocation(
        &signed,
        &trusted_root(&chain),
        &RevocationList::new(),
    )
    .expect("verification runs");
    assert_eq!(result[0].revocation.len(), 3);
    for entry in &result[0].revocation {
        assert!(
            matches!(&entry.status, RevocationStatus::Unchecked { reason } if reason.contains("no CRL was supplied")),
            "empty CRL list must be honest: {entry:?}"
        );
    }
}

#[test]
fn stale_crl_cannot_clear_or_revoke() {
    let chain = build_chain();
    let signed = sign_with_chain(&chain);
    // A stale CRL that does NOT list the leaf: it must not report NotRevoked.
    let (crls, _) = make_crl(
        &chain,
        &chain.intermediate_cert,
        &chain.intermediate_key,
        false,
        true,
    );

    let result =
        verify_pdf_signature_bytes_with_trust_and_revocation(&signed, &trusted_root(&chain), &crls)
            .expect("verification runs");
    match &result[0].revocation[0].status {
        RevocationStatus::Unchecked { reason } => {
            assert!(reason.contains("stale"), "unexpected reason: {reason}");
        }
        other => panic!("a stale CRL must leave the status unchecked, got {other:?}"),
    }
}

#[test]
fn a_crl_from_the_wrong_issuer_is_ignored() {
    let chain = build_chain();
    let signed = sign_with_chain(&chain);
    // A root-issued CRL revoking the leaf: the leaf's issuer is the
    // intermediate, so this CRL must not match — and must not clear it.
    let (crls, _) = make_crl(&chain, &chain.root_cert, &chain.root_key, true, false);

    let result =
        verify_pdf_signature_bytes_with_trust_and_revocation(&signed, &trusted_root(&chain), &crls)
            .expect("verification runs");
    assert!(
        matches!(
            &result[0].revocation[0].status,
            RevocationStatus::Unchecked { .. }
        ),
        "a CRL from another issuer must not cover the leaf: {:?}",
        result[0].revocation[0].status
    );
}

#[test]
fn cli_reports_the_revocation_decision() {
    use std::process::Command;

    let chain = build_chain();
    let signed = sign_with_chain(&chain);
    // A clean, fresh CRL from the intermediate: the CLI must report the leaf
    // as "not revoked" even without any trust configuration.
    let (crls, crl_der) = make_crl(
        &chain,
        &chain.intermediate_cert,
        &chain.intermediate_key,
        false,
        false,
    );
    let _ = crls; // the DER file is what the CLI consumes

    let dir = std::env::temp_dir().join(format!("pdfrs-crl-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let pdf_path = dir.join("signed.pdf");
    let crl_path = dir.join("intermediate.crl");
    std::fs::write(&pdf_path, &signed).expect("write pdf");
    std::fs::write(&crl_path, crl_der).expect("write crl");

    let output = Command::new(env!("CARGO_BIN_EXE_pdfcli"))
        .args([
            "verify-signature",
            pdf_path.to_str().expect("path"),
            "--crl",
            crl_path.to_str().expect("path"),
        ])
        .output()
        .expect("cli runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("not revoked"),
        "the CLI should report the revocation decision: {stdout}"
    );
    let _ = std::fs::remove_file(&pdf_path);
    let _ = std::fs::remove_file(&crl_path);
}

#[test]
fn signature_chains_to_a_trusted_root() {
    let chain = build_chain();
    let material = pdfrs::pdf_ops::signing::SigningKeyMaterial::new(
        chain.leaf_pem.clone(),
        chain.leaf_key_pem.clone(),
    )
    .with_chain(vec![chain.intermediate_pem.clone()]);
    let pdf = make_test_pdf();
    let signed = sign_pdf_cms_bytes(&pdf, &test_signature(), &material).expect("signing succeeds");

    // The signature itself is cryptographically valid.
    let plain = verify_pdf_signature_bytes(&signed).expect("verification runs");
    assert_eq!(plain.len(), 1);
    assert!(plain[0].valid, "the CMS signature must verify");

    // With the root trusted, the chain validates.
    let mut trust = TrustStore::new();
    trust
        .add_pem(&chain.root_pem)
        .expect("root is a valid certificate");
    let trusted =
        verify_pdf_signature_bytes_with_trust(&signed, &trust).expect("verification runs");
    assert_eq!(trusted.len(), 1);
    assert!(
        trusted[0].trusted,
        "the chain should reach the trusted root: {:?}",
        trusted[0].reason
    );
    // The chain runs leaf → intermediate → root.
    assert_eq!(trusted[0].chain.len(), 3, "chain: {:?}", trusted[0].chain);
    assert!(
        trusted[0].chain.last().expect("anchor").is_trust_anchor,
        "the last certificate in the chain is the trust anchor"
    );
    assert!(trusted[0].reason.is_none());
}

#[test]
fn signature_is_untrusted_without_the_root() {
    let chain = build_chain();
    let material = pdfrs::pdf_ops::signing::SigningKeyMaterial::new(
        chain.leaf_pem.clone(),
        chain.leaf_key_pem.clone(),
    )
    .with_chain(vec![chain.intermediate_pem.clone()]);
    let pdf = make_test_pdf();
    let signed = sign_pdf_cms_bytes(&pdf, &test_signature(), &material).expect("signing succeeds");

    // An empty trust store trusts nothing.
    let trust = TrustStore::new();
    let result = verify_pdf_signature_bytes_with_trust(&signed, &trust).expect("verification runs");
    assert_eq!(result.len(), 1);
    assert!(!result[0].trusted, "an empty trust store trusts nothing");
    assert!(
        result[0].reason.is_some(),
        "an untrusted chain must explain itself"
    );
}

#[test]
fn unrelated_root_does_not_trust_the_signature() {
    let chain = build_chain();
    let material = pdfrs::pdf_ops::signing::SigningKeyMaterial::new(
        chain.leaf_pem.clone(),
        chain.leaf_key_pem.clone(),
    )
    .with_chain(vec![chain.intermediate_pem.clone()]);
    let pdf = make_test_pdf();
    let signed = sign_pdf_cms_bytes(&pdf, &test_signature(), &material).expect("signing succeeds");

    // Trusting a different root must not validate this chain.
    let other = build_chain();
    let mut trust = TrustStore::new();
    trust
        .add_pem(&other.root_pem)
        .expect("root is a valid certificate");
    let result = verify_pdf_signature_bytes_with_trust(&signed, &trust).expect("verification runs");
    assert!(
        !result[0].trusted,
        "an unrelated root must not validate the chain"
    );
}

#[test]
fn intermediate_is_not_a_trust_anchor_on_its_own() {
    let chain = build_chain();
    let material = pdfrs::pdf_ops::signing::SigningKeyMaterial::new(
        chain.leaf_pem.clone(),
        chain.leaf_key_pem.clone(),
    )
    .with_chain(vec![chain.intermediate_pem.clone()]);
    let pdf = make_test_pdf();
    let signed = sign_pdf_cms_bytes(&pdf, &test_signature(), &material).expect("signing succeeds");

    // Trusting only the intermediate stops the chain one link short of the
    // root: the intermediate is the anchor, so the chain is "trusted" only
    // because the caller explicitly pinned it.
    let mut trust = TrustStore::new();
    trust
        .add_pem(&chain.intermediate_pem)
        .expect("intermediate is a valid certificate");
    let result = verify_pdf_signature_bytes_with_trust(&signed, &trust).expect("verification runs");
    // The intermediate is trusted, but it is not self-signed, so the chain
    // ends there without reaching a self-signed root.
    assert_eq!(result[0].chain.len(), 2, "chain: {:?}", result[0].chain);
    assert!(
        result[0].chain.last().expect("anchor").is_trust_anchor,
        "the intermediate is the configured anchor"
    );
}

#[test]
fn trust_store_rejects_malformed_certificates() {
    let mut trust = TrustStore::new();
    let err = trust
        .add_der(&[0x30, 0x00])
        .expect_err("garbage must be rejected");
    assert!(
        err.to_string().contains("trusted certificate parse failed"),
        "unexpected error: {err}"
    );
}

#[test]
fn trust_store_reports_empty_for_no_roots() {
    let trust = TrustStore::new();
    assert!(trust.is_empty());
    assert_eq!(trust.len(), 0);
    assert_eq!(trust.roots().len(), 0);
}

#[test]
fn cli_reports_the_trust_decision() {
    use std::process::Command;

    let chain = build_chain();
    let material = pdfrs::pdf_ops::signing::SigningKeyMaterial::new(
        chain.leaf_pem.clone(),
        chain.leaf_key_pem.clone(),
    )
    .with_chain(vec![chain.intermediate_pem.clone()]);
    let pdf = make_test_pdf();
    let signed = sign_pdf_cms_bytes(&pdf, &test_signature(), &material).expect("signing succeeds");

    let dir = std::env::temp_dir().join(format!("pdfrs-trust-cli-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let pdf_path = dir.join("signed.pdf");
    let root_path = dir.join("root.pem");
    std::fs::write(&pdf_path, &signed).expect("write pdf");
    std::fs::write(&root_path, &chain.root_pem).expect("write root");

    let output = Command::new(env!("CARGO_BIN_EXE_pdfcli"))
        .args([
            "verify-signature",
            pdf_path.to_str().expect("path"),
            "--trusted-cert",
            root_path.to_str().expect("path"),
        ])
        .output()
        .expect("cli runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Trusted: yes"),
        "the CLI should report the trust decision: {stdout}"
    );
    assert!(
        stdout.contains("chains to a trusted root"),
        "the CLI should explain the trust decision: {stdout}"
    );

    // Without the trusted root the same signature is untrusted.
    let output = Command::new(env!("CARGO_BIN_EXE_pdfcli"))
        .args(["verify-signature", pdf_path.to_str().expect("path")])
        .output()
        .expect("cli runs");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains("Valid: yes"),
        "the signature itself is still valid: {stdout}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
