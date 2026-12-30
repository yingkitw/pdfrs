# pdfrs Codebase Audit Report

## Current Audit — 2026-12-30 (encryption interop fixes)

**Scope:** PDF Standard Security Handler output now verified against
external readers — resolves the standing Medium finding "test
interoperability with external PDF readers" from the 2026-09-27 audit.
**Method:** qpdf 12.4.3 as the reference reader/writer, Ghostscript as a
second consumer, qpdf-generated `/O` `/U` `/UE` `/Perms` reference
vectors pinned as unit tests, full test suite, clippy `-D warnings`,
`cargo fmt --check`.

### Changes

- **Five spec violations fixed in `src/security/encryption/` +
  `src/pdf_ops/security/encrypt.rs`:**
  - `/U` (R3+) hashed the *file key*; Algorithm 3.5/5 requires
    `MD5(padding || /ID[0])` — broke every external reader's user-password
    check.
  - RC4 multi-round loops ran `i = 0..20` on `/O` (Algorithm 3.3 needs an
    unmodified-key pass then XOR i for i = 1..19 — equivalent for `/O` but
    the intermediate edit briefly dropped the unmodified pass and broke
    owner-password auth for R3+, caught by the qpdf check) and `/U`.
  - Algorithm 2.B (R6) re-concatenated the initial
    `password || salt || user` triple every round; the spec evolves `K`
    (`password || K || user` per round).
  - R6 `/Encrypt` dictionaries omitted the mandatory `/Perms` block —
    added `compute_v5_perms` (ISO 32000-2 §7.6.4.4.7).
  - Trailer `/ID` was a bare hex string; PDF requires a two-element array.
- **Verification evidence:** `pdfcli protect` output decrypts in qpdf
  12.4.3 (`--decrypt`) with user AND owner passwords for RC4-40 (R2),
  RC4-128 (R3), AES-128 (R4, `--use-aes=y --force-V4`), AES-256 (R6);
  wrong passwords rejected on all four. Ghostscript renders the
  decrypted output. 6 new reference-vector tests
  (`std_reference_tests` + `r6_reference_tests`) pin `/O`, `/U`,
  Algorithm 2.B hashes, `/UE` file-key recovery and `/Perms` plaintext
  against qpdf 12.4.3-generated documents.
- Full gate: `cargo test` 599 passed + 36 doctests (1 ignored), 0
  failures; clippy `-D warnings` and `cargo fmt --check` clean.

### Score

**9.5/10** (unchanged): correctness evidence strengthened (real
interoperability receipts replace a documented gap), no dimension's
baseline moved.

---

## Prior Audit — 2026-12-30 (offline CRL revocation checking)

**Scope:** The remaining signing gap — revocation — implemented offline.
**Method:** call-site inventory of the trust/verify path, der 0.7.10 API
verification against vendored sources, rcgen 0.13.2 CRL generation for
tests, full test suite, clippy `-D warnings` (default + `api`).

### Changes

- **`security::RevocationList` + `verify_pdf_signature_bytes_with_trust_and_revocation`**
  — every chain certificate is checked against caller-supplied CRLs
  (PEM `X509 CRL` blocks or DER). Hand-rolled `TBSCertList` parsing on the
  existing `der` 0.7 (no new dependencies); CRL signature verification reuses
  the trust module's extracted `verify_signature_value` core (RSA PKCS#1
  v1.5 / ECDSA P-256, SHA-256). CLI: `pdfcli verify-signature --crl <file>`.
- **Honest statuses, by construction**: `Revoked { revoked_at }` only when a
  verifying, fresh CRL from the certificate's issuer lists the serial;
  `NotRevoked` only when such a CRL covers it; `Unchecked { reason }`
  otherwise (no CRL, issuer unknown, signature invalid, stale `nextUpdate`,
  unsupported algorithm). A stale CRL can neither clear nor revoke.
- OCSP, indirect CRLs and distribution-point restrictions remain out of
  scope (network / narrowing of scope) — documented in SPEC.md and README.
- `time` added as a **dev-dependency only** (rcgen's `OffsetDateTime` for
  CRL fixtures; already in the lock via rcgen).

### Evidence

- `tests/trust_chain.rs`: 13 passed — 6 new revocation tests (revoked leaf,
  clean fresh CRL → `NotRevoked`, no CRLs → `Unchecked`, stale CRL →
  `Unchecked(stale)`, wrong-issuer CRL ignored, CLI end-to-end with an
  rcgen-signed CRL file).
- Full gate: fmt clean, clippy `-D warnings` (default + `api`) green,
  full suite green (see TODO.md receipts).

### Score

**9.5/10** (unchanged): the change closes a functional gap without moving
any dimension's evidence baseline; the honest-`Unchecked` design keeps the
security posture conservative.

---

## Prior Audit — 2026-12-30 (ttf-parser → skrifa/read-fonts)

**Scope:** Last unmaintained dependency removed from the graph.
**Method:** full `ttf-parser` call-site inventory (7 files), skrifa 0.42 /
read-fonts 0.39 API verified against vendored sources, `cargo tree`
before/after, full test suite, clippy `-D warnings` (default + `api`),
wasm32 lib build.

### Changes

- **`ttf-parser 0.25.1` (RUSTSEC-2026-0192, unmaintained) removed.**
  Glyph outlines (`src/raster/`), unicode/CID glyph-id encoding
  (`src/pdf_generator/unicode_support.rs`), text-extraction reverse
  mapping (`src/pdf/text_extract.rs`), and the font validity gates now
  use the maintained `skrifa 0.42` / `read-fonts 0.39` stack (Google
  Fonts read-fonts project). **Zero new packages**: both were already in
  the tree via `subsetter` (168 unique packages after the swap;
  `cargo tree -i ttf-parser` matches nothing).
- **Shared parse entry point** `src/pdf/mod.rs::parse_font_ref` —
  validation is deliberately looser than `Face::parse` (sfnt magic +
  table directory only): fonts missing `head`/`cmap` degrade downstream
  to fallback metrics / missing-glyph paths instead of hard rejection.
  Documented on the helper.
- Outline emission via `skrifa::outline::OutlinePen` (same five methods
  as the retired `ttf_parser::OutlineBuilder`); skrifa emits `close()`
  per contour (checked in `outline/unscaled.rs`), so the rasterizer's
  contour-builder semantics are unchanged. Unhinted draws use
  `DrawSettings::unhinted(Size::unscaled(), LocationRef::default())`;
  ambiguous glyf point streams use the default FreeType `PathStyle`,
  matching ttf-parser's convention. Exact u16 `head`/`hmtx` semantics
  come from `read_fonts::TableProvider` (promoted to a direct dep —
  skrifa's high-level `Metrics`/`GlyphMetrics` would parse more tables
  per call and return f32-scaled advances).

### Evidence

- `cargo test` — **623 passed + 1 ignored** (475 lib, 32 integration,
  22 `raster_parity` glyph-outline parity on real system fonts, all
  other suites and 36 doctests; one full run plus targeted re-runs so
  every suite's result was captured — no exit-130 ambiguity).
- `cargo fmt --check` green; `cargo clippy --all-targets -- -D warnings`
  and `--features api` green; wasm32 lib build green (after
  `rustup target add wasm32-unknown-unknown` — was missing locally).
- `cargo audit` — advisory-DB fetch failed (no network); the RUSTSEC
  finding cannot fire regardless: the crate is absent from the graph.
  `audit.yml` restored same day (`bac5f87`, verbatim from `5c3c71e^`) —
  CI runners execute the real scan on push/PR + weekly cron.

### Score

**9.5/10** (+0.1): the Low "unmaintained crates" finding is closed — the
graph now carries no RUSTSEC-flagged crates, and the `audit.yml` workflow
is restored (continuous scanning in CI; `release.yml` remains blocked on
tag-publishing side effects).

---

## Prior Audit — 2026-12-14 (CI restored)

**Scope:** GitHub Actions CI, portability fix.
**Method:** restored `.github/workflows/ci.yml` verbatim from pre-removal
history (`5c3c71e^`); ran every job's commands locally before re-adding.

### Changes

- **`.github/workflows/ci.yml` restored** — fmt, clippy (`-D warnings`,
  default + `api` features), `cargo test` on ubuntu/macos/windows, api
  feature tests, wasm32 lib build, `--no-default-features` build+test,
  `cargo bench --no-run` (continue-on-error). Triggers on push/PR to
  `main`/`master`.
- **`src/streaming.rs` test fix** — `test_streaming_basic` hardcoded
  `/tmp/test_stream.pdf`, which fails on Windows (`The system cannot
  find the path specified` — the exact failure in CI run 37348762135).
  Now uses `std::env::temp_dir()`, matching existing convention.
- `audit.yml` (cargo-audit) and `release.yml` (crates.io publish on tags)
  were **not** restored — cargo-audit currently flags `ttf-parser
  0.25.1` (RUSTSEC-2026-0192), and tag-triggered publishing has real
  side effects. Restore deliberately when ready.

### Evidence

- Every workflow command run locally and green: `cargo fmt --check`,
  `cargo clippy --all-targets --all-features -- -D warnings`,
  `cargo test` (475 lib + all integration + doctests),
  `cargo test --no-default-features` (463 lib + suites),
  `cargo test --features api` (482 lib + suites), wasm32 lib build,
  `cargo bench --no-run`.

### Score

**9.4/10** overall (+0.1): the H3 "no CI" gap is closed; portability
risk from silent regressions is reduced.

---

## Prior Audit — 2026-12-14 (dependency pass: syntect removal)

**Scope:** Dependency-graph weight; code highlighting reimplemented
in-tree.
**Method:** `cargo-machete` unused-dep scan, `cargo tree` before/after,
`cargo test` full suite, `cargo clippy --all-targets --all-features --
-D warnings`, `cargo doc --no-deps`, `cargo fmt --check`, release build +
CLI smoke.

### Changes

- **`syntect` removed entirely.** `code_highlight.rs` is now a
  dependency-free per-line scanner: ~20 `LangProfile`s covering the
  previously mapped languages plus common aliases (kotlin, swift, dart,
  scss/less, jsonc, etc.), tokenizing comments / strings / numbers /
  keywords into the same `CodeToken` output. Trade-off (accepted):
  highlighting is line-local and approximate — no cross-line state, no
  Sublime-syntax context matching, exotic languages render plain.
- Transitive tree eliminated: `syntect`, `fancy-regex`, `bincode`,
  `walkdir`, `plist`, `yaml-rust`, `serde_json` (syntect's copy), and the
  ~370 KiB embedded syntax dump. Normal-dep packages **151 → 133**.
- This also resolves the `bincode`/`yaml-rust` unmaintained-crate audit
  finding — both are gone from the graph. `ttf-parser 0.25.1` remains the
  only unmaintained direct dep.
- 9 new unit tests for the scanner (keywords, strings with escapes,
  comments, numbers, Rust lifetime guard, SQL case-insensitivity, token
  merging, unknown-language fallback, lossless reconstruction).

### Evidence

- `pdfcli` release binary: **5,695,728 → 4,968,528 bytes (−727 KiB,
  −12.8%)**; cumulative from pre-optimization baseline **8,353,552 →
  4,968,528 (−40.5%)**.
- `cargo test`: all suites green (475 lib incl. 9 new + integration +
  doctests).
- `cargo clippy --all-targets --all-features -- -D warnings`: clean.
- CLI smoke: `md-to-pdf` (code showcase) and `pdf-to-md` succeed.

### Score

**9.3/10** overall, unchanged. Maintainability and release hygiene up
(one fewer major dep, no embedded dumps, smaller graph); the
highlighting-quality trade-off is documented in SPEC FR28.6.

---

## Prior Audit — 2026-12-14 (footprint pass: compressed embedded assets)

**Scope:** Release binary footprint, second pass.
**Method:** `cargo bloat --release --bin pdfcli --crates`, `size -m` section
analysis, `cargo test` full suite, `cargo clippy --all-targets
--all-features -- -D warnings`, `cargo doc --no-deps`, `cargo fmt --check`.

### Changes

- **Hyphenation pattern files are now compressed at build time.** `build.rs`
  zlib-compresses `src/hyph_{en_us,de,fr,es}.txt` (~362 KiB) into `OUT_DIR`
  (~160 KiB); `src/hyphenate.rs` decompresses all four once into a
  process-lifetime `OnceLock` on first use — same eager-parse semantics as
  before. `flate2` added as a build-dependency (already in the graph).
- **`panic = "abort"` was evaluated and rejected**: it would apply to the
  maturin/PyO3 release build, where Rust panics must unwind across the FFI
  boundary into Python exceptions — aborting would crash the interpreter.
- **Syntect dump subsetting was evaluated and rejected**: syntax contexts
  cross-reference each other by index (HTML/Markdown embed others), so a
  naive subset panics inside `SyntaxSetBuilder::build`. A correct subset
  needs the full cross-reference closure — not worth ~250 KiB of risk.

### Evidence

- `pdfcli` release binary: **5,893,824 → 5,695,728 bytes (−198 KiB, −3.4%)**;
  cumulative from pre-optimization baseline **8,353,552 → 5,695,728
  (−31.8%)**.
- `cargo test`: all suites green (466 lib + integration + 36 doctests).
- `cargo bloat` crate profile: pdfrs 834 KiB, std 742 KiB, pdfcli 512 KiB,
  regex stack ~560 KiB, fontations ~450 KiB, crypto ~200 KiB `.text`;
  `__const` ~1.1 MiB (syntect dump ~370 KiB is the largest single blob).
- Remaining `.text` is dominated by first-party code and `std`; further
  cuts require feature-gating (`sign`, `parallel`) or API changes.

### Score

**9.3/10** overall, unchanged. Release hygiene improved (smaller binary,
documented dead-ends for future passes).

---

## Prior Audit — 2026-12-12 (dependency, footprint and release-profile pass)

**Scope:** Dependency graph leanness, release binary footprint, and
inflate/deflate throughput.
**Method:** `cargo tree` before/after, `cargo build --release --bin pdfcli`
size comparison, `cargo test` full suite, wasm32 build, CLI smoke
(`md-to-pdf` → `pdf-to-md` → `optimize-pdf` round trip on `comprehensive.pdf`).

### Changes

- **`syntect` features narrowed** from `default-fancy` to
  `parsing` + `default-syntaxes` + `default-themes` + `regex-fancy` —
  exactly what `code_highlight.rs` uses. Removed `plist`, `serde_json`,
  `yaml-rust`, and syntect's `html` module from the graph (normal-dep
  package count 163 → 151 unique). `bincode` remains: syntect's `parsing`
  feature unconditionally enables `dump-create`/`dump-load`.
- **`flate2` backend switched** to `zlib-rs` + `runtime_detection`
  (`default-features = false`) — flate2's documented fastest pure-Rust
  backend; used by every FlateDecode stream path and PNG output.
- **`[profile.release]` added** — fat LTO, `codegen-units = 1`,
  `strip = "symbols"` (previously default release settings).

### Evidence

- `pdfcli` release binary: **8,353,552 → 5,893,824 bytes (−29.4%)**.
- `cargo test`: all suites green (lib + integration + doctests).
- `cargo build --release --features wasm --no-default-features --lib
  --target wasm32-unknown-unknown`: green — zlib-rs and slimmed syntect
  are pure Rust.
- CLI smoke: `md-to-pdf`, `pdf-to-md`, `optimize-pdf` all succeed on
  `comprehensive.pdf` (optimize reports 76.2% of original).

### Score

**9.3/10** overall, unchanged. Maintainability and release hygiene
improved (smaller graph, explicit release tuning); performance evidence
improved (−29% binary, faster inflate backend) but no benchmark suite
was re-run, so the 8.5/10 performance rating stands.

---

## Prior Audit — 2026-12-04 (ninth pass: formalmethods bounded proofs)

**Scope:** Panic freedom on bounded untrusted PDF bytes/strings via `formalmethods::proof`
(`tests/proof_validation.rs`, SPEC FR9.7).
**Method:** `cargo fmt --check` (clean), `cargo test --test proof_validation` (**5 passed**),
full `cargo test` (**576 passed / 0 failed**, 1 ignored doctest: **428 lib + 112 integration + 36 doc**),
`cargo clippy --all-targets --all-features -- -D warnings` (green after **MSRV → 1.87**).

### Changes

- **`formalmethods` 0.2.2** dev-dependency; six exhaustive domains (CI-budget sized) over
  `validate_pdf_bytes`, `PdfDocument::load_from_bytes`, `LazyPdfDocument::load_from_bytes`,
  `sandbox_pdf_bytes`, `unescape_pdf_string`, and `decode_pdf_hex_string` — all **`ProofVerdict::Verified`**.

### Score

**9.3/10** unchanged; correctness **9.7 → 9.75/10** (additional bounded panic-freedom evidence on
parser/validation hot paths). Documentation hygiene bumped slightly (FR9.7, CONTRIBUTING recipe).

---

## Audit — 2026-10-25 (eighth pass: signature trust chains)

**Scope:** Certificate trust-chain validation — the last Medium-severity
finding of the 2026-09-13 audit, which the ponytail pass left open.
**Method:** Full tool verification on final source: `cargo fmt --check` (clean),
`cargo test` (**570 passed / 0 failed**, 1 ignored doctest: 428 lib + 106
integration + 37 doc), `cargo test --no-default-features` (green), `cargo test
--features api` (green), `cargo build --no-default-features --features cli`
(green), `cargo build --lib --no-default-features --features wasm --target
wasm32-unknown-unknown` (green, 0 warnings), `cargo doc --no-deps` (0 warnings),
`cargo clippy --all-targets --all-features -- -D warnings` (0 warnings).

### Changes

Cryptographic validation proved that the bytes covered by `/ByteRange` were
signed by the key in the embedded certificate. It said nothing about *who* that
key belongs to — a self-signed certificate verified just as well as one issued
by a trusted CA. That gap is now closed:

- **The signer can embed its chain.** `SigningKeyMaterial::with_chain` carries
  the issuing CA certificates, which are placed in the CMS `certificates` bag
  alongside the signer certificate.
- **The verifier can build and check the chain.** `verify_pdf_signature_bytes_with_trust`
  links the signer certificate to its issuers — matching issuer/subject names
  and verifying each link with the issuer's public key (RSA PKCS#1 v1.5 or
  ECDSA P-256, SHA-256) — until it reaches a root in a `TrustStore`. Every
  certificate is checked against its validity window. The result reports
  whether the chain is trusted and, when it is not, why.
- **CLI.** `pdfcli verify-signature --trusted-cert <pem>` (repeatable) and
  `--trust-dir <dir>` print the trust decision and the chain.
- 7 new integration tests build a real three-level chain (root → intermediate
  → leaf) at run time and cover the trusted, untrusted, unrelated-root and
  wrong-anchor cases, plus the CLI path.

Two implementation details were found the hard way and are worth recording:
the signed `tbsCertificate` bytes must be taken from the original DER (a
re-encoding of the parsed structure can differ), and ECDSA signatures must be
accepted both as the DER `ECDSA-Sig-Value` that RFC 5758 requires and as the
fixed-length `r||s` pair that some producers emit.

### Score

**9.3/10** overall; security 9.3 → **9.6/10** (the trust chain is built and
every link is cryptographically verified — revocation remains the only
uncovered part, and it needs network access, which a library should not
perform). Correctness holds at **9.7/10**, maintainability at **9.0/10**,
performance at **8.5/10**, documentation and release hygiene at **9.1/10**, CI
and portability at **8.4/10** (CI remains intentionally absent).

### Remaining priority findings

1. **Medium — signature revocation is not evaluated.** CRL/OCSP checking needs
   network access; a chain that validates here may still have been revoked.
   Documented in SPEC "Remaining Features".
2. **Medium — API exposure is intentionally unauthenticated and rate-limit-free.**
   Deployment-boundary requirement documented; enforcement belongs at the
   reverse proxy.
3. **Low — rasterizer gaps that remain.** Tiling/shading patterns, transparency
   groups, soft masks used as luminosity masks, and progressive/arithmetic-coded
   JPEGs are not rendered; such images are skipped rather than mis-rendered.
4. **Low — binary-to-text parsing remains lossy in security paths.** Unchanged;
   acceptable for best-effort inspection.
5. **Low — unmaintained crates.** Direct `ttf-parser 0.25.1` (RUSTSEC-2026-0192)
   and transitive `bincode 1.3.3` (RUSTSEC-2025-0141, forced by syntect's
   `parsing` feature → `dump-create`). `yaml-rust` was removed 2026-12-12 by
   narrowing syntect to `parsing`/`default-syntaxes`/`default-themes`/
   `regex-fancy` (no `plist-load`/`yaml-load`/`html`). Replacement or explicit
   risk decision pending.
6. **Low — no CI workflows in-repo (intentional).** Local gate documented; keep
   running it before releases.

---

## Prior Audit — 2026-10-25 (ponytail pass)

**Scope:** YAGNI / duplication / “does this need to exist?” — not another feature tour.
**Method:** Full `cargo test` green prior to edits; targeted deletions below; `cargo test -q` + clippy after.

### Deleted (real duplicates)

- `pdf_ops/metadata::unescape_pdf_string` (~40 LOC + twin test) → call `crate::pdf::unescape_pdf_string` (already covered in `pdf/decode` tests).
- `PdfTableHelper::escape_pdf_string(_static)` — wrappers that only forwarded to `pdf_generator::escape_pdf_string`; no external callers.

### Leave alone (not worth the diff)

- `linearize::serialize_*` vs `pdf/objects` serializers — similar but not identical; merging is a refactor, not a one-liner.
- Further mega-file splits under ~800 LOC (`jpeg`, `validation`, `surface`) — stop; public API already stable.
- Rebuilding in-repo CI — still absent; re-add when someone runs PRs, not for audit theatre.
- Trimming historical `AUDIT.md` / `TODO.md` archives — keep for archaeology; don’t rewrite history in this pass.

### Still open (documented elsewhere; no code in this pass)

- API auth/rate-limit = reverse-proxy job (intentional).
- Signing: trust chains are now built and verified; revocation (CRL/OCSP) still needs network access.
- Rasterizer: tiling/shading, transparency groups, progressive JPEG.
- Unmaintained transitive risk via `syntect` (`bincode`/`yaml-rust`); direct `ttf-parser` pinned.

### Score

**9.1/10** overall (unchanged). Maintainability nudge only: less duplicate string escaping. Correctness/security unchanged.

---

## Prior Audit — 2026-10-25 (sixth pass: rasterizer Form XObjects)

**Scope:** Rasterizer Form XObject support — the last of the four rasterizer
parity gaps tracked since the 2026-09-13 audit.
**Method:** Full tool verification on final source: `cargo fmt --check` (clean),
`cargo test` (**559 passed / 0 failed**, 1 ignored doctest: 424 lib + 99
integration + 37 doc), `cargo test --no-default-features` (green), `cargo test
--features api` (green), `cargo build --lib --no-default-features --features
wasm --target wasm32-unknown-unknown` (green, 0 warnings), `cargo doc --no-deps`
(0 warnings), `cargo clippy --all-targets --all-features -- -D warnings`
(0 warnings).

### Changes

- **Form XObjects are rendered.** A `/Subtype /Form` object invoked with `Do`
  was previously skipped entirely. It is now rendered with its `/Matrix`
  composed onto the current transformation matrix, its `/BBox` clipping its
  content, and its own `/Resources` (fonts, nested XObjects, `/ExtGState`)
  resolving inside the form. The caller's graphics state is restored when the
  form returns, and nesting is limited to 8 levels.
- **Scope-aware resource lookup.** `RenderContext` now keeps a stack of
  enclosing forms' resources; `Tf`, `gs` and `Do` resolve against the
  innermost scope first and fall back to the page's resources.
- 2 new unit tests (matrix composition) and 4 new integration tests (form
  painting, `/Matrix` placement, `/BBox` clipping, own font resources). The
  tests were verified to fail when form rendering is disabled.

### Score

Unchanged at **9.1/10** overall; correctness holds at **9.7/10** (the
remaining rasterizer gaps are now limited to tiling/shading patterns,
transparency groups and progressive/arithmetic-coded JPEGs). Verification
evidence above supersedes the fifth pass's method line.

---

## Audit — 2026-10-25 (fifth pass: remaining large-file modularization)

**Scope:** Structural maintainability pass — the five remaining files over
1,000 LOC were split into cohesive submodules (public APIs unchanged), and the
1,158-line test module in `src/pdf/mod.rs` was co-located with its owning
submodules.
**Method:** Full tool verification on final source: `cargo fmt --check` (clean),
`cargo test` (**553 passed / 0 failed**, 1 ignored doctest: 422 lib + 95
integration + 37 doc), `cargo test --no-default-features` (green), `cargo test
--features api` (green), `cargo build --lib --no-default-features --features
wasm --target wasm32-unknown-unknown` (green, 0 warnings), `cargo doc --no-deps`
(0 warnings), `cargo clippy --all-targets --all-features -- -D warnings`
(0 warnings).

### Changes

| Was | Now | Submodules |
|---|---|---|
| `src/pdf_generator/mod.rs` (1,350) | `pdf_generator/` | `objects` (`PdfGenerator`/`PdfObj`), `fonts`, `pipeline` (`generate_pdf_bytes*`, `render_page_range`), `assembly` (object assembly, outlines, catalog) |
| `src/pdf/mod.rs` (1,220) | 61-line facade | test module co-located into `decode`/`parser`/`validation`/`sandbox`/`diff`/`objects`; **14 byte-identical duplicate tests removed** |
| `src/pdf_ops/security.rs` (1,186) | `pdf_ops/security/` | `encrypt`, `objects` (raw scanning), `sign`, `verify`, `certificates`, `regexes` |
| `src/image.rs` (1,008) | `image/` | `model`, `load`, `filters`, `embed` |
| `src/redact.rs` (994) | `redact/` | `model`, `apply`, `document`, `rewrite` |

Every previously public path resolves unchanged: the new `mod.rs` files
re-export their submodules' items (and `pdf_ops::security::*` continues to flow
through the `pdf_ops` glob re-export). Co-locating the `pdf` test module
surfaced 14 tests that existed byte-identically in two places; they are counted
once now — 553 passing tests, no coverage loss. A doctest example that lived on
the `redact` module header was carried into the new module docs.

### Score

Unchanged at **9.1/10** overall; maintainability moves 8.8 → **9.0/10** (every
file is now a bounded, single-responsibility module). Verification evidence
above supersedes the fourth pass's method line.

---

## Audit — 2026-10-25 (fourth pass: rasterizer parity)

**Scope:** Native rasterizer capability and correctness batch (images, clipping
paths, transparency, text rendering modes) plus the resource-parsing rework it
required.
**Method:** Full tool verification on final source: `cargo fmt --check` (clean),
`cargo test` (**567 passed / 0 failed**, 1 ignored doctest: 436 lib + 95
integration incl. 9 new `raster_parity` + 37 doc), `cargo test
--no-default-features` (green), `cargo test --features api` (green), `cargo
build --lib --no-default-features --features wasm --target
wasm32-unknown-unknown` (green), `cargo doc --no-deps` (0 warnings), `cargo
clippy --all-targets --all-features -- -D warnings` (0 warnings).

### Executive Summary

**Current score: 9.1/10.** The rasterizer — the crate's clearest differentiator
against Ghostscript/PDFium wrappers — had a substantive capability gap: it
rendered **no images at all**, ignored clipping paths, ignored `/ExtGState`
alpha, and painted invisible (`Tr 3`) OCR text as visible glyph blocks. That gap
is now closed: image XObjects (including a new built-in baseline JPEG decoder),
clipping paths, constant alpha and text rendering modes all render correctly.

Rendering the project's own `comprehensive.pdf` exposed four further defects
in the pre-existing rasterizer, all now fixed: an invalid Bézier flatness test
that collapsed every curve to straight chords (glyphs rendered as blobs),
per-contour glyph filling that filled letter counters solid, translucent strokes
compounding to opaque, and binary stream payloads being corrupted by a lossy
UTF-8 conversion. Nested `/Resources` dictionaries were also unresolvable. The
rasterizer now produces clean, accurate letterforms.

### Score Detail

| Dimension | Score | Evidence / deduction |
|---|---:|---|
| Correctness and reliability | 9.7/10 | 567 tests pass, including pixel-level assertions for image placement, clip containment, alpha blending and render-mode invisibility, plus a JPEG fixture decoded to correct RGB values. Four rasterizer defects were found and fixed by the new tests and by rendering the project's own `comprehensive.pdf`: curve flattening (glyph blobs), per-contour glyph filling (solid counters), stroke translucency compounding, and binary payload corruption. |
| Security | 9.3/10 | Unchanged: real CMS signing + verification shipped earlier; API boundary and search-error fixes hold. The rasterizer decodes untrusted binary payloads (JPEG, image streams) — dimensions are capped, buffers are bounds-checked, and the JPEG decoder rejects progressive/arithmetic streams rather than mis-decoding them. |
| Maintainability | 8.8/10 | The rasterizer grew from 7 to 13 cohesive files (`raw`, `resources`, `clip`, `images`, `jpeg` added); each has a narrow, documented responsibility and unit tests. Deduction: the hand-rolled JPEG and PDF-dictionary parsers are re-implementations of spec-defined algorithms. |
| Performance | 8.5/10 | Stroke rasterization was rewritten from per-sample brush stamping to per-pixel coverage accumulation: asymptotically cheaper for long segments (O(r·L) vs O(r²·L)) and correct for translucency. Image decoding is cached per XObject. Deduction: image decoding and the IDCT are not SIMD-accelerated. |
| Documentation and release hygiene | 9.0/10 | SPEC FR20.3 and FR20.8–FR20.13 added, ARCHITECTURE rasterizer section rewritten, README limits updated, CHANGELOG and TODO updated, test counts reconciled at 568. |
| CI and portability | 8.4/10 | All gates verified locally; the wasm32 target still builds (the new code is dependency-free pure Rust). CI itself remains intentionally absent. |

### Findings resolved this pass (2026-10-25, fourth pass)

1. **(Medium → fixed) The rasterizer rendered no images.** `Do` was an unhandled operator, so every PDF containing an image rasterized with the image missing — including PDFs produced by `pdfrs` itself from Markdown `![alt](photo.jpg)`. The rasterizer now decodes and paints image XObjects.
2. **(Medium → fixed) Clipping paths were ignored.** `W` / `W*` were unhandled, so clipped content bled outside its region. Clipping is now rasterized into device-space coverage masks with both the non-zero and even-odd fill rules, and the clip is part of the graphics state (`q` / `Q`).
3. **(Medium → fixed) `/ExtGState` was ignored.** `/ca` and `/CA` constant alpha had no effect, so watermarks and other translucent content rendered fully opaque. Now applied to fill and stroke.
4. **(Medium → fixed) Text rendering mode 3 painted visible glyph blocks.** Invisible text (the standard OCR text layer) was rendered as visible gray rectangles — a correctness bug, not just a missing feature. Modes 0/1/2/3 are now honoured.
5. **(High → fixed) Curved glyphs were collapsed into straight chords.** The Bézier flattening used a "control-polygon length minus chord length" flatness test, which goes negative for a curve bulging away from its chord, so whole curve halves were emitted as single straight segments. Every rounded letterform was therefore a crude polygon, and glyphs rendered as blobs with stray marks. The flattening now uses the standard Anti-Grain Geometry flatness test and emits the subdivided halves in path order.
6. **(High → fixed) Glyph counters were filled solid.** Each contour of a glyph was filled separately, so the hole in an "o", "e" or "p" was filled black. All contours are now filled together with the non-zero winding rule.
7. **(Low → fixed) Translucent strokes compounded to opaque.** The stroke rasterizer stamped a round brush at each sample point along the path; overlapping stamps blended repeatedly, so a 50 %-alpha stroke converged to 100 %. Coverage is now accumulated per pixel (maximum over segments) and blended exactly once.
8. **(Low → fixed) Binary stream payloads were corrupted.** Image data was read from a lossy UTF-8 conversion of the whole PDF, replacing every non-UTF-8 byte with U+FFFD. Stream payloads are now read from the original bytes at byte-accurate offsets.
9. **(Low → fixed) Nested `/Resources` dictionaries were unresolvable.** The crate's dictionary parser is whitespace-tokenised and flattens nesting, so `/Resources << /XObject << /Im1 7 0 R >> >>` could not be read. The rasterizer now uses a small nesting-aware scanner over the original bytes.

### Remaining priority findings

1. **Medium — signature trust chain.** Verification proves the signature matches the embedded certificate and the covered bytes; it does not build a CA chain or check revocation. Documented in SPEC "Remaining Features".
2. **Medium — API exposure is intentionally unauthenticated and rate-limit-free.** Deployment-boundary requirement documented; enforcement belongs at the reverse proxy.
3. **Low — rasterizer gaps that remain.** Form XObjects, tiling/shading patterns, transparency groups, soft masks used as luminosity masks, and progressive/arithmetic-coded JPEGs are not rendered; such images are skipped rather than mis-rendered.
4. **Low — binary-to-text parsing remains lossy in security paths.** Unchanged; acceptable for best-effort inspection.
5. **Low — unmaintained crates.** Direct `ttf-parser 0.25.1`, transitive `bincode`/`yaml-rust`. Replacement or explicit risk decision pending.
6. **Low — no CI workflows in-repo (intentional).** Local gate documented; keep running it before releases.

---

## Audit — 2026-10-25 (third pass: large-file modularization)

**Scope:** Structural maintainability pass — the five largest source files were
split into cohesive submodules (public APIs unchanged).
**Method:** Full tool verification on final source: `cargo fmt --check` (clean),
`cargo test` (**532 passed / 0 failed**), `cargo test --no-default-features`
(green), `cargo build --no-default-features --features cli` (green),
`cargo build --features wasm --target wasm32-unknown-unknown` (green),
`cargo doc --no-deps` (0 warnings), `cargo clippy --all-targets --all-features
-- -D warnings` (0 warnings).

### Changes

| Was | Now | Split |
|---|---|---|
| `src/security.rs` (1,678) | `src/security/` | `encryption` (standard security handler + key derivation), `signature` (`DigitalSignature`), `certificates` (PEM store, `/Cert` hex) |
| `src/html.rs` (1,648) | `src/html/` | `tokenizer` (DOM), `css` (selectors/cascade), `convert` (DOM → `Element`, public API) |
| `src/elements.rs` (1,462) | `src/elements/` | `types` (element model), `inline` (inline formatting), `parser` (block parser) |
| `src/search.rs` (1,393) | `src/search/` | `pages` (page/object helpers), `metrics` (font widths), `walker` (content-stream walker) |
| `src/pdf_ops/mod.rs` (1,366) | `src/pdf_ops/` | `manipulate` (merge/split/rotate/reorder), `imaging` (watermarks/overlays/extract) |

Every previously public path (`pdfrs::security::*`, `pdfrs::html::*`,
`pdfrs::elements::*`, `pdfrs::search::*`, `pdfrs::pdf_ops::*`) resolves
unchanged — the new `mod.rs` files re-export their submodules' items, so the
split is source-compatible for downstream users.

### Score

Unchanged at **8.9/10** overall; maintainability moves 8.6 → **8.8/10**
(the largest files are now bounded modules rather than mixed-concern files;
the remaining >1,000-LOC files are tracked in `TODO.md`). Verification evidence
above supersedes the second pass's method line.

---

## Audit — 2026-10-25 (second pass, same day)

**Scope:** High-priority finding remediation (cryptographic signing) plus portability gates.
**Method:** Full tool verification on final source: `cargo fmt --check` (clean), `cargo test` (**532 passed / 0 failed**: 411 lib + 86 integration incl. 6 new `pkcs7_signing` + 35 doc), `cargo test --no-default-features` (green, `sign` feature off), `cargo build --no-default-features --features cli` (green), `cargo build --features wasm --target wasm32-unknown-unknown` (green), `cargo doc --no-deps` (0 warnings), `cargo clippy --all-targets --all-features -- -D warnings` (0 warnings).

### Executive Summary

**Current score: 8.9/10.** The High finding — "digital signing is not cryptographic signing" — is now resolved: pdfrs produces real detached CMS `SignedData` signatures (RSA PKCS#1 v1.5 and ECDSA P-256, SHA-256, embedded certificate) and `verify_pdf_signature` cryptographically validates them with an honest `valid` flag. Two latent build-gate bugs surfaced during the work were fixed, including a genuine signing-correctness bug (digest computed before the `/ByteRange` splice). Remaining findings are Medium-and-below by design or external dependency.

### Score Detail

| Dimension | Score | Evidence / deduction |
|---|---:|---|
| Correctness and reliability | 9.5/10 | 532 tests pass, including ECDSA/RSA sign→verify round-trips with tamper detection; the sign-path digest bug (hash over pre-splice bytes) was caught by the new round-trip test and fixed. |
| Security | 9.3/10 | Real signing + verification shipped; structural placeholder clearly documented; verification is digest+signature only (no trust chain/revocation — documented). API boundary and search-error fixes from the first pass hold. |
| Maintainability | 8.6/10 | New signing module is self-contained with a hand-rolled DER reader/writer restricted to the fixed `SignedData` shape (documented); reuses shared incremental-update scaffolding. |
| Performance | 8.3/10 | No regressions; suite runtime unchanged (~70s full). |
| Documentation and release hygiene | 8.8/10 | SPEC FR19.3 rewritten, README/CHANGELOG/TODO updated; test counts aligned at 532. |
| CI and portability | 8.4/10 | All gates verified locally; wasm32 restored via getrandom 0.2 `js` backend (required by rand_core 0.6); `cli`-without-`parallel` build fixed. CI itself remains intentionally absent. |

### Findings resolved this pass (2026-10-25, second pass)

1. **(was #1, High) Digital signing is now cryptographic.** `sign_pdf_cms`/`sign_pdf_cms_bytes` + `pdfcli sign --key` build detached CMS `SignedData` with RSA or ECDSA P-256 keys; `verify_pdf_signature` validates digest + signature against the embedded certificate and reports `valid` honestly (still no trust-chain evaluation — now the documented remaining gap). Legacy `sign_pdf` placeholder unchanged, clearly marked.
2. **Signing-correctness bug (found by the new tests):** the sign path hashed the output *before* splicing the real `/ByteRange` values, so the signature covered placeholder bytes while verification hashed final bytes. Fixed by splicing `/ByteRange` before digesting; round-trip + tamper tests lock the behavior in.
3. **Portability:** wasm32 build broke via `p256` → `elliptic-curve` → `rand_core 0.6` (whose `std` feature hard-depends on getrandom 0.2) — restored with a target-gated getrandom 0.2 `js` dependency; `p256` default features trimmed; `cli`-without-`parallel` unconditional `pdfrs::parallel` import fixed.

### Remaining priority findings

1. **Medium — signature trust chain.** Verification proves the signature matches the embedded certificate and the covered bytes; it does not build a CA chain or check revocation. Documented in SPEC "Remaining Features".
2. **Medium — API exposure is intentionally unauthenticated and rate-limit-free.** Deployment-boundary requirement documented; enforcement belongs at the reverse proxy.
3. **Low — binary-to-text parsing remains lossy in security paths.** Unchanged; acceptable for best-effort inspection.
4. **Low — unmaintained crates.** Direct `ttf-parser 0.25.1`, transitive `bincode`/`yaml-rust`. Replacement or explicit risk decision pending.
5. **Low — no CI workflows in-repo (intentional).** Local gate documented; keep running it before releases.

---

## Audit — 2026-10-25 (first pass: search API, portability gates, metadata)

**Scope:** Rust source, public API, security paths, tests, docs cross-check, and portability gates.
**Method:** Full tool verification on final source: `cargo fmt --check` (clean), `cargo test` (**519 passed / 0 failed**, 1 ignored doctest), `cargo doc --no-deps` (clean), `cargo clippy --all-targets --all-features -- -D warnings` (0 warnings), `cargo test --no-default-features` (green after fix), `cargo build --features wasm --target wasm32-unknown-unknown` (green after fix). This completes the verification that was blocked by a Cargo lock in the 2026-10-06 audit.

### Executive Summary

**Current score: 8.8/10.** All verification gates are now tool-verified green. The 2026-10-06 Medium finding on the search API is fixed, two silent portability-gate regressions were found and fixed, signature placeholder semantics are now prominently documented, and metadata drift across README/SPEC/TODO/AUDIT is reconciled. The top remaining item is that digital signing is still structural placeholder generation, not cryptographic signing.

### Score Detail

| Dimension | Score | Evidence / deduction |
|---|---:|---|
| Correctness and reliability | 9.4/10 | 519 tests pass (404 lib + 80 integration + 35 doc), including round-trip and property coverage; search-API worker failures are no longer reported as empty success. |
| Security | 9.0/10 | Encryption, redaction, sandboxing, body limits, opt-in CORS verified; deployment-boundary requirement now documented prominently in `src/api.rs` module docs and SPEC FR27.11; signature placeholder semantics now carry explicit warnings. Open: placeholder signing itself. |
| Maintainability | 8.5/10 | Typed errors, decomposed modules, consistent handler error pattern; large Rust surface still warrants focused profiling ownership. |
| Performance | 8.3/10 | Per-algorithm parallel encryption tests; batch fast paths; no regressions observed this run. |
| Documentation and release hygiene | 8.8/10 | Test counts (519) and scores aligned across README/SPEC/TODO/CHANGELOG/AUDIT; WASM worker-first TODO closed as shipped; CHANGELOG updated. |
| CI and portability | 8.2/10 | Portability gates verified locally and fixed this run (`--no-default-features`, wasm32). GitHub Actions workflows are intentionally removed (project decision, 2026-10); verification is the documented local gate in ARCHITECTURE.md. |

### Findings resolved this run (2026-10-25)

1. **(2026-10-06 #2, Medium) Search API masked worker failures.** `POST /api/v1/search` used `.unwrap_or_default()` on `spawn_blocking`, turning panics/join errors into HTTP 200 with zero hits. The handler now matches the established pattern and returns `500` with a `worker task failed` message. Three new endpoint tests (hit results, malformed-PDF graceful zero hits, invalid base64).
2. **Portability regression: `cargo test --no-default-features` failed to compile.** `tests/integration.rs` imported `pdfrs::parallel` unconditionally; the import and `test_parallel_merge_pdfs` are now `#[cfg(feature = "parallel")]`-gated. Silent since the CI workflows were removed.
3. **Portability regression: wasm32 build failed to compile.** `src/raster/fonts.rs::system_font_candidates` defined `paths` only for macOS/Linux/Windows; an empty fallback was added for other targets. Silent since the CI workflows were removed.
4. **(2026-10-06 #1, partial — documentation path) Signature semantics documented.** `sign_pdf`, `sign_pdf_bytes`, and `verify_pdf_signature` now carry prominent warnings that signing is structural placeholder generation (no private-key operation; `valid` is always `false`). A real CMS/PKCS#7 signer remains the full-resolution option.
5. **(2026-10-06 #6) Metadata drift reconciled.** One current score (this section); test counts aligned to 519 across README/SPEC/TODO; WASM worker-first/async TODO items (TODO.md #19 and the audit-deferrals entry) closed as shipped (`render_markdown_to_pdf_async` + `wasm/worker.js` / `worker-client.js`).

### Remaining priority findings

1. **High — digital signing is not cryptographic signing.** `sign_pdf_bytes` emits a placeholder PKCS#7/CMS container; `verify_pdf_signature` always reports `valid: false`. Semantics are now documented unmissably, but the full fix is a real CMS signer or a breaking rename. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/pdf_ops/security.rs" lines="663-690" />
2. **Medium — API exposure is intentionally unauthenticated and rate-limit-free.** Documented prominently as a deployment-boundary requirement; enforcement belongs at the reverse proxy. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/api.rs" lines="1-26" />
3. **Low — binary-to-text parsing remains lossy in security paths.** `String::from_utf8_lossy` over full PDF bytes in signature/catalog discovery; acceptable for best-effort inspection. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/pdf_ops/security.rs" lines="719-734" />
4. **Low — unmaintained crates.** Direct `ttf-parser 0.25.1` (RUSTSEC-2026-0192), transitive `bincode 1.3.3` and `yaml-rust 0.4.5` via `syntect`. Replacement or explicit risk decision pending.
5. **Low — no CI workflows in-repo (intentional).** GitHub Actions workflows were deliberately removed (2026-10); this is a project decision, not an oversight. Verification is the documented local gate (ARCHITECTURE.md "CI/CD Infrastructure"); the 2026-10-25 run executed it fully green. Risk to monitor: portability gates previously regressed silently without a CI runner (fixed this run), so keep running the full gate before releases.

---

## Previous Audit — 2026-10-06 (superseded by 2026-10-25 above; verification completed there)

**Scope:** Rust source, public API, security paths, tests, CI, dependency metadata, and project documentation.
**Method:** Source review plus `cargo fmt --check` and `cargo audit`; `cargo test`, all-features Clippy, and `cargo doc` were started but could not acquire Cargo's package-cache lock because another user `cargo update`/`cargo test` process was still running. `cargo audit` completed with three unmaintained-crate warnings. No code fixes were made during this audit.

### Anti-Patterns Verdict

**Pass for this Rust/CLI scope.** The repository is not a frontend, so the UI-specific audit criteria (contrast, ARIA, touch targets, and visual AI-slop patterns) do not apply. The CLI entry point is thin and the previously reported god modules have been decomposed.

### Executive Summary

**Current score: 8.7/10 pending a clean verification run.** The codebase has strong feature breadth, typed library errors, request-body limits, worker offloading in the API, secure randomness for encryption, and CI coverage. The main remaining risks are misleading signature semantics, one API error path that silently returns success, deployment hardening assumptions, and documentation drift.

### Priority Findings

1. **High — digital signing is not cryptographic signing.** `sign_pdf_bytes` explicitly emits a placeholder PKCS#7/CMS container, while `verify_pdf_signature` always reports `valid: false`. The public surface still presents this as signing/verification, so consumers can mistake a structurally signed PDF for an authenticated document. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/pdf_ops/security.rs" lines="663-668" /> <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/pdf_ops/security.rs" lines="932-936" />
2. **Medium — search task failures are converted into a successful empty response.** The handler uses `.unwrap_or_default()` on `spawn_blocking`; a worker panic or join error becomes HTTP 200 with zero hits instead of an error. This hides operational failures and can produce incorrect results. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/api.rs" lines="304-308" />
3. **Medium — API exposure is intentionally unauthenticated and rate-limit-free.** The server example binds `0.0.0.0`, while routes perform CPU- and memory-intensive PDF operations. The module documents deployment behind a reverse proxy, but the library does not enforce authentication, concurrency limits, or rate limiting. Treat direct internet exposure as unsafe unless the deployment supplies those controls. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/api.rs" lines="1-5" /> <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/api.rs" lines="452-465" />
4. **Low — binary-to-text parsing remains lossy in security paths.** Catalog and signature discovery use `String::from_utf8_lossy` over complete PDF bytes. This is acceptable for best-effort inspection but is brittle for malformed/binary-heavy PDFs and should not be treated as a general PDF parser. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/pdf_ops/security.rs" lines="719-734" />
5. **Low — dependency maintenance warnings.** `cargo audit` completed and found three unmaintained crates: direct dependency `ttf-parser 0.25.1` (RUSTSEC-2026-0192), plus transitive `bincode 1.3.3` (RUSTSEC-2025-0141) and `yaml-rust 0.4.5` (RUSTSEC-2024-0320) through `syntect`. No reported vulnerability was shown, but replacement or an explicit risk decision is warranted before treating the dependency graph as fully release-ready.
6. **Low — audit metadata is stale/inconsistent.** The report header says 2026-09-13 while the score says 2026-09-27; `TODO.md` still records 8.8/10, and historical test totals differ across `AUDIT.md`, `README.md`, and `CHANGELOG.md`. Reconcile these after the blocked verification commands complete.

### Positive Findings

- `cargo fmt --check` passed.
- Request bodies are capped with `RequestBodyLimitLayer`, and API CPU-heavy work is generally moved to `spawn_blocking`. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/api.rs" lines="431-445" />
- Encryption uses OS-backed secure randomness and fails closed on unsupported browser WASM targets. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/src/security.rs" lines="522-542" />
- CI includes formatting, strict Clippy, multi-platform tests, API tests, WASM builds, minimal-feature builds, and a scheduled RustSec audit. <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/.github/workflows/ci.yml" lines="12-76" /> <ref_snippet file="/Users/yingkitw/Desktop/myproject/pdfrs/.github/workflows/audit.yml" lines="11-19" />

### Minimal Next Steps

1. Rename/document the current signature feature as structural placeholder generation, or integrate a real CMS/PKCS#7 signer and cryptographic verifier.
2. Return an explicit 5xx response for search worker failures.
3. Keep authentication, rate limiting, concurrency limits, and TLS at the deployment boundary; document that requirement prominently.
4. Once the existing Cargo processes finish, rerun `cargo test`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo doc --no-deps`, and `cargo audit`, then reconcile the score and counts.

**Date:** 2026-09-13 (re-audit + remediation)
**Scope:** Full re-audit of `src/`, `tests/`, `examples/`, `Cargo.toml`, root docs, CI, and release artifacts.
**Methodology:** Tool-verified test/doc builds, source review, docs-vs-code cross-check, and release verification.
**Status:** Strong production baseline with a small set of explicit compatibility and performance follow-ups.

## Codebase Score (2026-09-27) — historical

**Overall: 8.9/10** (was 8.8/10 on 2026-09-13; superseded by the 2026-10-25 score above)

| Dimension | Score | Evidence / deduction |
|---|---:|---|
| Correctness and reliability | 9.3/10 | 518 tests pass, including round-trip and property-based coverage; some PDF feature boundaries remain explicit. |
| Security | 9.0/10 | Encryption, redaction, sandboxing, path validation, and audit CI are covered; object/xref stream encryption now has integration coverage. |
| Maintainability | 8.5/10 | Large modules were decomposed and typed errors were added; the 37k-line Rust surface still warrants focused ownership and profiling. |
| Performance | 8.3/10 | Batch generation was reduced from ~69s to ~15s; the all-algorithm encryption integration test is now split into 4 per-algorithm `#[test]` functions that run in parallel via `cargo test`, dropping wall time from ~41s to ~16s in debug mode (60% reduction). |
| Documentation and release hygiene | 8.6/10 | Docs, rustdoc, tests, and crates.io publication are verified; historical audit/TODO entries need continued cleanup. |
| CI and portability | 8.7/10 | CI covers formatting, clippy, tests, WASM, minimal features, and advisories; synchronous WASM exports remain a known limitation. |

### Priority findings

1. **Medium — object-stream encryption expands compressed objects** and replaces xref streams; test interoperability with external PDF readers.
2. **Medium — WASM's synchronous public export can block the main thread**; keep the worker API as the recommended path.
3. **Low — historical audit and TODO counts/statuses can drift**; keep one current score and verification record at the top of this file.

---

## Remediation Update (2026-09-13)

| Finding | Status | Resolution |
|---------|--------|------------|
| M8 god modules | ✅ Fixed | `pdf.rs` → `pdf/` (objects, parser, text_extract, sandbox, diff, decode, validation); `raster.rs` → `raster/` (surface, interpreter, fonts, base14, png, pdf_access); `vector.rs` → `vector/` (path, svg_document, xml, transform, emit); `content_stream.rs` → `content_stream/` (builder, elements, charts, math, page_assembly, render). Public APIs re-exported unchanged. |
| M9 `main.rs` monolith | ✅ Fixed | Thin entry point + `src/cli/` (`args.rs`, dispatch `mod.rs`, `commands/{generation,conversion,manipulate,vector_raster,inspect,security,service}.rs`). `--help` verified byte-identical. |
| H6 anyhow-only error model | ✅ Fixed | `src/error.rs`: `PdfError` (Io/InvalidPdf/Parse/PageNotFound/Crypto/Image/Svg/InvalidInput/Unsupported/Context/Other) + `pdfrs::Result<T>`; all ~127 library `anyhow!` sites migrated; CLI/`serve()` keep `anyhow` through automatic `std::error::Error` conversion. Breaking API change, documented in CHANGELOG. |
| Rasterizer fidelity gap | 🟡 Improved | 3× supersampled anti-aliasing (budget-capped) for fills/strokes/glyphs; base-14 text renders real letterforms from a substitute system font (`PDFRS_UNICODE_FONT_PATH` or well-known paths) with base-14 width tables. Pixel-perfect parity with PDFium/Ghostscript remains out of scope by design (see README limitations). |

**Verification:** `cargo test` 518 passed / 0 failed; `cargo clippy --all-targets` 0 warnings; `cargo fmt --check` clean.

---

## Remediation Summary (2026-08-20)

| Finding | Status | Resolution |
|---------|--------|------------|
| C1 cosmetic image redaction | ✅ Fixed | `redact.rs` drops unreferenced image objects; resource entries removed; regression test |
| C2 deterministic non-spec encryption | ✅ Fixed | Full rewrite: Alg 2/3.3/3.4/3.5, R6 (2.A-2.F incl. 2.B hardened hash), `getrandom`; tests |
| C3 lossy-offset encrypt corruption | ✅ Fixed | Byte-precise scanner, `/Length`-verified streams, xref/trailer rebuild; objstm/xref-stream rejected |
| H1 non-conformant encrypted output | ✅ Fixed | Fresh xref table, correct `startxref`/`%%EOF`, dynamic object numbering |
| H2 redaction bypass (outside BT…ET, forms, annots) | ✅ Fixed | All text-showing ops masked; Form XObjects + `/AP` streams rewritten |
| H3 no CI | ✅ Fixed | `.github/workflows/{ci,audit,release}.yml` restored; clippy now strict (`-D warnings`) |
| H4 30 uncached regexes | ✅ Fixed | 26 prod sites migrated to `OnceLock` via per-module `*_regex!` macros |
| H5 duplicated utilities | ✅ Fixed | `decompress_stream` unified (mod-31 zlib check); `collect_font_metrics` scans all objects; raster keeps its specialized glyph-metrics variant |
| H6 anyhow-only error model | 🟡 Deferred | 106 `anyhow!` sites remain; typed error enum is a breaking-API change — scheduled as its own PR |
| M1 `from_utf8_lossy` 79 sites | 🟡 Scoped | Offset-splicing misuse fixed (C3, sign path). Remaining uses are display/parse fallbacks where lossy is correct; policy documented |
| M2 unclamped raster allocation | ✅ Fixed | 32,768 px clamp per dimension |
| M3 `/W` range DoS | ✅ Fixed | 65,535-glyph range bound |
| M4 unbounded HTML recursion | ✅ Fixed | 128-depth cap + iterative flatten salvage; 5000-deep test |
| M5 rc4 empty-key panic | ✅ Fixed | Returns error |
| M6 API hardening | ✅ Fixed | Body limit (413 test), `spawn_blocking`, opt-in CORS, `serve` returns Result |
| M7 redact `rfind('/')` truncation | ✅ Fixed | Explicit name-operand tracking; regression test |
| M8 god modules | 🟡 Deferred | `pdf.rs` 3,041 / `raster.rs` / `content_stream.rs` splits need dedicated refactors |
| M9 `main.rs` monolith | 🟡 Deferred | 2,113 LOC; split planned alongside M8 |
| L1 4 clippy warnings | ✅ Fixed | 0 warnings across `--all-targets` (default + `api`) |
| L2 `api::serve` unwrap/exit | ✅ Fixed | Returns `anyhow::Result<()>` |
| L3 `sig_obj_num = 999` + `%%EOF` panic | ✅ Fixed | Dynamic numbering; byte-level fixed-width splice |
| L4 WASM main-thread blocking | 🟡 Deferred | Requires JS-side worker wiring (`wasm/worker.js` already provides it); making the exported fns async would break the public API |
| L5 no RNG / cargo-audit | ✅ Fixed | `getrandom` added (wasm-gated); `audit.yml` runs cargo-audit |

**Verification:** `cargo test` 487 passed / 0 failed; `cargo clippy --all-targets` 0 warnings (default and `api`); `cargo fmt --check` clean; `--no-default-features`, `--features wasm` (wasm32), and `--features api` builds green.


---

## Archived: 2026-08-18 Audit Detail

## 1. Status of 2026-08-15 Audit Items

| ID | Issue | Status | Evidence |
|----|-------|--------|----------|
| C1 | Image redaction cosmetic | ❌ Open | `redact.rs:295-336` — `Do` operator removed but XObject stream survives in `doc.to_bytes()` at line 146 |
| C2 | Deterministic non-spec encryption | ❌ Open | `security.rs:546-556` — still `SHA-256(user_pw ‖ "pdfrs-aes256-key-derivation")`, no RNG dep added |
| C3 | Lossy-offset corruption in `encrypt_pdf_bytes` | ❌ Open | `pdf_ops/security.rs:76` — still `String::from_utf8_lossy(pdf_bytes)` + splice into original bytes |
| H1 | Encrypted output non-conformant | ❌ Open | `pdf_ops/security.rs:338` — `unwrap_or(0)` for startxref; `sig_obj_num = 999` at line 371 |
| H2 | Redaction bypass outside BT…ET | ❌ Open | `redact.rs:402` — `if in_text {…} else { original }` still passes text through unmasked |
| H3 | No CI | ❌ Open | No `.github/` directory exists |
| H4 | Uncached hot-path regexes | ❌ Worse | 30 `Regex::new` sites (was 23). `OnceLock` pattern exists in 5 files (`pdf.rs`, `elements.rs`, `code_highlight.rs`, `math_layout.rs`, `text_support.rs`) but not applied to the 30 violating sites |
| H5 | Duplicated utilities | ❌ Open | `decompress_stream` in 5 files, `collect_font_metrics` in 4 files — unchanged |
| H6 | `anyhow`-only error model | ❌ Open | 106 `anyhow!` sites — unchanged |
| M1 | `from_utf8_lossy` proliferation | ❌ Open | 79 sites — unchanged |
| M2 | Unclamped raster allocation | ❌ Open | `raster.rs:87-88` — no upper bound on `width_px`/`height_px` |
| M3 | `/W` range DoS | ❌ Open | `raster.rs:846-848` — `c_first..=c_last` with no bound |
| M4 | Unbounded HTML recursion | ❌ Open | `html.rs:599` `convert_node` recurses without depth limit; `collect_text_inner` at line 939 also unbounded |
| M5 | `rc4_encrypt` empty-key panic | ❌ Open | `security.rs:460` — `key[i % key.len()]` panics on empty key |
| M6 | API hardening | ❌ Open | `api.rs:318` `CorsLayer::permissive()`; `max_body` dead (no `DefaultBodyLimit`); no `spawn_blocking` in `api.rs` |
| M7 | Redact `rfind('/')` truncation | ❌ Open | `redact.rs:322` — unchanged |
| M8 | God modules | ❌ Open | `pdf.rs` 3,050; `raster.rs` 2,579; `content_stream.rs` 2,416; `main.rs` 2,113; `vector.rs` 2,086 — unchanged |
| M9 | `main.rs` monolith | ❌ Open | 2,113 LOC; `fn main()` spans ~1,456 lines — unchanged |
| L1 | 4 clippy warnings | ❓ Unverified | Could not run clippy (no network). Code patterns at cited locations unchanged |
| L2 | `api::serve` unwrap/exit | ❌ Open | `api.rs:332-337` — unchanged |
| L3 | `sig_obj_num = 999` + `%%EOF` panic | ❌ Open | `pdf_ops/security.rs:371, 338` — unchanged |
| L4 | WASM main-thread blocking | ❌ Open | `wasm.rs:64` — synchronous `pub fn` |
| L5 | No RNG / cargo-audit | ❌ Open | No `rand`/`getrandom` in Cargo.toml |

**Net:** 1 item fixed (`#[allow(dead_code)]` cleanup); 1 item regressed (uncached regexes 23 → 30); 21 items unchanged.

---

## 2. Critical Findings (Unchanged from 2026-08-15)

### C1: Image Redaction Is Cosmetic — Image Bytes Survive

**Location:** `src/redact.rs:295-336`, `src/redact.rs:146`

The `Do`-operator handler removes `/Name Do` from the content stream and emits `% redacted image` — but **never removes or alters the image XObject stream object itself**. Only page `/Contents` streams are mutated (redact.rs:103-143); all objects in `doc.objects`, including the "redacted" image, are re-serialized verbatim by `doc.to_bytes()` (line 146). Any extractor (including pdfrs itself) recovers the image unchanged.

**Fix:** after rewriting content streams, walk each page's `/Resources /XObject` dict, drop image objects no longer referenced by any content stream (or replace their stream with an empty/gray stream and update `/Length`), then remove them from `doc.objects` and rebuild the xref.

### C2: Encryption Core Is Deterministic and Not PDF-Spec Conformant

**Locations:** `src/security.rs:321-325, 342-393, 499-571`

- **AES-256 file key = `SHA-256(user_pw ‖ "pdfrs-aes256-key-derivation")`** (security.rs:546-556) — no random 32-byte file key, no salts, no hardening iteration. Same password ⇒ identical key for every document.
- **`/U` uses `file_key[0..8]` as its own salt** (security.rs:364-371) — pure function of password; owner password and flags ignored.
- **Deterministic CBC IV = `SHA-256(key‖plaintext)[..16]`** (security.rs:559-571) — IV predictable; identical inputs ⇒ identical ciphertext.
- **Algorithm 2 omits mandatory trailer `/ID`** (security.rs:499-544) — non-compliant with PDF 1.7 Alg 2 step 4.
- **`/O`/`/U` computed non-standard** (security.rs:342-359, 362-393) — Acrobat/mupdf/qpdf will not validate.
- **No RNG dependency** (`rand`/`getrandom` absent from Cargo.toml) — root cause.

**Fix:** add `getrandom`; implement Algorithm 2/2.B per spec with random file key + salts + `/ID`; store random IV for CBC.

### C3: `encrypt_pdf_bytes` Corrupts or Panics on Real PDFs

**Location:** `src/pdf_ops/security.rs:76-141`

Regex surgery runs over `String::from_utf8_lossy(pdf_bytes)` (line 76), but match offsets slice the **original** `pdf_bytes` (line 101). Binary PDFs (Flate streams — `0x78 0x9C` is not UTF-8) make lossy-string offsets diverge from byte offsets ⇒ out-of-bounds panic or wrong-byte splicing. Stream data encrypted at line 119 is lossy-mangled text. Same pattern repeats at lines 145-151, 165, 169-191.

**Fix:** operate on bytes end-to-end: `regex::bytes::Regex` over `&pdf_bytes[..]`, splice by byte offsets, encrypt original stream bytes.

---

## 3. High Findings (Unchanged from 2026-08-15)

### H1: Encrypted Output Is Structurally Non-Conformant

**Locations:** `src/pdf_ops/security.rs:143-195, 338-343, 371`

- `/Encrypt` object inserted before xref but `startxref` never re-pointed; new object gets no xref entry.
- Missing `%%EOF` ⇒ `startxref_pos = 0` ⇒ `&output[9..0]` slice panic (lines 338-343).
- `sig_obj_num = 999` (line 371) — collides with documents having ≥1000 objects.

### H2: Redaction Bypasses Beyond Page Content Streams

**Locations:** `src/redact.rs:103-143, 411-416, 434-437, 461-463`

- Text-showing operators **outside `BT…ET`** pass through unmasked (`if in_text {…} else { original }`).
- Text inside **Form XObjects** and **annotation appearance streams** is never touched.

### H3: No CI

No `.github/` directory exists. Nothing guards fmt/clippy/tests/advisories. **Still the single highest-leverage fix.**

### H4: 30 Uncached Hot-Path Regexes (was 23)

30 production `Regex::new` sites remain. The `OnceLock`/`pdf_regex!` pattern is established in 5 files (`pdf.rs`, `elements.rs`, `pdf_generator/code_highlight.rs`, `pdf_generator/math_layout.rs`, `pdf_generator/text_support.rs`) but not applied to the 30 violating sites across `pdf_ops/forms.rs` (4), `pdf_ops/structure.rs` (5), `pdf_ops/tables.rs` (4), `pdf_ops/security.rs` (4), `vector.rs` (3), `incremental.rs` (2), `cli_repl.rs` (1), `pdf.rs` (2), `pdf_generator/math_layout.rs` (2), `pdf_generator/text_support.rs` (1), `elements.rs` (1), `linearize.rs` (1). Migration is mechanical.

### H5: Duplicated Utilities (Unchanged)

`decompress_stream`: 5 files (`pdf.rs`, `search.rs`, `raster.rs`, `redact.rs`, `pdf_to_md.rs`) — copies disagree on zlib detection. `collect_font_metrics`: 4 files (`search.rs`, `raster.rs`, `redact.rs`, `pdf_to_md.rs`). ~100+ LOC of pure deletion available.

### H6: `anyhow`-Only Error Model (Unchanged)

106 `anyhow!` sites; library consumers cannot match error variants. `PdfError` facade (+ `thiserror`) recommended.

---

## 4. Medium Findings (Unchanged from 2026-08-15)

| ID | Finding | Location |
|----|---------|----------|
| M1 | `from_utf8_lossy`: 79 sites; top: `pdf.rs` (18), `pdf_ops/security.rs` (7), `raster.rs` (7) | various |
| M2 | Raster allocation unclamped: `/MediaBox` × DPI ⇒ OOM (`[0 0 100000 100000]` @300dpi) | `raster.rs:87-88` |
| M3 | `/W` range `[0 4294967295 500]` ⇒ ~4×10⁹ HashMap inserts | `raster.rs:846-848` |
| M4 | Unbounded recursion in HTML→PDF (`<div>`×100k ⇒ stack overflow) | `html.rs:599, 784-799, 939-953` |
| M5 | `rc4_encrypt` panics on empty key (`key[i % key.len()]`); `pub` fn | `security.rs:460` |
| M6 | API: `CorsLayer::permissive()`; `max_body` dead; no `spawn_blocking` | `api.rs:42-51, 318` |
| M7 | Redact `out.rfind('/')` + truncate — truncates unrelated output | `redact.rs:322-324` |
| M8 | God modules: `pdf.rs` 3,050; `raster.rs` 2,579; `content_stream.rs` 2,416; `main.rs` 2,113; `vector.rs` 2,086 | various |
| M9 | `main.rs` monolith — 49 subcommand variants in ~1,456-line `fn main()` | `main.rs:658-2113` |

---

## 5. Low Findings (Unchanged from 2026-08-15)

| ID | Finding | Location |
|----|---------|----------|
| L1 | 4 clippy warnings (unverified — could not run clippy) | `redact.rs:98,299`; `security.rs:267,455` |
| L2 | `api::serve`: `.unwrap()` + `std::process::exit(1)` | `api.rs:332-337` |
| L3 | `sig_obj_num = 999` collision; `%%EOF`-missing slice panic | `pdf_ops/security.rs:371, 338` |
| L4 | WASM export blocks caller thread | `wasm.rs:64` |
| L5 | No `cargo audit` baseline; no RNG dependency (root cause of C2) | `Cargo.toml` |

---

## 6. Hygiene Detail

- **`unsafe`**: 0 sites — clean.
- **Production `panic!`**: 0 — all 32 `panic!` matches are in test modules only.
- **`todo!`/`unimplemented!`/TODO/FIXME**: 0 — clean.
- **`#[allow(dead_code)]`**: 0 — **improved** (was 3 in previous audit).
- **`unwrap()`**: 493 matches across 40 files (was ~490). Most are in test code or on infallible operations; production hotspots: `parallel.rs` `to_str().unwrap()` on paths, `api.rs:337` serve unwrap.
- **`from_utf8_lossy`**: 79 sites — unchanged.
- **`anyhow!`**: 106 sites — unchanged.
- **`Regex::new`**: 30 uncached sites — up from 23.
- **`OnceLock`**: 5 files use the cached pattern correctly (`pdf.rs`, `elements.rs`, `code_highlight.rs`, `math_layout.rs`, `text_support.rs`).
- **RC4** (`security.rs:453-474`): textbook-correct KSA/PRGA, no drop-256 (correct for PDF interop). No constant-time comparison (moot until password-verify API exists).
- **Positives**: `validate_cert_id()` guard consistent across `CertificateStore`; `async_api.rs` exemplary (`tokio::fs` + `spawn_blocking`, no unwraps); ttf-parser integration fully fallible; `chart.rs` and CSS parser panic-free.

---

## 7. Documentation Drift ("Docs are code" violations)

1. **Version incoherence**: Cargo.toml = `0.1.10`; CHANGELOG has no 0.1.10 entry (all work under `[Unreleased]`); README.md:192 tells users to install `pdfrs = "0.2"` (wrong on two counts — version is 0.1.10, not 0.2).
2. **Removed CI still documented**: README CI badge (line 18), CHANGELOG:76-84 (lists 3 workflows as "Added"), TODO.md:311,330-333 (marked `[x]`) — `.github/` does not exist.
3. **README stale on shipped features**: line 263 "stub crypto gated" (real RC4/AES shipped); line 296 "Rasterizer is schematic: text glyphs render as gray rectangles" (glyph-outline rasterization from embedded TTF shipped per CHANGELOG); line 301 "no stacked or multi-series charts yet" (`StackedBar` shipped); line 302 "Full tagged PDF output not yet implemented" (tagged PDF generation shipped per TODO.md). REST API and CSS support absent from README feature list. `protect` undocumented.
4. **SPEC self-contradiction**: SPEC.md:485-493 "Remaining Features" lists encryption ("crypto currently gated to refuse fake protection"), partial-string redaction, image XObject removal, and font-outline rasterization as *not done* — all four shipped per CHANGELOG/TODO.
5. **ARCHITECTURE gaps**: no sections for `async_api.rs`, `cli_repl.rs`, `rtl.rs`, `table_renderer.rs`, `builder.rs`, `parallel.rs`.
6. **Stale test count**: README:269 says "~395 tests"; TODO.md:399 says "455 passing tests"; previous audit found 473. Actual count unknown (could not run tests).
7. **Examples frozen**: no examples cover v0.1.9+ features (encryption, API, redact, search, raster, stacked charts).
8. Minor: stray `output.pdf` at repo root; `USER_GUIDE.md` missing `create-portfolio`/`list-certificates`.

---

## 8. Recommended Fix Priority

1. **Fix or gate the encryption feature** (C2, C3, H1) — either implement spec-conformant Algorithm 2/2.B with a real RNG, or mark `protect`/`encrypt_pdf_bytes` experimental in README/CHANGELOG. Highest user-damage risk.
2. **Fix image redaction** (C1) — delete/neutralize XObject stream objects, not just the `Do` operator.
3. **Close redaction bypasses** (H2) — strip `BT`-gate asymmetry, walk Form XObjects and annotation appearance streams.
4. **Add CI** (H3) — fmt, clippy `-D warnings`, test matrix, `cargo audit`. Restores the safety net every other fix depends on.
5. **Deduplicate `decompress_stream`/`collect_font_metrics`** (H5) — pure deletion; resolves behavioral divergence.
6. **Migrate 30 uncached regexes to `OnceLock`** (H4) — mechanical, pattern already established in 5 files.
7. **API hardening** (M6) — `DefaultBodyLimit`, configurable CORS, `spawn_blocking` (copy from `async_api.rs`).
8. **DoS guards** (M2-M4) — clamp raster dimensions, bound `/W` ranges, add DOM-depth limit to HTML conversion.
9. **Docs sync pass** (§7) — reconcile version, purge dead CI claims, fix stale feature claims, one canonical test count, update SPEC "Remaining Features".
10. **Structural**: split `main.rs` into `cli/` (M9), add `PdfError` facade (H6), decompose `pdf.rs`/`raster.rs`/`content_stream.rs` (M8), tackle `from_utf8_lossy` (M1), add missing doctests and examples.

---

## Appendix: Methodology

- **Source-level review only** — `cargo clippy` and `cargo test` could not run (no network access for crate downloads; `--offline` failed on missing cached `aes v0.8.4`).
- Direct source review of all critical-path modules: `security.rs`, `pdf_ops/security.rs`, `redact.rs`, `api.rs`, `raster.rs`, `html.rs`, `wasm.rs`, `pdf_generator/content_stream.rs`.
- Pattern greps: `unwrap(`, `panic!`, `unsafe`, `todo!`/`unimplemented!`/FIXME/TODO/HACK/XXX, `Regex::new`, `from_utf8_lossy`, `#[allow(dead_code)]`, `OnceLock`, `anyhow!`, `rand`/`getrandom`, `CorsLayer::permissive`, `spawn_blocking`, `DefaultBodyLimit`, `decompress_stream`, `collect_font_metrics`.
- LOC ranking via `wc -l` across all 48 src files.
- Docs-vs-code cross-check: README/CHANGELOG/TODO/SPEC/ARCHITECTURE vs `lib.rs` module list and `main.rs` command enum.
- Not measured: clippy warnings, test count, runtime benchmarks, memory profile, WASM build, `cargo audit`.

Comparison against 2026-08-15 AUDIT.md: **1 of 23 open items fixed** (`#[allow(dead_code)]` cleanup); **1 regressed** (uncached regexes 23 → 30); 21 unchanged. 3 Critical findings remain unresolved through 2 version bumps.
