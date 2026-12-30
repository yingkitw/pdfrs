//! CRL-based certificate revocation checking for PDF signature verification.
//!
//! OCSP requires a network responder and stays out of scope. CRLs, however,
//! are files: the caller supplies them (for example, downloaded out of band or
//! provided alongside the document), and this module evaluates them offline.
//! The result is **honest**: a certificate is only ever reported as "not
//! revoked" when a CRL was supplied that (a) names the certificate's issuer as
//! its issuer, (b) carries a signature that verifies with that issuer's public
//! key, and (c) is fresh (`nextUpdate` has not passed). Anything else is
//! reported as [`RevocationStatus::Unchecked`] with the reason.
//!
//! Scope: this is a single-CRL-per-issuer check without indirect CRLs,
//! distribution points, or `IDP` restrictions (RFC 5280 §6.3 simplified).
//! Algorithm support matches the trust module: RSA PKCS#1 v1.5 and ECDSA
//! P-256, both with SHA-256.

use std::time::{SystemTime, UNIX_EPOCH};

use der::asn1::{AnyRef, BitStringRef, ObjectIdentifier, UintRef};
use der::{Decode, DecodeValue, Encode, FixedTag, Reader, Tag};
use x509_cert::certificate::Certificate;
use x509_cert::time::Time;

use super::trust::{
    MAX_CHAIN_DEPTH, display_name, find_issuer, tbs_bytes, time_to_unix, to_hex,
    verify_signature_value,
};
use crate::error::{PdfError, Result};

/// OID of `sha256WithRSAEncryption` (trust module's table).
const SHA256_WITH_RSA: &[u8] = &[0x2A, 0x86, 0x48, 0x86, 0xF7, 0x0D, 0x01, 0x01, 0x0B];
/// OID of `ecdsa-with-SHA256` (trust module's table).
const ECDSA_WITH_SHA256: &[u8] = &[0x2A, 0x86, 0x48, 0xCE, 0x3D, 0x04, 0x03, 0x02];

/// The revocation status of one certificate in the chain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevocationStatus {
    /// A verifying, fresh CRL issued by this certificate's issuer covers it,
    /// and its serial is not on the list.
    NotRevoked,
    /// A verifying, fresh CRL issued by this certificate's issuer lists it.
    Revoked {
        /// When the certificate was revoked (seconds since the Unix epoch).
        revoked_at: u64,
    },
    /// Revocation could not be determined. The reason explains which of the
    /// honest preconditions failed (no CRL supplied, issuer unknown, CRL
    /// signature invalid, or the CRL is stale). Never treat this as "valid".
    Unchecked { reason: String },
}

/// One chain certificate with its revocation status.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CertificateRevocation {
    /// Subject distinguished name (best effort, human readable).
    pub subject: String,
    /// Serial number of the certificate, lower-case hex.
    pub serial_hex: String,
    /// Position in the chain: 0 is the signer's certificate.
    pub depth: usize,
    /// The evaluated status.
    pub status: RevocationStatus,
}

/// A parsed CRL together with the exact bytes its signature covers.
#[derive(Debug, Clone)]
struct ParsedCrl {
    /// DER encoding of the `issuer` name, for matching a certificate's issuer.
    issuer_name_der: Vec<u8>,
    /// `thisUpdate` (seconds since the Unix epoch).
    this_update: u64,
    /// `nextUpdate`, when present (seconds since the Unix epoch).
    next_update: Option<u64>,
    /// Revoked serials (raw big-endian bytes) with revocation dates.
    revoked: Vec<(Vec<u8>, u64)>,
    /// `signatureAlgorithm` OID.
    algorithm_oid: Vec<u8>,
    /// `signatureValue` bytes.
    signature: Vec<u8>,
    /// The `tbsCertList` TLV — the exact bytes the signature covers.
    tbs: Vec<u8>,
}

/// A collection of CRLs the caller supplies for offline revocation checking.
#[derive(Debug, Clone, Default)]
pub struct RevocationList {
    crls: Vec<ParsedCrl>,
}

impl RevocationList {
    /// An empty list (every certificate will report `Unchecked`).
    pub fn new() -> Self {
        Self::default()
    }

    /// Parse a CRL from DER bytes. Unparseable CRLs are rejected so a typo is
    /// reported instead of silently never matching.
    pub fn add_der(&mut self, der: &[u8]) -> Result<()> {
        let parsed = parse_certificate_list(der).map_err(|e| {
            PdfError::Crypto(format!("certificate revocation list parse failed: {e}"))
        })?;
        self.crls.push(parsed);
        Ok(())
    }

    /// Add CRLs from a PEM document (`-----BEGIN X509 CRL-----` blocks,
    /// possibly several).
    pub fn add_pem(&mut self, pem: &str) -> Result<()> {
        for der in split_pem_crls(pem)? {
            self.add_der(&der)?;
        }
        Ok(())
    }

    /// Load a CRL from a file; PEM is detected by the `-----BEGIN` marker,
    /// anything else is treated as DER.
    pub fn add_file(&mut self, path: impl AsRef<std::path::Path>) -> Result<()> {
        let raw = std::fs::read(path)?;
        if raw
            .iter()
            .take(64)
            .all(|&b| b.is_ascii_whitespace() || b.is_ascii_graphic())
            && raw.windows(5).any(|w| w == b"BEGIN")
        {
            let text = String::from_utf8_lossy(&raw);
            self.add_pem(&text)?;
        } else {
            self.add_der(&raw)?;
        }
        Ok(())
    }

    /// Construct a list holding the CRL from a single file.
    pub fn from_file(path: impl AsRef<std::path::Path>) -> Result<Self> {
        let mut list = Self::new();
        list.add_file(path)?;
        Ok(list)
    }

    /// Number of CRLs in the list.
    pub fn len(&self) -> usize {
        self.crls.len()
    }

    /// True when no CRLs are configured.
    pub fn is_empty(&self) -> bool {
        self.crls.is_empty()
    }
}

/// Check every certificate of a signature's chain against the supplied CRLs.
///
/// `leaf_der` is the signer's certificate; `pool` holds the certificates
/// carried by the signature (intermediates) and `trust` the trusted roots —
/// both are searched for issuer certificates, which are needed to verify the
/// CRL signatures. The chain is walked exactly as in
/// [`super::trust::evaluate_chain`]: leaf first, then issuers.
pub fn evaluate_revocation(
    leaf_der: &[u8],
    pool: &[Vec<u8>],
    trust: &super::trust::TrustStore,
    crls: &RevocationList,
) -> Vec<CertificateRevocation> {
    let mut entries = Vec::new();
    let mut current = leaf_der.to_vec();
    let mut visited: Vec<Vec<u8>> = Vec::new();

    for depth in 0..MAX_CHAIN_DEPTH {
        if visited.contains(&current) {
            break; // chain loop: stop reporting; the trust evaluation flags it
        }
        visited.push(current.clone());

        let Ok(cert) = Certificate::from_der(&current) else {
            break;
        };

        let status = if crls.is_empty() {
            RevocationStatus::Unchecked {
                reason: "no CRL was supplied".to_string(),
            }
        } else {
            check_certificate(&cert, &current, pool, trust, crls)
        };

        entries.push(CertificateRevocation {
            subject: display_name(&cert.tbs_certificate.subject.to_der().unwrap_or_default()),
            serial_hex: to_hex(strip_leading_zeros(
                cert.tbs_certificate.serial_number.as_bytes(),
            )),
            depth,
            status,
        });

        // Walk to the issuer; a self-signed anchor (or an issuer that is not
        // available) ends the walk. A root CRL issued by the root itself is
        // therefore reported as unchecked — a documented limitation.
        let Some(issuer_der) = find_issuer(&cert, &current, pool, trust) else {
            break;
        };
        current = issuer_der;
    }

    entries
}

/// Check one certificate against the CRLs (RFC 5280 §6.3, simplified).
fn check_certificate(
    cert: &Certificate,
    cert_der: &[u8],
    pool: &[Vec<u8>],
    trust: &super::trust::TrustStore,
    crls: &RevocationList,
) -> RevocationStatus {
    let Ok(issuer_name) = cert.tbs_certificate.issuer.to_der() else {
        return RevocationStatus::Unchecked {
            reason: "certificate issuer name could not be encoded".to_string(),
        };
    };
    let serial = cert.tbs_certificate.serial_number.as_bytes();

    // The issuer certificate is needed to verify CRL signatures. The same
    // lookup the chain builder uses keeps the two decisions consistent.
    let issuer_der = find_issuer(cert, cert_der, pool, trust);

    let mut covered = false;
    let mut first_problem: Option<String> = None;

    for crl in &crls.crls {
        if crl.issuer_name_der != issuer_name {
            continue;
        }

        let Some(issuer_der) = &issuer_der else {
            first_problem = first_problem.or_else(|| {
                Some(
                    "CRL for this issuer was supplied, but the issuer certificate is unknown"
                        .to_string(),
                )
            });
            continue;
        };
        let Ok(issuer) = Certificate::from_der(issuer_der) else {
            first_problem = first_problem
                .or_else(|| Some("issuer certificate could not be parsed".to_string()));
            continue;
        };

        // A CRL only counts when its signature verifies with the issuing key.
        if crl.algorithm_oid != SHA256_WITH_RSA && crl.algorithm_oid != ECDSA_WITH_SHA256 {
            first_problem = first_problem
                .or_else(|| Some("CRL signature algorithm is not supported".to_string()));
            continue;
        }
        if !verify_signature_value(&crl.algorithm_oid, &crl.signature, &crl.tbs, &issuer) {
            first_problem =
                first_problem.or_else(|| Some("CRL signature did not verify".to_string()));
            continue;
        }

        // Freshness: `thisUpdate` must not be in the future and `nextUpdate`
        // must not have passed. A stale CRL cannot clear or revoke anything.
        let now = now_unix();
        if now < crl.this_update {
            first_problem =
                first_problem.or_else(|| Some("CRL is not valid yet (thisUpdate)".to_string()));
            continue;
        }
        if crl.next_update.map(|next| now > next).unwrap_or(false) {
            first_problem =
                first_problem.or_else(|| Some("CRL is stale (nextUpdate has passed)".to_string()));
            continue;
        }

        covered = true;
        if let Some((_, revoked_at)) = crl.revoked.iter().find(|(revoked_serial, _)| {
            strip_leading_zeros(revoked_serial) == strip_leading_zeros(serial)
        }) {
            return RevocationStatus::Revoked {
                revoked_at: *revoked_at,
            };
        }
    }

    if covered {
        RevocationStatus::NotRevoked
    } else {
        RevocationStatus::Unchecked {
            reason: first_problem.unwrap_or_else(|| {
                "no CRL issued by this certificate's issuer was supplied".to_string()
            }),
        }
    }
}

fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// Strip leading zero bytes so serials encoded by different producers compare
/// equal (INTEGER magnitude, big-endian).
fn strip_leading_zeros(bytes: &[u8]) -> &[u8] {
    let mut start = 0usize;
    while start + 1 < bytes.len() && bytes[start] == 0 {
        start += 1;
    }
    &bytes[start..]
}

/// Split a PEM document into the DER of each CRL block it contains.
fn split_pem_crls(pem: &str) -> Result<Vec<Vec<u8>>> {
    const LABELS: [&str; 2] = ["X509 CRL", "CERTIFICATE REVOCATION LIST"];
    let mut out = Vec::new();
    for label in LABELS {
        let begin = format!("-----BEGIN {label}-----");
        let end = format!("-----END {label}-----");
        let mut rest = pem;
        while let Some(start) = rest.find(&begin) {
            let after = &rest[start + begin.len()..];
            let Some(end_idx) = after.find(&end) else {
                break;
            };
            let body: String = after[..end_idx]
                .chars()
                .filter(|c| !c.is_ascii_whitespace())
                .collect();
            out.push(crate::security::certificates::pem_body_to_der(&body)?);
            rest = &after[end_idx + end.len()..];
        }
    }
    if out.is_empty() {
        return Err(PdfError::Crypto(
            "no PEM CRL block found in the revocation list input".into(),
        ));
    }
    Ok(out)
}

/// One entry of `revokedCertificates`.
#[derive(Debug, Clone)]
struct RevokedEntry {
    serial: Vec<u8>,
    revoked_at: u64,
}

impl<'a> DecodeValue<'a> for RevokedEntry {
    fn decode_value<R: Reader<'a>>(reader: &mut R, _header: der::Header) -> der::Result<Self> {
        let serial = reader.decode::<UintRef<'_>>()?.as_bytes().to_vec();
        let revoked_at = time_to_unix(&reader.decode::<Time>()?).unwrap_or(0);
        // crlEntryExtensions [0] EXPLICIT Extensions OPTIONAL
        // (constructed, context-specific tag 0 → first byte 0xA0)
        if reader.peek_byte() == Some(0xA0) {
            let _extensions = reader.decode::<AnyRef<'_>>()?;
        }
        Ok(RevokedEntry { serial, revoked_at })
    }
}

impl FixedTag for RevokedEntry {
    const TAG: Tag = Tag::Sequence;
}

/// Parse a `CertificateList` (RFC 5280 §5.1).
fn parse_certificate_list(bytes: &[u8]) -> der::Result<ParsedCrl> {
    // The signature covers the tbsCertList TLV exactly; extract it from the
    // original bytes rather than re-encoding (same rationale as certificates).
    // The outer parse below validates the structure first, so the extraction
    // can only fail on non-minimal encodings.
    let any = AnyRef::from_der(bytes)?;
    let tbs =
        tbs_bytes(bytes).ok_or_else(|| der::Error::new(der::ErrorKind::Failed, 0u8.into()))?;

    any.sequence(|reader| {
        // tbsCertList SEQUENCE.
        let mut crl = reader.decode::<AnyRef<'_>>()?.sequence(|r| {
            let _version = r.decode::<Option<u8>>()?; // INTEGER OPTIONAL (v2 = 1)
            let algorithm_oid = parse_algorithm_identifier(r)?;
            let issuer = r.decode::<AnyRef<'_>>()?;
            let this_update = time_to_unix(&r.decode::<Time>()?).unwrap_or(0);
            let next_update = r.decode::<Option<Time>>()?.and_then(|t| time_to_unix(&t));
            // revokedCertificates SEQUENCE OF RevokedEntry OPTIONAL — the
            // wrapper and every entry share the SEQUENCE tag, so the wrapper
            // is decoded explicitly and entries looped on its inner reader.
            let mut revoked = Vec::new();
            if r.peek_byte() == Some(0x30) {
                r.decode::<AnyRef<'_>>()?.sequence(|entries| {
                    while entries.peek_byte() == Some(0x30) {
                        let entry = entries.decode::<RevokedEntry>()?;
                        revoked.push((entry.serial, entry.revoked_at));
                    }
                    Ok(())
                })?;
            }
            // crlExtensions [0] EXPLICIT Extensions OPTIONAL — ignored.
            let _extensions = r.decode::<Option<AnyRef<'_>>>()?;

            Ok(ParsedCrl {
                issuer_name_der: issuer.to_der()?,
                this_update,
                next_update,
                revoked,
                algorithm_oid,
                signature: Vec::new(),
                tbs,
            })
        })?;

        // signatureAlgorithm SEQUENCE and signatureValue BIT STRING.
        crl.algorithm_oid = parse_algorithm_identifier(reader)?;
        crl.signature = reader.decode::<BitStringRef<'_>>()?.raw_bytes().to_vec();
        Ok(crl)
    })
}

/// Parse an `AlgorithmIdentifier` and return its OID bytes.
fn parse_algorithm_identifier<'a, R: Reader<'a>>(reader: &mut R) -> der::Result<Vec<u8>> {
    reader.decode::<AnyRef<'_>>()?.sequence(|r| {
        let oid = r.decode::<ObjectIdentifier>()?;
        let _parameters = r.decode::<Option<AnyRef<'_>>>()?;
        Ok(oid.as_bytes().to_vec())
    })
}
