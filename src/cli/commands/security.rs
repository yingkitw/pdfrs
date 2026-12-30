//! `security` subcommand handlers.

use pdfrs::{pdf, pdf_ops, security};

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_sign(
    input: String,
    output: String,
    signer: String,
    reason: Option<String>,
    location: Option<String>,
    contact: Option<String>,
    certificate: Option<String>,
    key: Option<String>,
    cert_id: Option<String>,
    cert_store: String,
) {
    {
        let cert = match (&certificate, &cert_id) {
            (Some(path), _) => Some(security::load_certificate_pem("signing-cert", path)),
            (_, Some(id)) => {
                Some(security::CertificateStore::open(&cert_store).and_then(|store| store.get(id)))
            }
            _ => None,
        };

        let cert = match cert {
            Some(Ok(c)) => Some(c),
            Some(Err(e)) => {
                eprintln!("Error loading certificate: {e}");
                return;
            }
            None => None,
        };

        let signer_name = if signer.is_empty() {
            cert.as_ref()
                .map(|c| c.subject.clone())
                .unwrap_or_else(|| "Unknown Signer".to_string())
        } else {
            signer
        };

        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let date = format!("{}0000+0000", now);
        let sig = security::DigitalSignature::new(&signer_name).with_date(date);
        let sig = if let Some(r) = reason {
            sig.with_reason(r)
        } else {
            sig
        };
        let sig = if let Some(l) = location {
            sig.with_location(l)
        } else {
            sig
        };
        let sig = if let Some(c) = contact {
            sig.with_contact_info(c)
        } else {
            sig
        };

        // A private key switches to real cryptographic PKCS#7/CMS signing.
        if let Some(key_path) = &key {
            #[cfg(feature = "sign")]
            {
                let cert_pem = match &certificate {
                    Some(path) => std::fs::read_to_string(path),
                    None => match &cert {
                        Some(c) => Ok(c.pem.clone()),
                        None => {
                            eprintln!(
                                "Error: --key requires a certificate (--certificate or --cert-id)"
                            );
                            return;
                        }
                    },
                };
                let key_pem = std::fs::read_to_string(key_path);
                let (cert_pem, key_pem) = match (cert_pem, key_pem) {
                    (Ok(c), Ok(k)) => (c, k),
                    (Err(e), _) | (_, Err(e)) => {
                        eprintln!("Error reading signing material: {e}");
                        return;
                    }
                };
                let material = pdf_ops::signing::SigningKeyMaterial::new(cert_pem, key_pem);
                match pdf_ops::sign_pdf_cms(&input, &output, &sig, &material) {
                    Ok(_) => println!("Successfully signed {input} -> {output}"),
                    Err(e) => eprintln!("Error signing PDF: {e}"),
                }
                return;
            }
            #[cfg(not(feature = "sign"))]
            {
                let _ = key_path;
                eprintln!("Error: cryptographic signing requires building with the `sign` feature");
                return;
            }
        }

        if cert.is_none() {
            eprintln!(
                "Warning: signing without a private key produces a STRUCTURE-ONLY placeholder \
                 signature that cannot be verified. Pass --key and --certificate for a real \
                 cryptographic signature."
            );
        }
        match pdf_ops::sign_pdf_with_certificate(&input, &output, &sig, cert.as_ref()) {
            Ok(_) => {
                println!("Successfully signed {} -> {}", input, output);
                if let Some(c) = &cert {
                    println!("  Certificate: {} ({})", c.id, c.fingerprint_sha256);
                }
            }
            Err(e) => eprintln!("Error signing PDF: {}", e),
        }
    }
}

pub(crate) fn cmd_import_certificate(
    id: String,
    file: String,
    subject: Option<String>,
    store: String,
) {
    match security::CertificateStore::open(&store) {
        Ok(cert_store) => match cert_store.import(&id, &file, subject.as_deref()) {
            Ok(cert) => {
                println!("Imported certificate '{}' into {}", id, store);
                println!("  Subject: {}", cert.subject);
                println!("  Fingerprint (SHA-256): {}", cert.fingerprint_sha256);
            }
            Err(e) => eprintln!("Error importing certificate: {}", e),
        },
        Err(e) => eprintln!("Error opening certificate store: {}", e),
    }
}

pub(crate) fn cmd_list_certificates(store: String) {
    match security::CertificateStore::open(&store) {
        Ok(cert_store) => match cert_store.list() {
            Ok(certs) => {
                if certs.is_empty() {
                    println!("No certificates in {}", store);
                } else {
                    println!("Certificates in {}:", store);
                    for cert in certs {
                        println!(
                            "  {} — {} [{}]",
                            cert.id, cert.subject, cert.fingerprint_sha256
                        );
                    }
                }
            }
            Err(e) => eprintln!("Error listing certificates: {}", e),
        },
        Err(e) => eprintln!("Error opening certificate store: {}", e),
    }
}

pub(crate) fn cmd_verify_signature(
    input: String,
    trusted_cert: Vec<String>,
    trust_dir: Option<String>,
    crl: Vec<String>,
) {
    // A trust store turns the report from "the bytes were signed by the
    // embedded key" into "the key belongs to a trusted issuer"; CRLs add the
    // revocation decision for the chain certificates.
    #[cfg(feature = "sign")]
    if !trusted_cert.is_empty() || trust_dir.is_some() || !crl.is_empty() {
        let trust = match build_trust_store(&trusted_cert, trust_dir.as_deref()) {
            Ok(trust) => trust,
            Err(e) => {
                eprintln!("Error building the trust store: {}", e);
                return;
            }
        };
        let mut revocation = security::RevocationList::new();
        for path in &crl {
            if let Err(e) = revocation.add_file(path) {
                eprintln!("Error loading CRL {}: {}", path, e);
                return;
            }
        }
        match pdf_ops::verify_pdf_signature_bytes_with_trust_and_revocation(
            &read_input(&input),
            &trust,
            &revocation,
        ) {
            Ok(sigs) => {
                if sigs.is_empty() {
                    println!("No digital signatures found in {}", input);
                } else {
                    println!("Found {} signature(s) in {}:", sigs.len(), input);
                    for (i, sig) in sigs.iter().enumerate() {
                        println!("  Signature #{}:", i + 1);
                        println!("    Signer: {}", sig.signature.signer_name);
                        println!(
                            "    Valid: {}",
                            if sig.signature.valid {
                                "yes (cryptographically verified)"
                            } else {
                                "no (not a CMS signature or validation failed)"
                            }
                        );
                        println!(
                            "    Trusted: {}",
                            if sig.trusted {
                                "yes (chains to a trusted root)"
                            } else {
                                "no"
                            }
                        );
                        if let Some(reason) = &sig.reason {
                            println!("    Trust detail: {}", reason);
                        }
                        for cert in &sig.chain {
                            println!(
                                "    Chain: {}{}",
                                cert.subject,
                                if cert.is_trust_anchor {
                                    " [trusted root]"
                                } else {
                                    ""
                                }
                            );
                        }
                        for cert in &sig.revocation {
                            let name = if cert.subject.is_empty() {
                                format!("chain position {}", cert.depth)
                            } else {
                                cert.subject.clone()
                            };
                            println!(
                                "    Revocation [{}]: {}",
                                name,
                                revocation_status_line(&cert.status)
                            );
                        }
                    }
                }
            }
            Err(e) => eprintln!("Error verifying signatures: {}", e),
        }
        return;
    }
    #[cfg(not(feature = "sign"))]
    let _ = (&trusted_cert, &trust_dir, &crl);

    match pdf_ops::verify_pdf_signature(&input) {
        Ok(sigs) => {
            if sigs.is_empty() {
                println!("No digital signatures found in {}", input);
            } else {
                println!("Found {} signature(s) in {}:", sigs.len(), input);
                for (i, sig) in sigs.iter().enumerate() {
                    println!("  Signature #{}:", i + 1);
                    println!("    Signer: {}", sig.signer_name);
                    println!(
                        "    Valid: {}",
                        if sig.valid {
                            "yes (cryptographically verified)"
                        } else {
                            "no (not a CMS signature or validation failed)"
                        }
                    );
                    if let Some(ref reason) = sig.reason {
                        println!("    Reason: {}", reason);
                    }
                    if let Some(ref location) = sig.location {
                        println!("    Location: {}", location);
                    }
                    if let Some(ref date) = sig.date {
                        println!("    Date: {}", date);
                    }
                    if let Some(ref subject) = sig.certificate_subject {
                        println!("    Certificate subject: {}", subject);
                    }
                    if let Some(ref fp) = sig.certificate_fingerprint {
                        println!("    Certificate fingerprint: {}", fp);
                    }
                }
            }
        }
        Err(e) => eprintln!("Error verifying signatures: {}", e),
    }
}

/// One-line, honest rendering of a revocation status for the CLI report.
#[cfg(feature = "sign")]
fn revocation_status_line(status: &security::RevocationStatus) -> String {
    match status {
        security::RevocationStatus::NotRevoked => {
            "not revoked (covered by a fresh, verifying CRL)".to_string()
        }
        security::RevocationStatus::Revoked { revoked_at } => {
            format!("REVOKED at unix epoch {revoked_at}")
        }
        security::RevocationStatus::Unchecked { reason } => {
            format!("unchecked ({reason})")
        }
    }
}

/// Build a trust store from PEM files and/or a directory of PEM files.
#[cfg(feature = "sign")]
fn build_trust_store(
    trusted_cert: &[String],
    trust_dir: Option<&str>,
) -> Result<pdfrs::security::TrustStore, pdfrs::error::PdfError> {
    let mut store = pdfrs::security::TrustStore::new();
    for path in trusted_cert {
        let pem = std::fs::read_to_string(path)?;
        store.add_pem(&pem)?;
    }
    if let Some(dir) = trust_dir {
        let from_dir = pdfrs::security::TrustStore::from_directory(dir)?;
        store.extend(&from_dir);
    }
    Ok(store)
}

/// Read a PDF file into memory.
#[cfg(feature = "sign")]
fn read_input(path: &str) -> Vec<u8> {
    std::fs::read(path).unwrap_or_default()
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn cmd_protect(
    input: String,
    output: String,
    user_password: Option<String>,
    owner_password: Option<String>,
    algorithm: String,
    allow_print: bool,
    allow_copy: bool,
    allow_modify: bool,
    allow_annotate: bool,
    allow_fill_forms: bool,
    allow_extract: bool,
    allow_assemble: bool,
    allow_print_high_quality: bool,
    read_only: bool,
) {
    {
        // Check if at least one password is provided
        if user_password.is_none() && owner_password.is_none() {
            eprintln!(
                "Error: At least one of --user-password or --owner-password must be specified"
            );
            return;
        }

        // Parse encryption algorithm
        let encryption_algo = match algorithm.to_lowercase().as_str() {
            "rc4-40" => security::EncryptionAlgorithm::Rc4_40,
            "rc4-128" => security::EncryptionAlgorithm::Rc4_128,
            "aes-128" => security::EncryptionAlgorithm::Aes128,
            "aes-256" => security::EncryptionAlgorithm::Aes256,
            _ => {
                eprintln!(
                    "Error: Invalid algorithm '{}'. Valid options: rc4-40, rc4-128, aes-128, aes-256",
                    algorithm
                );
                return;
            }
        };

        // Create permissions
        let permissions = if read_only {
            security::PdfPermissions::read_only()
        } else {
            security::PdfPermissions {
                print: allow_print,
                copy: allow_copy,
                modify: allow_modify,
                annotate: allow_annotate,
                fill_forms: allow_fill_forms,
                extract: allow_extract,
                assemble: allow_assemble,
                print_high_quality: allow_print_high_quality,
            }
        };

        // Create security settings
        let mut sec = security::PdfSecurity::new()
            .with_encryption(encryption_algo)
            .with_permissions(permissions);

        if let Some(user_pwd) = user_password {
            sec = sec.with_user_password(user_pwd);
        }
        if let Some(owner_pwd) = owner_password {
            sec = sec.with_owner_password(owner_pwd);
        }

        // Validate security settings
        if let Err(e) = sec.validate() {
            eprintln!("Error: {}", e);
            return;
        }

        match pdf_ops::protect_pdf(&input, &output, &sec) {
            Ok(_) => println!("Successfully applied protection to {}", output),
            Err(e) => eprintln!("Error protecting PDF: {}", e),
        }
    }
}

pub(crate) fn cmd_sanitize_pdf(input: String, output: String) {
    match pdf::PdfDocument::load_from_file(&input) {
        Ok(mut doc) => {
            doc.sanitize();
            match std::fs::write(&output, doc.to_bytes()) {
                Ok(_) => println!("Sanitized PDF written to {}", output),
                Err(e) => eprintln!("Error writing sanitized PDF: {}", e),
            }
        }
        Err(e) => eprintln!("Error loading PDF: {}", e),
    }
}

pub(crate) fn cmd_sandbox_pdf(input: String, output: String) {
    match std::fs::read(&input) {
        Ok(bytes) => match pdf::sandbox_pdf_bytes(&bytes) {
            Ok((output_bytes, report)) => match std::fs::write(&output, output_bytes) {
                Ok(_) => {
                    println!("Sandboxed PDF written to {}", output);
                    println!("  Actions found: {}", report.actions_found.len());
                    println!("  Actions removed: {}", report.actions_removed);
                    println!("  Clean: {}", report.clean);
                    for action in &report.actions_found {
                        let id = action
                            .object_id
                            .map(|n| n.to_string())
                            .unwrap_or_else(|| "?".to_string());
                        println!(
                            "    [{}] object {} — {}",
                            action.kind, id, action.description
                        );
                    }
                }
                Err(e) => eprintln!("Error writing sandboxed PDF: {}", e),
            },
            Err(e) => eprintln!("Error sandboxing PDF: {}", e),
        },
        Err(e) => eprintln!("Error reading PDF: {}", e),
    }
}
