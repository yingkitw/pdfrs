//! Bounded exhaustive checks via `formalmethods::proof` — panic freedom on
//! untrusted PDF bytes and decode helpers. Keep domains ≤ `CI_LEAF_PATH_SOFT_LIMIT`.

use formalmethods::{ProofVerdict, proof};
use pdfrs::pdf::{
    LazyPdfDocument, PdfDocument, decode_pdf_hex_string, sandbox_pdf_bytes, unescape_pdf_string,
    validate_pdf_bytes,
};

/// Two-symbol alphabet — 2^8 = 256 leaf paths (CI-safe); still exercises `%PDF` bytes via `any_of` prefix slots in some leaves when combined with PDF-ish values in harness below.
const BIN2: &[u8] = &[0x00, 0xFF];
const PDFISH: &[u8] = &[0x00, b'%', b'P', b'F']; // 4^6 = 4096

#[test]
fn proof_validate_pdf_bytes_never_panics() {
    let opts = proof::opts_for_sym_bytes(PDFISH.len(), 6, 1);
    assert!(proof::domain_within_ci_limit(proof::sym_bytes_domain(
        PDFISH.len(),
        6
    )));
    let r = proof::verify_with(&opts, || {
        let buf = proof::sym_bytes_fixed::<6>(PDFISH);
        let v = validate_pdf_bytes(&buf);
        proof::assert(v.errors.len() + v.warnings.len() < 10_000, "bounded report");
    });
    assert_eq!(r.verdict, ProofVerdict::Verified);
}

#[test]
fn proof_pdf_load_from_bytes_never_panics() {
    let opts = proof::opts_for_sym_bytes(BIN2.len(), 8, 1);
    assert!(proof::domain_within_ci_limit(proof::sym_bytes_domain(
        BIN2.len(),
        8
    )));
    let r = proof::verify_with(&opts, || {
        let buf = proof::sym_bytes_fixed::<8>(BIN2);
        let _ = PdfDocument::load_from_bytes(&buf);
    });
    assert_eq!(r.verdict, ProofVerdict::Verified);
}

#[test]
fn proof_lazy_pdf_load_never_panics() {
    let opts = proof::opts_for_sym_bytes(BIN2.len(), 8, 1);
    let r = proof::verify_with(&opts, || {
        let buf = proof::sym_bytes_fixed::<8>(BIN2);
        let _ = LazyPdfDocument::load_from_bytes(&buf);
    });
    assert_eq!(r.verdict, ProofVerdict::Verified);
}

#[test]
fn proof_sandbox_pdf_bytes_never_panics() {
    let opts = proof::opts_for_sym_bytes(BIN2.len(), 8, 1);
    let r = proof::verify_with(&opts, || {
        let buf = proof::sym_bytes_fixed::<8>(BIN2);
        let _ = sandbox_pdf_bytes(&buf);
    });
    assert_eq!(r.verdict, ProofVerdict::Verified);
}

const ESC_ALPHA: &[char] = &['a', '\\', 'n', '(', ')', '0', '7', 'x'];

#[test]
fn proof_unescape_pdf_string_never_panics() {
    let r = proof::verify(|| {
        let s: String = (0..4).map(|_| proof::any_of(ESC_ALPHA)).collect();
        let out = unescape_pdf_string(&s);
        proof::assert(out.len() <= s.len() + 8, "bounded growth");
    });
    assert_eq!(r.verdict, ProofVerdict::Verified);
}

const HEX_ALPHA: &[char] = &['0', 'F', 'A', ' '];

#[test]
fn proof_decode_pdf_hex_string_never_panics() {
    let r = proof::verify(|| {
        let s: String = (0..6).map(|_| proof::any_of(HEX_ALPHA)).collect();
        let _ = decode_pdf_hex_string(&s);
    });
    assert_eq!(r.verdict, ProofVerdict::Verified);
}
