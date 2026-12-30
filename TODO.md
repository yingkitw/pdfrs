# pdfrs TODO List

This document tracks the planned features, improvements, and tasks for the **pdfrs** project.

## Encryption interop fixes (2026-12-30)

- [x] **Standard Security Handler now interoperates with external readers** — verified end-to-end against qpdf 12.4.3 (`--decrypt` with user + owner passwords, wrong-password rejection) and Ghostscript for all four algorithms (RC4-40/R2, RC4-128/R3, AES-128/R4, AES-256/R6). Bugs fixed: `/U` (R3+) hashed the file key instead of `padding || /ID[0]` per Algorithm 3.5; RC4 round loops ran `0..20` instead of unmodified-key pass + XOR i for i=1..19 (restored correctly for both `/O` and `/U`); Algorithm 2.B concatenated the initial `password||salt||user` triple every round instead of `password||K||user` with the evolving K; R6 `/Encrypt` dictionaries were missing the mandatory `/Perms` block (now emitted via `compute_v5_perms`, "adb" magic + `/P` + `EncryptMetadata` flag, AES-256); trailer `/ID` was emitted as a bare string instead of the required two-element array. 6 qpdf-reference-vector tests pin `/O`, `/U`, Algorithm 2.B hashes, `/UE` file-key recovery and `/Perms` plaintext (`std_reference_tests` + `r6_reference_tests` in `src/security/encryption/crypto.rs`).
- [x] **Caveat:** qpdf's own R3 file is V=2 RC4-128; AES-128 required `--use-aes=y --force-V4` (R4). `/O` is identical across R3/R4 for the same inputs (revision only affects the 50-iteration threshold and the R4 `EncryptMetadata` flag in file-key derivation).

---

## Priority Legend

- 🔴 **Critical**: Must-have for core functionality
- 🟡 **High**: Important features that significantly improve the tool
- 🟢 **Medium**: Nice-to-have features and enhancements
- 🔵 **Low**: Future considerations and minor improvements

---

## Offline CRL revocation checking (2026-12-30)

- [x] **The last signing gap, minus the network dependency** — OCSP needs a responder, but CRLs are files: `security::RevocationList` parses caller-supplied CRLs (PEM/DER) and `verify_pdf_signature_bytes_with_trust_and_revocation` checks every chain certificate. Hand-rolled `TBSCertList` parsing on the existing `der` 0.7 (no new deps; signature verification reuses the trust module's extracted `verify_signature_value` core). Honest statuses: `Revoked { revoked_at }` / `NotRevoked` (only under a verifying + fresh issuer CRL) / `Unchecked { reason }`. CLI: `pdfcli verify-signature --crl <file>` (repeatable). 6 new tests in `tests/trust_chain.rs` incl. a CLI end-to-end run with an rcgen-signed CRL.
- [x] **Remaining out of scope (by design): OCSP, indirect CRLs, distribution-point restrictions.** Recorded in SPEC.md and README limitations.

## ttf-parser → skrifa/read-fonts migration (2026-12-30)

- [x] **Last unmaintained dependency removed** (RUSTSEC-2026-0192): `ttf-parser 0.25.1` → `skrifa 0.42` + `read-fonts 0.39`, zero new packages (both already in-tree via `subsetter`; 168 unique packages after, `cargo tree -i ttf-parser` matches nothing). Shared parse entry `src/pdf/mod.rs::parse_font_ref`; 7 call-site files migrated (raster glyph outlines + `horizontal_fit` + `OutlinePen` builder, unicode/CID encoder, text-extraction reverse map, validity gates, 2 tests). Audit score 9.4 → **9.5** (AUDIT.md 2026-12-30).
- [x] **Verification receipts** — `cargo test` 623 passed + 1 ignored (incl. `raster_parity` 22 glyph-outline parity tests on real system fonts — rasterized output unchanged); clippy `-D warnings` default + `--features api` green; `cargo fmt --check` green; wasm32 lib build green.
- [x] **`audit.yml` restored** (`bac5f87`, same day) — verbatim from `5c3c71e^`: `rustsec/audit-check@v2.0.0` on push/PR + weekly Monday cron. Local `cargo audit` stays offline-blocked; CI runners do the real scan.

## Lint guardrails (2026-12-30)

- [x] **Three-layer lint defense** (no new dependencies): pre-commit hook + manifest lints + CI backstop.
  - **Pre-commit hook** `.githooks/pre-commit` — exact parity copy of the CI lint jobs: `cargo fmt --check` → `cargo clippy --all-targets -- -D warnings` → `cargo clippy --all-targets --features api -- -D warnings` (fast-fail order). Per-clone opt-in: `git config core.hooksPath .githooks`; `--no-verify` bypass documented in the script header. Documented in `docs/CONTRIBUTING.md` (Linting) and `README.md` (Contributing).
  - **Manifest** `[lints.rust] unsafe_code = "deny"` in `Cargo.toml` — compile-time enforcement on every build, feature flag, and platform; grep-verified zero unsafe code (2026-12-30; sole grep hit is a keyword string in `code_highlight.rs`).
  - **CI** `.github/workflows/ci.yml` stays the canonical backstop; the stale "no CI pipeline" claim in `docs/CONTRIBUTING.md` was fixed in the same change.
- [x] **Baseline green before wiring** — never wire a born-red gate. Fixed the 3 clippy findings blocking the baseline first: `question_mark` (`src/chart.rs`), `for_kv_map` + `needless_bool` (`src/pdf/sandbox.rs`); behavior-preserving, full `cargo test` green afterwards.
- [x] **End-to-end verification** — `git config core.hooksPath .githooks` + `git hook run pre-commit`: all three gates ran and printed `pre-commit: OK` (fmt clean; clippy 4.7s warm default features, 52s warm `--features api`).

## Formal validation (2025-12-04)

- [x] **`formalmethods` dev-dep** (0.2.2) — `tests/proof_validation.rs`: bounded `proof::*` on `validate_pdf_bytes`, PDF load paths, `sandbox_pdf_bytes`, `unescape_pdf_string`, `decode_pdf_hex_string` (6 tests; `cargo test --test proof_validation`)
- [x] **Docs / audit alignment** (2026-12-04) — test counts **576** (428 + 112 + 36 doc), `AUDIT.md` ninth pass, `ARCHITECTURE.md` proof gate, `MEMORY.md` harness patterns
- [x] **`proof_sandbox_pdf_bytes_never_panics`** — extends FR9.7 (`sandbox_pdf_bytes` on 2^8 garbage buffers)
- [x] **MSRV 1.87** — `Cargo.toml` matches `is_multiple_of` usage; restores `clippy -D warnings` on current stable (was declared 1.85)

## Codebase Score and Audit Follow-ups (2026-09-13)

- [x] Score the codebase across correctness, security, maintainability, performance, documentation, and CI/portability — **9.3/10** (2026-10-25); see [`AUDIT.md`](AUDIT.md).
- [x] **Ponytail audit** — delete duplicate `unescape_pdf_string` in `pdf_ops/metadata` and unused `PdfTableHelper` escape wrappers; leave linearize serializers / sub-800 LOC splits / CI rebuild alone. (2026-10-25)
- [x] Fix search-API worker-failure masking — `/api/v1/search` returns explicit `500` on blocking-task failure instead of HTTP 200 with zero hits; 3 new endpoint tests. (2026-10-25)
- [x] Fix `--no-default-features` test compile (feature-gate `pdfrs::parallel` use in `tests/integration.rs`) and wasm32 build (empty font-path fallback in `src/raster/fonts.rs`) — both regressed silently after CI workflow removal. (2026-10-25)
- [x] Document signature placeholder semantics prominently (`sign_pdf`, `sign_pdf_bytes`, `verify_pdf_signature` warnings) and API deployment-boundary requirements (`src/api.rs` module docs, SPEC FR27.11). (2026-10-25)
- [x] **Resolve the High audit finding: real cryptographic signing.** CMS `SignedData` builder + parser (`src/pdf_ops/signing.rs`), RSA/ECDSA P-256 PKCS#8 keys, `/ByteRange`-digest verification with honest `valid` flag, `pdfcli sign --key`; fixed latent sign-time digest bug (digest was computed before the `/ByteRange` splice, so it covered placeholder bytes); restored wasm32 build via getrandom 0.2 `js` backend for rand_core 0.6; fixed `cli`-without-`parallel` build. 13 new tests. (2026-10-25)
- [x] **Modularize the five largest source files** (public APIs unchanged): `security.rs` → `security/` (encryption/signature/certificates), `html.rs` → `html/` (tokenizer/css/convert), `elements.rs` → `elements/` (types/inline/parser), `search.rs` → `search/` (pages/metrics/walker), `pdf_ops/mod.rs` → `pdf_ops/` (manipulate/imaging). (2026-10-25)
- [x] **Rasterizer parity batch.** The native rasterizer now renders clipping paths (`W` / `W*`), `/ExtGState` constant alpha and line width, text rendering modes (`Tr`), and image XObjects (`Do`) — including a built-in baseline JPEG decoder for `DCTDecode`, PNG/TIFF predictors, `/Indexed` and `/ICCBased` colour spaces, `/SMask` soft masks and `/ImageMask` stencils. Resources and binary payloads are read from the original PDF bytes with a new nesting-aware scanner (`src/raster/raw.rs`), fixing nested `/Resources` resolution and binary image corruption. (2026-10-25)
- [x] **Rasterizer Form XObject support.** A `/Subtype /Form` object invoked with `Do` is rendered: `/Matrix` composed onto the CTM, `/BBox` clipping, own `/Resources` (fonts, nested XObjects, `/ExtGState`), caller graphics state restored on return, nesting limited to 8 levels. 2 new unit + 4 new integration tests. (2026-10-25)
- [x] **Rasterizer glyph-rendering correctness.** Fixed four pre-existing rendering defects found by rendering the project's own `comprehensive.pdf`: (1) the Bézier flatness test went negative for curves bulging away from their chord, collapsing every curve to a straight chord — replaced with the Anti-Grain Geometry flatness test; (2) each glyph contour was filled separately, filling letter counters solid — now filled together with the non-zero winding rule; (3) translucent strokes compounded to opaque through overlapping brush stamps — coverage is now accumulated per pixel and blended once; (4) binary stream payloads were corrupted by a lossy UTF-8 conversion — now read from the original bytes. Glyph outlines are also scaled to the PDF's declared advance width so they cannot overlap. 25 new unit + 9 new integration tests. (2026-10-25)
- [x] **Signature trust-chain evaluation** (the last Medium audit finding). `SigningKeyMaterial::with_chain` embeds the issuing CA certificates with the signature, and `verify_pdf_signature_bytes_with_trust` chains the signer certificate up to a root in a `TrustStore` — every link verified with the issuer's public key (RSA PKCS#1 v1.5 / ECDSA P-256, SHA-256) and every certificate checked against its validity window. `pdfcli verify-signature --trusted-cert <pem>` / `--trust-dir <dir>` reports the decision. Revocation (CRL/OCSP) stays open: it needs network access. 7 new integration tests with a real 3-level chain. (2026-10-25)
- [x] **Modularize the remaining large files** (public APIs unchanged; re-exported exactly as before):
  - `pdf_generator/mod.rs` (1,350) → `objects` (`PdfGenerator`/`PdfObj`), `fonts` (shared font resources), `pipeline` (all `generate_pdf_bytes*` entry points + `render_page_range`), `assembly` (PDF object assembly, outlines, catalog)
  - `pdf/mod.rs` (1,220) → a 61-line facade; its 1,158-line test module was co-located with the owning submodules (`decode`, `parser`, `validation`, `sandbox`, `diff`, `objects`), which surfaced **14 byte-identical duplicate tests** that were dropped
  - `pdf_ops/security.rs` (1,186) → `encrypt` (protection), `objects` (raw object scanning), `sign` (legacy structural signing), `verify`, `certificates`, `regexes`
  - `image.rs` (1,008) → `model` (`ImageInfo`/`ImageFormat`/`ImageFilter`), `load` (file parsing: PNG/BMP/JPEG), `filters` (pixel filters + PNG scanline reconstruction), `embed` (PDF image XObject creation)
  - `redact.rs` (994) → `model` (`RedactionRegion`/`RedactionStyle`), `apply` (document-level redaction pass), `document` (object/XObject helpers), `rewrite` (content-stream rewriter)
  All files now below ~1,000 LOC; 554 tests pass, clippy `-D warnings` clean. (2026-10-25)
- [x] **Modularize the next-largest files** (public APIs unchanged): `raster/interpreter.rs` → `interpreter/{mod,tokens,text}`, `security/encryption.rs` → `encryption/{permissions,types,handler,crypto}`, `vector/svg_document.rs` → `svg_document/{context,shapes,style}`, `pdf/objects.rs` → `objects/{types,document}`, `pdf_generator/text_support.rs` → `text_support/{math,encode}`; 425 lib tests + clippy `-D warnings` green. (2026-10-25)
- [x] Add encrypted object-stream and xref-stream support to `encrypt_pdf_bytes` — compressed objects are expanded and xref streams are replaced with a fresh classic xref table; integration coverage added.
- [x] Split or optimize the all-algorithm encryption integration test; preserve coverage while reducing its 47–60 second runtime — replaced with 4 per-algorithm `#[test]` functions sharing one helper (`tests/integration.rs::round_trip_encrypt_one_algorithm`); `cargo test`'s parallel runner executes them concurrently, cutting the encryption-test wall time from ~41s to ~16s in debug mode (60% reduction); coverage identical to the previous serial loop.
- [x] Make the WASM API worker-first or provide an async export that avoids blocking the browser main thread — `wasm/worker.js` + `wasm/worker-client.js` off-main-thread API (recommended path) plus `render_markdown_to_pdf_async` Promise-returning export for main-thread use; documented in `src/wasm.rs` module docs. (2026-10-25)
- [x] Keep historical audit counts and status tables aligned with the latest verification run — 2026-10-25 audit reconciled scores and test counts (519) across AUDIT/README/SPEC/TODO; stale 2026-09-27 table marked historical.

## Phase 1: Core Functionality (Current Development)

### 🔴 Critical

- [x] Basic PDF generation from text
- [x] PDF parsing and text extraction
- [x] Markdown to PDF conversion
- [x] PDF to Markdown conversion
- [x] CLI interface with subcommands
- [x] Font selection (basic Type 1 fonts)
- [x] Multi-page support
- [x] Compression handling (deflate)
- [x] Table rendering from Markdown

### 🟡 High

- [x] Better text extraction with PDF operator handling
- [x] Image support framework
- [x] Error handling improvements
- [x] Performance optimizations
- [x] Roundtrip MD->PDF->MD with complex examples
- [x] PDF stream parsing for Tj text operators
- [x] Escaped parentheses handling in PDF strings
- [x] Integration tests for roundtrip validation (17 test cases)
- [x] Complex PDF generation examples validated via round-trip:
  - [x] `full_features.md` — broad element coverage (headings, lists, tables, code, images, …)
  - [x] `technical_report_complex.md` — dense tables, multi-language code, nested lists (23KB, 6+ pages)
  - [x] `api_reference_complex.md` — definitions, footnotes, code examples, feature matrix (28KB, 8+ pages)
  - [x] `math_and_formulas.md` — LaTeX math blocks/inline, code blocks, tables, formulas (27KB, 14 pages)
- [x] Library API integration tests (generate_pdf_bytes + validate_pdf_bytes, portrait + landscape batch)
- [x] Math parsing library API test (MathBlock + MathInline element detection + PDF generation)
- [x] Complex math formula PDF roundtrip test (limits, fraction, roots, integral/sum/product, set operators, quantifiers)
- [x] Extended math symbol coverage (mathbb sets, set relations, logic symbols, common function aliases) with regression tests
- [x] Rebalanced Unicode CID font default width to reduce text overlap while preserving compact spacing
- [x] Emit per-glyph CID `/W` widths + `/ToUnicode` CMap; fix rich inline styling/wrapping for comprehensive PDF quality
- [x] Text extraction prefers document ToUnicode maps (works with subset Identity-H fonts)
- [x] Display-math layout: stacked fractions, ∑/∏ limits above/below, ∫ side scripts
- [x] Code blocks use Unicode Type0 when embedded (CJK-safe) + wrap long lines to content width
- [x] Comprehensive fixture covers Chinese / Japanese / Korean prose and CJK-in-code samples
- [x] Multi-column layout (`PageLayout::with_columns`, `<!-- columns:N -->`, gutter rules, CLI `--columns`)
- [x] Markdown image embedding in md→PDF (`![alt](path)` → `/XObject`, relative to markdown/fixture dir)
- [x] Markdown charts (` ```chart bar|line|pie` ` → vector charts via `chart` module)
- [x] Academic thesis elements — `<!-- pagenumber:roman|arabic|none -->`, running headers, `<!-- toc -->`, figure/table numbering, `[@key]` citations + `<!-- bibliography -->`

---

## Phase 2: Enhanced Features

### 🔴 Critical

- [x] Complete image support implementation
  - [x] JPEG embedding with proper positioning (DCTDecode)
  - [x] PNG dimension parsing
  - [x] BMP dimension parsing
  - [x] Image scaling and optimization (aspect-ratio preserving)
  - [x] CLI add-image command wired up
  - [x] PNG pixel data embedding
  - [x] BMP pixel data embedding

### 🟡 High

- [x] Advanced PDF parsing
  - [x] Font encoding handling (WinAnsiEncoding, MacRomanEncoding)
  - [x] Text positioning and layout analysis (Td/Tm operator tracking)
  - [x] TJ array operator support for text extraction
  - [x] Improved dictionary parsing
  - [x] Octal escape handling in PDF strings
  - [x] Cross-reference stream parsing (for PDF 1.5+) — `parse_xref_stream` with /W field widths
  - [x] Object stream handling — `parse_object_stream` for /Type /ObjStm

- [x] Enhanced Markdown features
  - [x] Task list support
  - [x] Footnotes and references (definitions + inline ref stripping)
  - [x] Definition lists
  - [x] Strikethrough text
  - [x] Blockquote support (nested)
  - [x] Tables with alignment parsing (left/center/right)

- [x] PDF generation improvements
  - [x] Modularized `pdf_generator.rs` into focused helper submodules (`code_highlight`, `text_support`, `unicode_support`)
  - [x] Fixed mixed ASCII+Unicode rendering in Type0 font mode (prevent garbled ASCII headings when Unicode support is active)
  - [x] Text justification and alignment (H1 centered, TextAlign enum)
  - [x] Page numbering
  - [x] Header font size hierarchy (H1-H6)
  - [x] Code block reduced font size with background, border, and page-break support
  - [x] Horizontal rule rendering
  - [x] Watermarks — `watermark` CLI command (diagonal text, configurable opacity/size)
  - [x] Page orientation (landscape/portrait) with --landscape CLI flag
  - [x] Math/formula rendering (MathBlock with blue background + accent border, MathInline italic)
  - [x] LaTeX-to-text math conversion (Greek letters, operators, fractions, integrals, sums, limits)
  - [x] Inline math parsing inside rich paragraphs (`$...$` in standard paragraph lines)
  - [x] Unicode-aware text width estimation and wrapping (CJK/emoji-aware)
  - [x] UTF-16BE-safe text emission used consistently in line/code/math rendering paths
  - [x] Base-14 font compatibility fallback for unicode/math visibility (transliteration + `[U+XXXX]` marker)
  - [x] Math symbols render correctly in italic/oblique math paths under embedded Unicode font mode
  - [x] Regression tests for inline math detection in formatting parser
  - [x] Fixed font object ID references in PDF assembly
  - [x] Fixed table rendering crash with ragged row column counts
  - [x] Soft hyphen (U+00AD) round-trip — preserved in Markdown parser, `encode_pdf_text`, `decode_pdf_hex_string`, and `pdf_to_markdown_bytes`; 7 unit + integration tests; base-14 fallback maps to `-`
  - [x] Multi-language hyphenation at line breaks (2026-12-11) — `src/hyphenate.rs` Liang algorithm; pattern sets for en (ushyphmax), de (hyph-utf8 de-1996), fr, es selected via `HyphenationLang::from_bcp47`; `OptimizedPdfGenerator::with_hyphenation(Option<HyphenationLang>)` breaks over-long words at pattern points and draws `-` at the line end (rich + plain wrappers; mono/code and non-alphabetic words excluded; off by default); expectations pinned against pyphen

### 🟢 Medium

- [x] Font improvements
  - [x] Embedded font support
  - [x] TrueType font handling
  - [x] Unicode Type0/CIDFont resource generation with embedded FontFile2
  - [x] Glyph-ID CID text encoding for embedded Unicode font (fix garbled CJK/Greek/math rendering)
  - [x] Configurable unicode font path via `PDFRS_UNICODE_FONT_PATH`
  - [x] Font size variations within document (headers, code blocks)
  - [x] Text color support — `Color` struct (RGB), code blocks in gray

- [x] Security features
  - [x] Password protection — `PdfSecurity` with user/owner passwords
  - [x] User/owner permissions — `PdfPermissions` with PDF 1.7 compliance
  - [x] Digital signatures — **cryptographic PKCS#7/CMS signing** (`sign` feature: `sign_pdf_cms`/`sign_pdf_cms_bytes`, `pdfcli sign --key`; RSA PKCS#1 v1.5 or ECDSA P-256 PKCS#8 keys, SHA-256, embedded certificate) with true verification in `verify_pdf_signature` (digest over `/ByteRange`, honest `valid` flag); **trust-chain evaluation** via `TrustStore` / `verify_pdf_signature_bytes_with_trust` / `SigningKeyMaterial::with_chain` and `pdfcli verify-signature --trusted-cert` / `--trust-dir` (revocation still open); legacy structural placeholder `sign_pdf` unchanged and documented as not for authentication (2026-10-25)
  - [x] PDF sanitization — `PdfDocument::sanitize()` strips JavaScript, launch actions, external file references, additional actions; `sanitize-pdf` CLI command

- [x] Performance improvements
  - [x] Memory usage optimization — `parse_objects()` streams lines without allocating a full line index; lazy document retains single byte buffer
  - [x] Faster PDF parsing — compiled regex cache via `OnceLock` on hot parse/extract/validate paths
  - [x] Streaming processing for large files — `StreamingPdfGenerator`, `LazyPdfDocument`
  - [x] Parallel processing where applicable — `parallel.rs` with rayon

---

## Phase 3.5: Advanced Features (Surpassing Ghostscript)

### 🔴 Critical (Competitive Advantages)

#### FR12: Streaming & Incremental Processing
- [x] **FR12.1**: Streaming PDF generation — `StreamingPdfGenerator` struct with incremental page writing to `BufWriter<File>`
- [x] **FR12.2**: Page-by-page lazy loading — `render_page_range()` renders all elements, slices the resulting page streams to the requested `Range<usize>`, and assembles a standalone PDF with only the selected pages
- [x] **FR12.3**: Incremental PDF writing — `StreamingPdfGenerator::finish()` writes header, objects, xref, and trailer incrementally
- [x] **FR12.4**: Lazy PDF document — `LazyPdfDocument::load_from_bytes()` indexes stream object byte ranges without parsing dictionaries/arrays; `get_text()` lazily decompresses only content streams with text operators

#### FR13: Performance & Parallelism
- [x] **FR13.1**: `rayon` dependency for parallelism — `Cargo.toml` dependency and `parallel.rs` module
- [x] **FR13.2**: Parallel page rendering — `ParallelPdfGenerator::generate_markdown_pdfs_parallel()` with `par_iter()`
- [x] **FR13.3**: Parallel PDF merging — `merge_pdfs_parallel()` loads inputs concurrently, `extract_text_parallel()`, `validate_pdfs_parallel()`, `count_pages_parallel()`, `process_pdfs_parallel()`
- [x] **FR13.4**: SIMD text width calculations — `estimated_text_width()` now processes ASCII text in 8-byte chunks with unrolled `< 128` checks (auto-vectorizable by LLVM), falling back to scalar ASCII runs and per-char Unicode handling
- [x] **FR13.5**: Async PDF API for web servers — `async_api` module gated behind `async` Cargo feature; `tokio::fs` for non-blocking I/O, `tokio::task::spawn_blocking` for CPU-bound parsing/generation; `load_pdf_async()`, `generate_pdf_async()`, `optimize_pdf_async()`, `validate_pdf_async()`, `validate_pdf_a_async()`

#### FR15: Developer Experience
- [x] **FR15.1**: Builder API with fluent interface — `PdfBuilder` with `.with_layout()`, `.with_font()`, `.add_heading()`, `.add_paragraph()`, `.build()`, `.build_bytes()`
- [x] **FR15.2**: Property-based testing with `proptest` — `proptest` dev-dependency with tests in `compression.rs`, `image.rs`, `pdf_ops.rs`, `elements.rs`
- [x] **FR15.3**: Diff/patch support for version control — `diff_pdf_bytes()` compares two PDFs structurally (object count, page count, added/removed/modified objects, text similarity via Jaccard); `diff-pdfs` CLI command
- [x] **FR15.4**: Hot-reload during development — `watch-markdown` CLI command polls source file modification time and regenerates PDF on changes; configurable poll interval; `watch_markdown_to_pdf()` API function
- [x] **FR15.5**: Interactive REPL for PDF manipulation — `repl` CLI command with `load`, `save`, `text`, `pages`, `validate`, `validate-pdfa`, `optimize`, `sanitize`, `attach`, `info`, `help`, `quit` commands; stateful session with `PdfDocument`

#### FR18: Intelligent Optimization
- [x] **FR18.1**: Smart content-aware compression — `optimize-pdf` CLI command with stream recompression via `PdfDocument::to_bytes()`
- [x] **FR18.2**: Font subsetting to reduce file size — `prepare_unicode_font_support_with_subsetting()` with `subsetter` crate; collects used chars/glyphs, builds `GlyphRemapper`, subsets embedded TrueType font; `OptimizedPdfGenerator` respects `subset_fonts` setting; integration test verifies smaller PDF with embedded font
- [x] **FR18.3**: Object deduplication across pages — `PdfDocument::deduplicate_objects()` with deterministic content hashing and reference rewriting, integrated into `optimize_pdf_bytes()`
- [x] **FR18.4**: Optimization profiles (web, print, archive, ebook)
- [x] **FR18.6**: Linearized PDF (Fast Web View) — `linearize` module writes `/Linearized` dict with `/L` `/O` `/E` `/N` `/T`, first-page object priority; `linearize-pdf` CLI; Web/Ebook profiles set `linearize: true` and `optimize_pdf_bytes` / `OptimizedPdfGenerator` apply it
- [x] **FR18.7**: Incremental PDF updates — `incremental` module appends objects + xref/trailer with `/Prev`; `incremental_set_info` / `incremental_add_text_annotation`; `incremental-update` CLI; capability showcase validates prefix preservation
- [x] **Capability showcase** — `tests/fixtures/capability_showcase.md` + `tests/capability_validation.rs` (plugins, outlines, pages, linearize, incremental, vector/SVG/3D)
- [x] **Comprehensive PDF generator** — `comprehensive` module + bundled fixture `tests/fixtures/comprehensive_document.md`; CLI `generate-comprehensive` (default `comprehensive.pdf`); test `tests/comprehensive_pdf.rs` writes `tests/output/comprehensive_document.pdf` and root `comprehensive.pdf`

### 🟡 High Impact

#### FR14: Smart Content Analysis
- [x] **FR14.1**: Structure detection (headings, sections) — `detect-structure` CLI command with font-size heuristics
- [x] **FR14.2**: Table extraction to CSV/Excel formats — `extract-tables` CLI command
- [x] **FR14.3**: Form field detection and filling — `detect-form-fields` / `fill-form-fields` CLI commands
- [x] **FR14.4**: Content-aware image compression — `optimize_pdf_bytes` skips DCTDecode/JPXDecode/JBIG2Decode image streams to avoid re-wrapping already-compressed images in FlateDecode
- [x] **FR14.5**: PDF/A-1b validation — `validate-pdfa` CLI command with encryption, JS, font embedding, and XMP checks

#### FR16: WebAssembly Support
- [x] **FR16.1**: Add `wasm-bindgen` — optional `wasm-bindgen` dependency behind `wasm` Cargo feature; `rayon` made optional behind `parallel` feature so `wasm32-unknown-unknown` can compile without thread-dependent crates
- [x] **FR16.2**: WASM-compatible API — `wasm.rs` module with `render_markdown_to_pdf(md: &str) -> Result<Vec<u8>, JsValue>`; pure in-memory pipeline (no filesystem); `parallel` module conditionally compiled with `#[cfg(feature = "parallel")]`
- [x] **FR16.3**: JavaScript bindings and npm package — `wasm/package.json` with metadata and build script; `wasm/example.html` browser demo; `scripts/build-wasm.sh` for `wasm-pack` builds
- [x] **FR16.4**: Canvas-based PDF viewer in browser — `wasm/viewer.js` renders generated PDF bytes onto canvas via pdf.js; `wasm/example.html` demo with live preview and download

### 🟢 Medium

#### FR17: Advanced Format Support
- [x] **FR17.1**: PDF 2.0 specification features — `PdfVersion` enum (`V1_4`, `V2_0`) with `header()` and `supports_utf8_strings()`; added to `PageLayout` via `with_version()`; `PdfGenerator` uses version-aware header (`%PDF-2.0`); integration test verifies both versions generate valid, text-extractable PDFs
- [x] **FR17.2**: PDF/A-3 and PDF/UA validation — `validate_pdf_a3_bytes()` extends PDF/A-1b checks with embedded file requirement; `validate_pdf_ua_bytes()` checks /MarkInfo, /StructTreeRoot, /Lang, Title, no encryption, embedded fonts; `validate-pdfa3` and `validate-pdfua` CLI commands
- [x] **FR17.3**: Embedded file attachments — `PdfDocument::embed_file()` creates /EmbeddedFile stream and /Filespec objects, wires them into catalog's /Names -> /EmbeddedFiles name tree; `attach-file` CLI command
- [x] **FR17.4**: PDF portfolios and collections — `create_portfolio_pdf()` bundles multiple files into a portfolio PDF with `/Collection` catalog entry, schema (Name/Description columns), sort order, and embedded files; `create-portfolio` CLI command
- [x] **FR17.5**: 3D annotations (U3D) — `ThreeDAnnotation`, `create_pdf_with_3d_annotation` / `_bytes` embed `/Type /3D` `/Subtype /U3D` stream + `/Subtype /3D` annotation with `/3DD` / `/3DA`; `embed-3d` CLI; `pdf_contains_3d_u3d()` helper

#### FR19: Security
- [x] **FR19.1**: Malformed PDF sanitization — `PdfDocument::sanitize()` removes JavaScript (`/JS`, `/JavaScript`), launch actions (`/S /Launch`), external file references, additional actions (`/AA`), and `OpenAction` from catalog; `sanitize-pdf` CLI command
- [x] **FR19.2**: JavaScript action sandbox — `detect_javascript_actions()`, `PdfDocument::sandbox()`, `sandbox_pdf_bytes()` API; strips annotation `/A`/`/AA` JavaScript actions, `javascript:` URIs, and document-level script name trees; `sandbox-pdf` CLI command with action report
- [x] **FR19.3**: Digital signature creation/verification — `DigitalSignature` struct with SHA-256 content digest, `sign-pdf` and `verify-signature` CLI commands
- [x] **FR19.4**: Certificate management — `SigningCertificate`, `CertificateStore` (PEM import/list/get/remove), SHA-256 fingerprints, `/Cert` embedding in signatures, `extract_certificates_from_pdf()`; `import-certificate`, `list-certificates` CLI; `sign --certificate` / `--cert-id`

---

## Quick Wins (This Session)

### High Impact, Low Complexity
1. ✅ **Table border rendering** (COMPLETED)
2. ✅ **Code block text visibility** (COMPLETED)
3. ✅ **Text wrapping** (COMPLETED)
4. ✅ **FR12.3**: Streaming PDF write (wired `create-streaming` CLI command, fixed `StreamingPdfGenerator::finish` object ID generation)
5. ✅ **FR13.3**: Parallel PDF merge (wired to `merge` CLI command via `parallel::merge_pdfs_parallel`)
6. ✅ **FR15.1**: Builder API (fluent `PdfBuilder` in `src/builder.rs`, exported via `lib.rs`)
7. ✅ **FR18.4**: Optimization profiles (wired `--profile` to `create`/`md-to-pdf` CLI commands with real FlateDecode stream compression via `flate2`)

---

## Phase 3: Advanced Features

### 🟡 High

- [x] PDF manipulation features
  - [x] PDF merging (combine multiple PDFs) — `merge` CLI command
  - [x] PDF splitting (extract pages) — `split` CLI command
  - [x] Page reordering — `reorder` CLI command (comma-separated page order)
  - [x] Page rotation — `rotate` CLI command (0/90/180/270°)

- [x] Advanced image features
  - [x] Image filters and effects — `ImageFilter` (grayscale, invert, brightness, contrast, sepia), PNG scanline reconstruction, `apply_image_filters()` / `create_filtered_image_pdf()`; `filter-image` CLI
  - [x] Multiple images per page — `create_pdf_with_images` API
  - [x] Image overlay and watermarking
  - [x] Image extraction from PDFs — `extract-images` CLI command (JPEG DCTDecode + raw binary fallback)
  - [x] Vector graphics support — `vector` module with `VectorCanvas` / `VectorShape` (line, rect, ellipse, polygon, Bézier path); PDF operators `m`/`l`/`c`/`re`/`S`/`f`/`B`; `draw-vector` CLI demo

- [x] Form and annotation support
  - [x] Interactive form fields
  - [x] Text annotations — `TextAnnotation` + `create_pdf_with_annotations` API
  - [x] Link annotations — `LinkAnnotation` with URI actions
  - [x] Highlighting and markup — `HighlightAnnotation` with QuadPoints

- [x] Table extraction to CSV — `extract-tables` CLI command with position-based heuristic detection

### 🟢 Medium

- [x] Metadata handling
  - [x] Document properties (title, author, subject, keywords) — `md-to-pdf-meta` CLI
  - [x] Producer tag (pdf-cli)
  - [x] Custom metadata fields
  - [x] Metadata preservation during conversion

- [x] Accessibility features
  - [x] Tagged PDF structure types (`StructureType` enum, 35 types)
  - [x] `StructureElement` tree with alt_text, actual_text
  - [x] `element_to_structure()` mapping for all Element variants
  - [x] `AccessibilityOptions` builder (tagged_pdf, language, title)
  - [x] Full tagged PDF generation in output — `generate_tagged_pdf_bytes()` creates `/StructTreeRoot`, `/MarkInfo << /Marked true >>`, `/Lang`, and `/Title` in catalog/Info dictionary; generated PDFs pass `validate_pdf_ua_bytes()` checks
  - [x] `OptimizedPdfGenerator::with_accessibility()` (2026-12-09) — tagged PDF/language/title now compose with profile compression, font subsetting, and image-base-dir in one `generate_bytes` call (previously the generator path silently dropped accessibility)
  - [x] Screen reader compliance testing — `check_screen_reader_compliance_bytes()` combines PDF/UA validation with text-extraction checks; `check-screen-reader` CLI command; integration test for complex tagged Markdown

- [x] Localization
  - [x] Multi-language error messages — `i18n` module (`Locale`, `MsgId`, `t`/`tf`); catalogs for en/es/de/fr/zh/he/ar; `localize_validation()`; CLI global `--lang` (also `PDFRS_LANG` / `LANG`)
  - [x] Locale-specific formatting — `format_integer` / `format_decimal` (thousands + decimal separators per locale)
  - [x] RTL text support — `rtl` module (Hebrew/Arabic detection, visual reorder, punctuation mirroring); auto RTL for RTL-dominant lines; `PageLayout::with_rtl()` / `md-to-pdf --rtl`

---

## Phase 4: Ecosystem and Integration

### 🟡 High

- [x] Library API
  - [x] Crate for use as a library (`pdf-rs` with `pub mod` exports)
  - [x] `generate_pdf_bytes()` — in-memory PDF generation without filesystem
  - [x] `validate_pdf()` / `validate_pdf_bytes()` — structural PDF validation
  - [x] `PdfValidation` result struct (errors, warnings, page_count, object_count)
  - [x] Rich `Element` enum with 27 variants for document modeling (math, charts, columns, thesis)
  - [x] `PdfDocument::load_from_bytes()` — in-memory PDF parsing without filesystem
  - [x] `PdfDocument::to_bytes()` — round-trip serialization for PDF optimization
  - [x] Rust API documentation (rustdoc with examples) — module-level `//!` docs added to all public modules (`elements`, `pdf_generator`, `pdf_ops`, `pdf`, `image`, `compression`, `builder`, `streaming`, `parallel`, `wasm`); cross-referenced types and runnable examples in `lib.rs`
  - [x] Example usage patterns (examples/ directory) — `examples/basic.rs` (generate PDF from Markdown), `examples/merge.rs` (merge PDFs), `examples/optimize.rs` (optimize with Web profile), `examples/watermark.rs` (add text watermark)

- [x] Plugin system
  - [x] Plugin architecture — `plugin` module with `ParserPlugin` / `GeneratorPlugin` traits and `PluginRegistry`
  - [x] Custom parser plugins — line hook via `parse_markdown_with_hook`; built-in `CalloutPlugin` (`:::note` / `:::warning` / …)
  - [x] Custom generator plugins — `transform_element` pass before PDF render; `PdfBuilder::add_markdown_with_plugins`
  - [x] Third-party integrations — CLI `md-to-pdf --plugins callouts`; register custom plugins via `PluginRegistry`
- [x] Document outlines / bookmarks — headings emit `/Outlines` + `/PageMode /UseOutlines` during PDF assembly

### 🟢 Medium

- [x] WebAssembly support
  - [x] Compile to WASM — `wasm-bindgen` integration with `wasm` Cargo feature; `wasm-pack` build via `scripts/build-wasm.sh`
  - [x] Browser-based PDF processing — `wasm/example.html` demo generates PDFs client-side with `render_markdown_to_pdf()`
  - [ ] Web interface

- [x] Cloud integration
  - [x] REST API wrapper — `src/api.rs` with axum (behind `api` feature); endpoints: generate, merge, split, search, redact, extract, health; CORS enabled; 3 API tests
  - [ ] Cloud storage providers
  - [ ] Batch processing

---

## Quality and Maintenance Tasks

### 🔴 Critical

- [x] Comprehensive test suite (576 tests as of 2026-12-04: 428 lib + 112 integration + 36 doc-tests, 1 doc-test ignored; +6 `proof_validation`; 14 byte-identical duplicate tests removed when the `pdf` test module was co-located with its owning submodules)
  - [x] Unit tests for all modules (pdf, pdf_generator, pdf_ops, elements, markdown, image, compression)
  - [x] Integration tests for workflows (roundtrip, merge, split, rotate, watermark, reorder, metadata)
  - [x] Round-trip validation tests (generate → validate → parse → verify all element types)
  - [x] Performance benchmarks (criterion-based)
  - [x] Property-based tests (proptest for compression, image, pdf_ops, elements modules)
  - [x] Automated testing pipeline — GitHub Actions CI was shipped, then **intentionally removed** from the repository (2026-10); verification is local/manual, see ARCHITECTURE.md "CI/CD Infrastructure" for the gate list

- [x] Documentation
  - [x] README.md with all CLI commands and examples
  - [x] ARCHITECTURE.md with module descriptions
  - [x] SPEC.md with functional requirements
  - [x] API documentation (rustdoc with examples) — module-level `//!` docs on all public modules; `cargo doc` generates clean docs
  - [x] User guide — `docs/USER_GUIDE.md` with installation, CLI reference, library API examples, and common workflows
  - [x] Contributing guidelines — `docs/CONTRIBUTING.md`

### 🟡 High

- [x] Code quality improvements
  - [x] Code refactoring for maintainability — clippy auto-fixes applied (41 suggestions); remaining warnings resolved
  - [x] Error handling consistency — `Result` propagation throughout; no silent failures
  - [x] Memory safety verification — no `unsafe` blocks in codebase; renamed misleading `flatten_cubic_into_unsafe` → `flatten_cubic_into_segments`; PDF parsing is iterative (not recursive) so no stack overflow risk on deeply nested input
  - [x] Security audit — path traversal vulnerability in `CertificateStore` fixed (`validate_cert_id` rejects `/`, `\`, `..`, empty IDs); encrypt/decrypt stubs properly return `Err`; sanitization/sandboxing modules verified; regression test added (425 tests total)
  - [x] Full security remediation (2026-08-20 audit) — spec-conformant encryption (Alg 2/3.3/3.4/3.5 + R6 2.A-2.F with `getrandom`), byte-safe `encrypt_pdf_bytes` with xref rebuild, true image-object redaction, redaction of Form XObjects / annotation `/AP` streams / text outside `BT…ET`, byte-level signature splicing, API hardening (body limit, `spawn_blocking`, opt-in CORS), raster/`/W` DoS guards, HTML recursion cap (487 tests total)
- [x] Remaining audit deferrals
  - [x] Typed error enum to replace `anyhow`-only model — shipped `src/error.rs`
    (`PdfError` + `pdfrs::Result`); all ~127 library `anyhow!` sites migrated;
    CLI keeps `anyhow` via `std::error::Error` auto-conversion
  - [x] Split god modules — `pdf.rs` → `pdf/` (7 files), `raster.rs` → `raster/`
    (6 files), `vector.rs` → `vector/` (5 files), `content_stream.rs` →
    `content_stream/` (6 files), `main.rs` → thin entry + `cli/` (9 files);
    public APIs unchanged
  - [x] WASM exports: async/worker-first API to avoid main-thread blocking — `render_markdown_to_pdf_async` Promise export + worker-first `wasm/worker.js` / `wasm/worker-client.js`; worker path is documented as the recommended default
  - [x] Object-stream / xref-stream support in `encrypt_pdf_bytes` — object streams are expanded and xref streams are rebuilt as classic xref tables

- [x] CI/CD improvements — workflows shipped, then **intentionally removed** (2026-10); local gate list lives in ARCHITECTURE.md, latest verification evidence in AUDIT.md
  - [x] Automated testing on multiple platforms — GitHub Actions matrix (ubuntu/macos/windows) (since removed with the rest of CI)
  - [x] Automated release process — tag-triggered crates.io publish workflow (since removed)
  - [x] Performance regression testing — `cargo bench --no-run` compile check (benchmarks remain; CI runner removed)
  - [x] Dependency vulnerability scanning — cargo-audit workflow restored 2026-12-30 (`rustsec/audit-check`, push/PR + weekly cron); `cargo audit` locally needs network for the advisory DB

### 🟢 Medium

- [ ] Monitoring and analytics
  - [ ] Performance metrics
  - [ ] Error tracking

---

## Research and Investigation

### 🔵 Low

- [x] PDF 2.0 specification research — `PdfVersion` enum with V1_4/V2_0; header generation; UTF-8 string support foundation laid
- [ ] Advanced compression algorithms
- [ ] Machine learning for OCR integration
- [x] Vector graphics (SVG) support — SVG path `d` parser (`M/L/H/V/C/S/Q/T/Z`) → `VectorCanvas`; `draw-svg` CLI (`--path` / `--file`)
- [x] 3D PDF support investigation — U3D 3D annotations via `embed-3d` (FR17.5)

### Audit follow-ups (2026-07-22)

- [x] Gate stubbed security encrypt/decrypt (`src/security.rs`) — protected paths return `Err`
- [x] Make `build_page_streams` return `Result` (in-memory generate + load; no silent empty Vec)
- [x] Align `streaming` with main generator (text fallbacks; layout directives no-op)
- [x] Propagate image embed / XObject failures instead of silent placeholder
- [x] Sync Element count (27) + SPEC multi-column FR + fix AGENTS.md domain copy
- [x] Tighten `comprehensive_pdf` asserts (Chart/Columns/Image/Toc); wire `syntect` highlighting
- [x] Split mega-files (incremental): accessibility → `pdf_generator/accessibility.rs`; REPL → `cli_repl.rs`; remove dead `generate_with_info`; dedupe `escape_pdf_string`; drop scratch examples
- [x] Further splits: `ContentStreamBuilder`, `pdf_ops` domain clusters — `pdf_ops` split into `metadata.rs`, `annotations.rs`, `forms.rs`, `security.rs`, `tables.rs`, `structure.rs`, `portfolio.rs` submodules; `pdf_generator` split into `content_stream.rs` (`ContentStreamBuilder` + element rendering) and `layout.rs` (`PageLayout`, `Color`, `TextAlign`, font helpers) submodules

### Brainstorming (Competitive Intelligence — 2026-07)

Capabilities in peer projects worth prioritizing:

- ~~**Native page rasterization**~~ — shipped: `src/raster/` + `rasterize-pdf` CLI (pure Rust PNG output, anti-aliased rendering, TrueType glyph outlines when available, base-14 width tables)
- ~~**Full-text search with highlight boxes**~~ — shipped: `src/search.rs` + `search-pdf` CLI (per-hit `Rect` bboxes, case-insensitive, JSON output)
- ~~**Office/HTML round-trip conversion**~~ — shipped: `src/html.rs` (~1,050 LOC); lightweight HTML parser → `Element` pipeline; `html-to-pdf` CLI; `parse_html()`, `html_to_pdf()`, `html_to_pdf_bytes()` API; 25 unit tests
- ~~**True redaction**~~ — shipped: `src/redact.rs` + `redact-pdf` CLI (content-stream rewrite; `BlackBox` and `Strip` styles)
- **OCR for scanned PDFs** (Gigapdf) — built-in recognizer without Tesseract
- ~~**Real PDF encryption**~~ — shipped: RC4 40/128-bit, AES-128/256-CBC in `src/security.rs`; `protect_pdf` encrypts streams + strings with `/Encrypt` dict
- ~~**Redaction improvements**~~ — shipped: image XObject removal + partial-string redaction in `src/redact.rs`
- ~~**Multi-series stacked bar charts**~~ — shipped: `ChartKind::StackedBar`, `ChartSeries`, `series:` directive, legend rendering
- ~~**REST API wrapper**~~ — shipped: `src/api.rs` with axum (generate/merge/split/search/redact/extract/health)
- ~~**Vector path / SVG drawing**~~ — shipped: `vector` + SVG path `d` import (`draw-svg`); full SVG docs (groups/transforms/text) shipped via `parse_svg_document` + `draw-svg-file` CLI
- ~~**Document outlines / bookmarks**~~ — shipped: `/Outlines` from headings + `/PageMode /UseOutlines`
- ~~**Linearized (web-optimized) PDF**~~ — shipped: `linearize` module + `linearize-pdf` CLI; Web/Ebook optimize profiles apply `/Linearized`
- ~~**Incremental PDF saves**~~ — shipped: `incremental` module (`incremental_set_info`, `incremental_add_text_annotation`, `/Prev` trailer); `incremental-update` CLI
- ~~**Structured PDF → Markdown**~~ — shipped: `src/pdf_to_md.rs` (headings, lists, code blocks, ToUnicode-aware); `pdf-to-md` CLI upgraded
- **PRC 3D / rich media** (Acrobat) — beyond U3D: PRC streams, `/RichMedia` annotations
- **Web Worker offloading** (MantisPDF) — ✅ shipped: `wasm/worker.js` + `wasm/worker-client.js` for off-main-thread PDF generation
- **IndexedDB WASM module caching** (PDFNova) — ✅ shipped: `wasm/cache.js` with version-keyed cache for instant reloads
- **Multi-language bindings** (PDF Oxide) — ✅ Python via maturin (`pip install pdfrs`); JS/WASM shipped; Go/C# open
- **Rasterizer parity items** (PDFium/Ghostscript gap): ✅ shipped for clipping paths
  (`W n` / `W* n`), `/ExtGState` constant alpha (`ca`/`CA`) and line width (`LW`),
  text rendering modes (`Tr`), and image XObject drawing (`Do`) — including a
  built-in baseline JPEG decoder for `DCTDecode` payloads, PNG/TIFF predictors,
  `/Indexed` and `/ICCBased` colour spaces, `/SMask` soft masks and `/ImageMask`
  stencils. Resources and binary payloads are now read from the original PDF
  bytes with a nesting-aware scanner (`src/raster/raw.rs`), and **Form XObject
  rendering** (`/Matrix` composed onto the CTM, `/BBox` clipping, own
  `/Resources`, depth-limited to 8 levels). Still open: tiling/shading
  patterns, transparency groups, and progressive or arithmetic-coded JPEGs.
- ~~**Plugin hooks for Element → PDF**~~ — shipped: `ParserPlugin` / `GeneratorPlugin` + `CalloutPlugin`

### Capability Drop (2026-07-26) — native raster/search/redaction/SVG features

- [x] **Native PDF → PNG rasterization** — `src/raster/`; pure-Rust PNG encoder with CRC-32; base-14 font width tables; cubic Bézier flattening; `rasterize_page` / `rasterize_all` APIs; `rasterize-pdf` CLI; 8 unit tests
- [x] **Full-text search with bounding boxes** — `src/search.rs` (~1240 LOC); shared content-stream walker (re-used by raster/redact/pdf_to_md); `SearchHit { page, text, snippet, bbox }`; case-insensitive matching; `search-pdf` CLI with `--json` output; 7 unit tests
- [x] **True content-stream redaction** — `src/redact.rs` (~480 LOC); rewrites content streams to mask intersecting text; `BlackBox` and `Strip` styles; `redact-pdf` CLI with repeatable `--region page,x,y,w,h`; 5 unit tests
- [x] **Full SVG document rendering** — extended `src/vector.rs` (~900 LOC added); `<g transform>`, `<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`, `<path>`, `<text>`; minimal XML parser; `parse_svg_transform` (translate/scale/rotate/matrix/skew); `draw-svg-file` CLI; 12 new unit tests
- [x] **Structured PDF → Markdown** — `src/pdf_to_md.rs` (~520 LOC); headings (font-size ratios), bullets, numbered lists, code blocks (Courier detection), horizontal rules; ToUnicode-aware CID font decoding; `pdf-to-md` CLI upgraded with plain-text fallback; 10 unit tests
- [x] **Integration tests** — `tests/capabilities_v2.rs` (8 end-to-end tests: rasterize→search→redact round trip, SVG document, PDF→MD structure, multi-page rasterize, TOC pagination, etc.)
- [x] **Shared parsing helpers** — `search::collect_pages_from_doc` (with raw-bytes fallback for truncated `/Kids` arrays), `raw_kids_for_object`, made `collect_tounicode_gid_map` / `decode_pdf_hex_string_with_map` `pub(crate)`
- [x] **Glyph-outline rasterization from embedded TTF** — `src/raster/`: `ttf-parser` glyph outline extraction from `/FontFile2` streams (including Type0 via `/DescendantFonts`); Bézier flattening + polygon fill; raw PDF byte scanning for font metrics; gray-rectangle fallback for base-14 fonts
- [x] **Basic CSS support in HTML→PDF** — `src/html.rs`: `<style>` tag parsing, inline `style` attribute parsing; selectors (tag, `.class`, `tag.class`, `#id`); properties (`font-weight`, `font-style`, `text-align`, `color`, `background-color`, `font-size`, `margin`, `padding`, `border`); cascading with inline priority
- **Historical test count**: 455 passing tests at the 2026-07-26 capability drop; run `cargo test` for the current count

---

## Long-term Vision

### Future Considerations

- [x] Full PDF 2.0 compliance — version header and `PdfVersion` support implemented; UTF-8 string encoding foundation in place

---

## Timeline Estimates

### Phase 1 (Q1 2026): Core Foundation

- Core PDF functionality
- Basic CLI interface
- Initial testing

### Phase 2 (Q2 2026): Feature Enhancement

- Advanced parsing and generation
- Image support
- Performance improvements

### Phase 3 (Q3-Q4 2026): Advanced Features

- PDF manipulation
- Security features
- Form and annotation support

### Phase 4 (Q1 2027): Ecosystem

- Library API
- Plugin system
- WebAssembly support

---

## Resource Planning

### Team Structure (Future)

- **Core Developers**: PDF spec experts, Rust developers
- **QA Engineers**: Testing and quality assurance
- **Documentation Writers**: User guides and API docs
- **Community Managers**: User support and feedback

### Technology Stack

- **Core**: Rust (for performance and safety)
- **Testing**: Rust testing framework, property testing
- **CI/CD**: none — GitHub Actions workflows intentionally removed (2026-10); local cargo gates (fmt/test/clippy/doc, see ARCHITECTURE.md)
- **Documentation**: Markdown, mdBook
- **Distribution**: Cargo, crates.io

---

## Risk Assessment

### Technical Risks

- **PDF Complexity**: The PDF specification is vast and complex
- **Performance**: Large file processing may be challenging
- **Compatibility**: Ensuring broad PDF format support

### Mitigation Strategies

- **Incremental Development**: Build features incrementally
- **Community Involvement**: Leverage community knowledge
- **Extensive Testing**: Comprehensive test coverage

---

## Success Metrics

### Technical Metrics

- **Performance**: <1s for 1MB PDF processing
- **Memory**: <100MB for typical operations
- **Compatibility**: Support for 90% of common PDFs

### User Metrics

- **Adoption**: Growing user base
- **Contributions**: Community involvement
- **Issues**: Low bug rate, quick resolution

---

This TODO list serves as a roadmap for the **pdfrs** project, guiding development priorities and ensuring a structured approach to feature implementation and quality improvement.
