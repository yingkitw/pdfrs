# Changelog

All notable changes to **pdfrs** are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and the project uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- **Offline CRL revocation checking for signatures** — `verify_pdf_signature_bytes_with_trust_and_revocation` and the CLI `verify-signature --crl <file>` (repeatable, PEM or DER) check every chain certificate against caller-supplied CRLs (`security::RevocationList`). The decision is honest by construction: a CRL counts only when its issuer name matches, its signature verifies with the issuer's public key (RSA/ECDSA, SHA-256) and it is fresh (`nextUpdate`); covered certificates report `NotRevoked` or `Revoked { revoked_at }`, everything else reports `Unchecked { reason }`. OCSP remains out of scope (needs network access). 6 new tests (revoked/clean/stale/wrong-issuer/none/CLI).

- **Knuth–Plass line breaking for rich paragraphs** — `src/typeset.rs`
  (TeX's horizontal-list model: `Node::{Box, Glue, Penalty, Hyphen}`,
  total-fit DP with fitness classes, greedy fallback) restored from the
  pre-0.2 vendored implementation. `emit_rich_paragraph` now builds a
  box/glue list (words = boxes, spaces = glue with stretch w/2 / shrink
  w/3, hyphenation points = `Node::Hyphen` discretionary breaks at
  `\hyphenpenalty` 50) and chooses breakpoints by minimum total demerits
  (tolerance 2.0) instead of greedy first-fit. Line ratios come from the
  DP, replacing the clamped post-hoc justification. Widow/club control
  (`\widowpenalty`/`\clubpenalty` semantics via `paragraph_line_chunks`)
  is restored with it: no single line at a page bottom, no single carried
  line. 20 recovered typeset unit tests pass verbatim.
- **Justified paragraphs** — `emit_rich_paragraph` now justifies non-final
  lines with TeX interword glue semantics (stretch `w/2`, shrink `w/3`,
  `\parfillskip` ragged last line). Stretch ratio clamped to ≤ 3 (greedy
  breaks can leave a nearly-empty line that TeX's tolerance would reject);
  shrink never below 2/3 of the space width. Single-word lines and the
  final line are left-aligned. `emit_wrapped_text` (plain lines) is
  unchanged.
- **Multi-language hyphenation at line breaks** — `src/hyphenate.rs` (Liang's
  algorithm) restored from the pre-0.2 vendored implementation and extended to
  four pattern languages: American English (ushyphmax, 2/3 minima), German
  (hyph-utf8 de-1996 reformed, 2/2), French (hyph-utf8 fr, 2/2), and Spanish
  (hyph-utf8 es, 2/2), selected via `HyphenationLang::from_bcp47`.
  `OptimizedPdfGenerator::with_hyphenation(Option<HyphenationLang>)` (and the
  `generate_pdf_bytes_internal*` pipeline) breaks over-long words at
  pattern-based hyphenation points and draws `-` at the line end, in both
  `emit_rich_paragraph` and `emit_wrapped_text`. Mono/code runs and
  non-alphabetic words are never hyphenated. Off by default (`None`) —
  output is byte-identical when disabled. Algorithm-level expectations are
  pinned against pyphen for all four languages.
- **Configurable line-break tolerance** —
  `PageLayout::with_paragraph_tolerance(f32)` sets the Knuth–Plass breaker's
  maximum glue adjustment ratio (default 2.0, previously hardcoded).
  `emit_rich_paragraph` reads it from the layout; `emit_wrapped_text`
  (greedy path) is unaffected.
- **First-line paragraph indent (`\parindent`/`\noindent`)** —
  `PageLayout::with_paragraph_indent_em(f32)` sets the default first-line
  indent (em units); `Element::RichParagraph.indent_em: Option<f32>`
  overrides it per paragraph (`Some(0.0)` = `\noindent` flush-left).
  Headings still suppress the indent via the existing `prev_was_heading`
  rule when `indent_em` is `None`.
- **`OptimizedPdfGenerator::with_accessibility(AccessibilityOptions)`** — accessibility
  (tagged PDF, document language, title) can now be combined with the profile's
  compression, font subsetting, and image-base-dir settings in one `generate_bytes`
  call. Previously callers had to choose between `generate_tagged_pdf_bytes` (no
  image base, no subsetting) and `OptimizedPdfGenerator` (accessibility silently
  dropped — `OptimizationSettings.tagged_pdf` was never forwarded). Untagged
  output is byte-for-byte unchanged (accessibility defaults to `None`).
- **`formalmethods` bounded proofs** — `tests/proof_validation.rs` (6 tests):
  panic-freedom for `validate_pdf_bytes`, `PdfDocument` / `LazyPdfDocument` load,
  `sandbox_pdf_bytes`, `unescape_pdf_string`, and `decode_pdf_hex_string` on CI-sized finite domains
  (`cargo test --test proof_validation`)

### Changed

- **MSRV 1.87** (was 1.85) — aligns with `is_multiple_of` and current `clippy -D warnings` gate
- **Dependency and footprint optimization** — `syntect` narrowed from the
  `default-fancy` meta-feature to the minimal set the code highlighter
  actually uses (`parsing`, `default-syntaxes`, `default-themes`,
  `regex-fancy`), dropping `plist`, `yaml-rust`, `serde_json`, and the
  `html` module from the dependency graph. `flate2` switched to the
  `zlib-rs` backend (`default-features = false` + `runtime_detection`),
  the fastest pure-Rust inflate/deflate implementation. Added a
  `[profile.release]` with fat LTO, `codegen-units = 1`, and stripped
  symbols. `pdfcli` release binary: ~8.0 MB → ~5.9 MB (−26%).
- **Smaller embedded hyphenation data** — `build.rs` now zlib-compresses
  the four Liang pattern files (~362 KiB → ~160 KiB) that ship inside the
  binary; they are decompressed once on first use. `pdfcli` release
  binary: ~5.9 MB → ~5.7 MB.
- **`ttf-parser` replaced by `skrifa`/`read-fonts`** — glyph outline
  extraction (rasterizer), unicode/CID glyph-id encoding, advance widths,
  and font validity gates now use the maintained `skrifa 0.42` +
  `read-fonts 0.39` stack (`ttf-parser 0.25.1` is RUSTSEC-2026-0192,
  unmaintained). Zero new packages — both were already in the dependency
  tree via `subsetter`. Shared entry point `pdf::parse_font_ref`;
  rasterized output is unchanged (`raster_parity` suite green).
- **`syntect` replaced by a built-in highlighter** — `code_highlight.rs`
  is now a dependency-free per-language scanner (comments, strings,
  numbers, keywords for ~20 language profiles). Removes `syntect` and its
  transitive tree (`fancy-regex`, `bincode`, `walkdir`, `plist`,
  `yaml-rust`, `serde_json`, ~370 KiB embedded syntax dump) — normal-dep
  packages 151 → 133. Trade-off: highlighting is line-local and
  approximate (no cross-line state, no Sublime-syntax context matching);
  exotic languages fall back to plain text. 9 new unit tests cover the
  scanner.

### Fixed

- **PDF encryption now interoperates with external readers** — `pdfcli
  protect` output previously produced `/Encrypt` dictionaries that qpdf,
  Acrobat-class readers, and Ghostscript could not authenticate. Fixed the
  `/U` entry (R3+ hashed the file key instead of `padding || /ID[0]`),
  the RC4 round loops (missing the unmodified-key pass / wrong iteration
  range), the Algorithm 2.B revision-6 hash (salt was re-concatenated
  every round instead of evolving `K`), the missing mandatory `/Perms`
  block in R6 dictionaries, and the trailer `/ID` emitted as a bare
  string instead of a two-element array. Verified against qpdf 12.4.3
  (`--decrypt` with user and owner passwords, wrong-password rejection)
  for RC4-40, RC4-128, AES-128, and AES-256; `/O`, `/U`, hash, `/UE`
  and `/Perms` outputs are pinned to qpdf-generated reference vectors.

### Added

- **Python / PyPI package** — `pyproject.toml` + maturin (`pip install pdfrs`):
  `render_markdown_to_pdf`, `html_to_pdf_bytes`, `merge_pdfs`, `validate_pdf_bytes`,
  and `version` via PyO3 (`python` Cargo feature). See [docs/PYPI.md](docs/PYPI.md).

### Added

- **Rasterizer parity: images, clipping paths, transparency and text rendering
  modes.** The native PDF → PNG rasterizer (`src/raster/`) now renders:
  - **Image XObjects** (`Do`) — decoded from `FlateDecode` (with PNG/TIFF
    predictors), `DCTDecode` (a new built-in baseline JPEG decoder),
    `ASCIIHexDecode`, `ASCII85Decode` and `RunLengthDecode` payloads, in
    `/DeviceGray`, `/DeviceRGB`, `/DeviceCMYK`, `/Indexed` and `/ICCBased`
    colour spaces at 1, 2, 4, 8 and 16 bits per component, with `/SMask` soft
    masks and `/ImageMask` stencils. Images are painted through the current
    transformation matrix, exactly as PDF defines placement.
  - **Clipping paths** (`W` / `W*`) — rasterized into device-space coverage
    masks (non-zero and even-odd fill rules) and intersected with the active
    clip. The clip is part of the graphics state, so `q` / `Q` save and
    restore it.
  - **`/ExtGState`** (`gs`) — constant alpha (`/ca` fill, `/CA` stroke) and
    line width (`/LW`).
  - **Text rendering modes** (`Tr`) — fill, stroke, fill+stroke, and
    invisible (mode 3 paints nothing but still advances the cursor).
- **Raw PDF scanning for the rasterizer** (`src/raster/raw.rs`,
  `src/raster/resources.rs`) — a nesting-aware dictionary parser and
  byte-accurate object/stream lookup. The crate's general-purpose dictionary
  parser is whitespace-tokenised and flattens nested dictionaries, so
  `/Resources << /XObject << /Im1 7 0 R >> >>` could not be resolved by it;
  resources and binary stream payloads are now read from the original PDF
  bytes instead of a lossy UTF-8 conversion.

### Added

- **Certificate trust-chain validation** (the `sign` feature). Cryptographic
  validation proved that the covered bytes were signed by the key in the
  embedded certificate, but said nothing about *who* that key belongs to. The
  signer can now embed the issuing CA certificates with the signature
  (`SigningKeyMaterial::with_chain`), and `verify_pdf_signature_bytes_with_trust`
  chains the signer certificate up to a root in a `TrustStore` — each link
  verified with the issuer's public key (RSA PKCS#1 v1.5 or ECDSA P-256,
  SHA-256) and each certificate checked against its validity window. The
  result reports whether the chain reaches a trusted root, and why not when it
  does not. CLI: `pdfcli verify-signature --trusted-cert <pem>` (repeatable)
  and `--trust-dir <dir>`. Revocation (CRL/OCSP) is **not** evaluated: it
  needs network access. Covered by 7 `trust_chain` integration tests (3-level
  chain, wrong-anchor, empty store, CLI path).
- **Form XObject rendering in the native rasterizer.** A `/Subtype /Form`
  object invoked with `Do` is now rendered instead of being skipped: its
  `/Matrix` is composed onto the current transformation matrix, its `/BBox`
  clips its content, and it resolves against its own `/Resources` (fonts,
  nested XObjects and `/ExtGState`). The caller's graphics state is restored
  when the form returns, and nesting is limited to 8 levels. Form XObjects are
  common in real-world PDFs (letterheads, logos, repeated furniture), so this
  closes a visible gap in `pdfcli rasterize-pdf` output.

### Fixed

- **Curved glyphs are no longer collapsed into straight chords.** The Bézier
  flattening used a "control-polygon length minus chord length" flatness test,
  which goes negative for a curve that bulges away from its chord — so whole
  curve halves were emitted as single straight segments. Glyph outlines came
  out as crude polygons and rendered as blobs with stray marks. The flattening
  now uses the standard Anti-Grain Geometry flatness test (the perpendicular
  distance of the control points from the chord), and the subdivided halves are
  emitted in path order. Text in the rasterizer now has accurate letterforms.
- **Glyph counters stay hollow.** Each contour of a glyph was filled
  separately, so the counter of an "o", "e" or "p" was filled solid. All
  contours of a glyph are now filled together with the non-zero winding rule,
  which is what TrueType outlines are designed for.
- **Strokes no longer compound translucency.** The rasterizer stamped a round
  brush along each path segment, so overlapping stamps blended repeatedly and
  a partially transparent stroke converged to an opaque one. Stroke coverage
  is now accumulated per pixel (maximum over all segments) and blended exactly
  once, which also improves anti-aliasing of wide strokes.
- **Binary stream payloads are no longer corrupted.** The rasterizer now reads
  image data from the original PDF bytes rather than from a lossy UTF-8
  conversion of the whole file.
- **Glyph outlines no longer overflow their advance width.** A glyph is now
  scaled horizontally to occupy exactly the advance width the PDF declares for
  it, so a mismatch between the font program's metrics and the PDF width table
  cannot make neighbouring glyphs overlap.

### Changed

- **The remaining large modules were split into cohesive submodules** (public
  APIs unchanged — every previously public path resolves exactly as before):
  - `src/pdf_generator/mod.rs` (1,350 LOC) → `objects` (`PdfGenerator`/
    `PdfObj`), `fonts` (shared font resources), `pipeline` (the
    `generate_pdf_bytes*` entry points and `render_page_range`), `assembly`
    (PDF object assembly, outlines and catalog)
  - `src/pdf/mod.rs` (1,220 LOC) → a 61-line facade; its 1,158-line test
    module was co-located with the submodules the tests exercise, which
    surfaced 14 byte-identical duplicate tests that are now removed
    (554 tests pass, down from 567, with no loss of coverage)
  - `src/pdf_ops/security.rs` (1,186 LOC) → `encrypt`, `objects`, `sign`,
    `verify`, `certificates`, `regexes`
  - `src/image.rs` (1,008 LOC) → `model`, `load`, `filters`, `embed`
  - `src/redact.rs` (994 LOC) → `model`, `apply`, `document`, `rewrite`
  Every file in the crate is now below ~1,000 lines of code.

## [0.2.1] - 2026-11-13

### Fixed

- **WASM `wasm-pack` builds** — set `[lib] crate-type = ["cdylib", "rlib"]` so
  `wasm-pack` can link browser bindings while native callers still use the
  `rlib`. Run `./scripts/build-wasm.sh` (or `wasm-pack build … --features wasm
  --no-default-features`) after pulling this release.

## [0.2.0] - 2026-10-25

### Added

- **Real cryptographic PKCS#7/CMS PDF signing** (`sign` cargo feature, enabled
  by default). New `sign_pdf_cms` / `sign_pdf_cms_bytes` APIs and
  `pdfcli sign --key <pem>` build a detached CMS `SignedData` (SHA-256,
  embedded signer certificate) over the `/ByteRange`-covered bytes with an
  RSA (PKCS#1 v1.5) or ECDSA P-256 PKCS#8 PEM key, spliced into an
  `/adbe.pkcs7.detached` incremental update. `verify_pdf_signature` now
  performs true cryptographic validation: it parses the CMS container,
  recomputes the digest over the declared `/ByteRange` ranges, and verifies
  the signature against the embedded certificate — `SignatureInfo::valid` is
  honest (`true` = cryptographically verified over the covered ranges, no
  trust-chain evaluation; `false` = not a CMS signature or validation
  failed). The legacy `sign_pdf` placeholder path is unchanged and still
  documented as structure-only. CLI `verify-signature` prints validity.
  Implementation: hand-rolled minimal DER reader/writer for the fixed
  `SignedData` shape (`src/pdf_ops/signing.rs`), `rsa` + `p256` +
  `x509-cert` crates for key/certificate handling, `rcgen` as dev-only test
  certificate generator. 7 unit + 6 integration tests cover ECDSA/RSA
  round-trips, tamper detection, placeholder honesty, and unsupported-key
  errors.

### Removed

- **GitHub Actions workflows removed from the repository** (`ci.yml`,
  `audit.yml`, `release.yml`; the `.github/` directory no longer exists).
  This is an intentional project decision. Verification is the documented
  local gate: `cargo fmt --check`, `cargo test` (default + `--no-default-features`
  + `--features api`), wasm32 build, `cargo doc --no-deps`, and strict clippy —
  see ARCHITECTURE.md "CI/CD Infrastructure". The 2026-10-25 audit run executed
  the full gate green. The README CI badge and other current-state
  CI references were removed with it.

### Fixed

- **`cargo test --no-default-features` compiles again.** `tests/integration.rs`
  imported `pdfrs::parallel` unconditionally; the import and
  `test_parallel_merge_pdfs` are now gated behind the `parallel` feature.
- **`cargo build --features wasm` (wasm32-unknown-unknown) compiles again.**
  `src/raster/fonts.rs::system_font_candidates` defined font paths only for
  macOS/Linux/Windows; a fallback empty list was added for other targets.
  Both gates had regressed silently after the GitHub Actions workflows were
  removed from the repository.
- **API `/api/v1/search` no longer masks worker failures.** A panicked or
  failed blocking task previously collapsed into HTTP 200 with zero hits
  (`.unwrap_or_default()`); the handler now returns an explicit
  `500 Internal Server Error` with a `worker task failed` message, matching
  the error handling of every other endpoint. Added endpoint tests for hit
  results, malformed-PDF input (graceful zero hits), and invalid base64.

### Added

- Removed the `anyhow` runtime dependency. CLI examples and handlers now use standard `Box<dyn Error>`, and the API server returns `std::io::Result<()>`.

- Soft hyphen (U+00AD) round-trip support: the Markdown parser, PDF text encoder, base-14 fallback, and `pdf_to_markdown_bytes` extractor all preserve U+00AD so hand-crafted break points survive the Markdown → PDF → Markdown loop. `encode_pdf_text` now emits UTF-16BE hex (with BOM) for strings containing U+00AD, and `normalize_for_base14_font` (used by `PDFRS_BASE14_NORMALIZE`) renders U+00AD as a visible `-`.
- Encryption now accepts PDFs containing object streams or cross-reference streams. Compressed objects are expanded into regular objects and xref streams are replaced with a fresh classic xref table before the encrypted document is emitted.

### Changed

- **Large modules split into cohesive submodules** (public APIs unchanged — every
  path below still resolves exactly as before):
  - `src/security.rs` (1,678 LOC) → `src/security/` (`encryption`, `signature`,
    `certificates`, plus `mod.rs` with the shared test module)
  - `src/html.rs` (1,648 LOC) → `src/html/` (`tokenizer`, `css`, `convert`)
  - `src/elements.rs` (1,462 LOC) → `src/elements/` (`types`, `inline`,
    `parser`)
  - `src/search.rs` (1,393 LOC) → `src/search/` (`pages`, `metrics`, `walker`)
  - `src/pdf_ops/mod.rs` (1,366 LOC) → `src/pdf_ops/` (`manipulate`,
    `imaging`; `mod.rs` now holds only wiring, shared helpers, and tests)
- All-algorithm encryption round-trip integration test split into 4 per-algorithm `#[test]` functions (`tests/integration.rs`) so `cargo test`'s parallel runner executes them concurrently. Wall time for the encryption round-trip drops from ~41s to ~16s in debug mode (AES-256 R6 key derivation dominates); coverage is identical to the previous serial loop.

### Changed (breaking)

- **Typed error model** (`src/error.rs`): every fallible library API now
  returns `pdfrs::Result<T>` (`Result<T, PdfError>`) instead of
  `anyhow::Result<T>`. The new `PdfError` enum classifies failures by
  domain — `Io`, `InvalidPdf`, `Parse`, `PageNotFound`, `Crypto`,
  `Image`, `Svg`, `InvalidInput`, `Unsupported`, `Context` (wraps a
  cause with a message; see `root_cause()`), and `Other` — and
  implements `std::error::Error`, so `?` still converts into
  `anyhow::Error` / `Box<dyn Error>` for callers that use them. This is
  a breaking change for library consumers who matched on `anyhow`
  internals; CLI behavior is unchanged. All ~127 `anyhow!` construction
  sites in the library were migrated.

### Changed

- **God modules decomposed** (audit M8/M9) with identical public APIs:
  - `src/pdf.rs` (3,038 LOC) → `src/pdf/` (`objects`, `parser`,
    `text_extract`, `sandbox`, `diff`, `decode`, `validation`), with
    `mod.rs` re-exporting every public item so `pdfrs::pdf::*` paths are
    unchanged.
  - `src/raster.rs` (2,622 LOC) → `src/raster/` (`surface`,
    `interpreter`, `fonts`, `base14`, `png`, `pdf_access`).
  - `src/vector.rs` (2,170 LOC) → `src/vector/` (`path`, `svg_document`,
    `xml`, `transform`, `emit`).
  - `src/pdf_generator/content_stream.rs` (2,415 LOC) →
    `src/pdf_generator/content_stream/` (`builder`, `elements`,
    `charts`, `math`, `page_assembly`, `render`).
  - `src/main.rs` (2,113 LOC) → thin entry point plus `src/cli/`
    (`args`, `mod` dispatch, and `commands/{generation, conversion,
    manipulate, vector_raster, inspect, security, service}` handlers).
    `--help` output and all command behavior are byte-identical.

### Added

- **Anti-aliased rasterization** (`src/raster/`): pages now render at 3×
  (2× for very large pages, budget-capped) and are box-downsampled, so
  fills, strokes, and glyphs get smooth edges instead of hard pixels.
- **Base-14 letterforms in the rasterizer**: when no font is embedded,
  the rasterizer now uses a substitute system font (or
  `PDFRS_UNICODE_FONT_PATH`) to draw real glyph outlines for base-14
  text, falling back to the gray glyph-block rectangles only when no
  font can be found. Widths still come from the base-14 tables, keeping
  layout identical.
- 20 new tests: `error` unit tests, CLI-handler compile coverage, AA
  edge-pixel assertion, substitute-font letterform assertion. Test
  count: 487 → 507.

### Security

- **Spec-conformant encryption** (`src/security.rs`): the Standard Security
  Handler was rewritten to the PDF 1.7 / ISO 32000-2 algorithms. V1-V4 now
  implement full Algorithm 2 (including the trailer `/ID` input),
  Algorithm 3.3 (`/O` with the 19-round RC4 chain), and Algorithms
  3.4/3.5 (`/U`). AES-256 now emits revision 6 (V5/R6): random 32-byte
  file key, random validation/key salts, `/U`/`/O`/`/UE`/`/OE` per
  Algorithms 2.A-2.F, and the hardened iterative Algorithm 2.B hash
  (AES-128-CBC zero-padded rounds with SHA-256/384/512 selection). AES-CBC
  stream encryption uses a fresh random IV per object instead of a
  deterministic hash. New `getrandom` dependency (non-wasm targets;
  encryption returns a clear error on `wasm32-unknown-unknown`).
  `PdfSecurity::generate_encryption_materials(&id)` replaces the broken
  dict/key entry points, which produced deterministic keys and
  non-standard `/O`/`/U` values that no conforming reader would accept.
- **Byte-safe document encryption** (`src/pdf_ops/security.rs`):
  `encrypt_pdf_bytes` no longer round-trips binary PDFs through
  `String::from_utf8_lossy` (which corrupted Flate streams and could panic
  on offset splicing). Objects are scanned byte-precisely with
  `/Length`-verified stream boundaries, streams and literal strings
  (escape-decoded, nesting-aware) are encrypted, `/Length` entries are
  rewritten, and the output is rebuilt with a fresh xref table, a
  trailer carrying `/Encrypt`, `/ID`, `/Root`, `/Info`, and a proper
  `startxref`/`%%EOF` chain. Documents using object streams or
  cross-reference streams are rejected with a clear error instead of
  being corrupted.
- **True image redaction** (`src/redact.rs`): redacting an image region now
  removes the image XObject object itself from the document (after
  verifying nothing else references it), not just the `Do` operator — the
  image bytes can no longer be extracted from the output.
- **Redaction coverage**: text-showing operators are now masked even
  outside `BT…ET`, and Form XObjects plus annotation appearance streams
  (`/AP`) referenced from the page are rewritten too.


### Added

- **CI restored** (`.github/`): fmt + strict clippy (default and `api`
  features), multi-OS test matrix, `api` feature job, WASM build,
  minimal-features build/test, benchmark compile check, `cargo-audit`
  (push/PR + weekly), and tag-triggered publish workflow.
- `encrypt_pdf_bytes_with_id` — encryption variant returning the file key
  and accepting an explicit `/ID` (for callers that need to decrypt later).
- `sign_pdf_bytes` — in-memory digital-signature incremental update.
- 17 new tests: encryption roundtrips for all four algorithms
  (byte-exact stream decryption, structure, xref validation, AES-256
  non-determinism), object-stream rejection, sign offset checks, redaction
  of images from documents, outside-`BT` masking, HTML depth-cap safety,
  API body-limit 413, R6 hash self-consistency, and RC4 empty-key error.
  Test count: 473 → 487.
- **Glyph-outline rasterization** (`src/raster.rs`): native PDF rasterizer now
  renders actual glyph outlines from embedded TrueType fonts (TTF) instead of
  schematic gray rectangles. Extracts `/FontFile2` streams from font
  descriptors, including Type0 fonts via `/DescendantFonts`. Uses `ttf-parser`
  for glyph outline parsing and fills flattened Bézier curves as polygons.
  Falls back to gray rectangles for base-14 fonts or fonts without embedded
  data. Raw PDF byte scanning works around the whitespace-tokenised dict
  parser's truncation of inline dictionaries.
- **Basic CSS support** (`src/html.rs`): HTML-to-PDF pipeline now parses
  `<style>` tags and inline `style` attributes. Supports `font-weight`,
  `font-style`, `text-align`, `color`, `background-color`, `font-size`,
  `margin`, `padding`, and `border` properties. Selectors: tag (`p`), class
  (`.classname`), tag.class (`p.highlight`), and id (`#id`). CSS rules
  cascade with inline styles taking highest priority.
- **PDF encryption** (`src/security.rs`): RC4 40-bit, RC4 128-bit,
  AES-128-CBC, and AES-256-CBC encryption and decryption (later reworked
  to fully spec-conformant algorithms — see Security above). New crates:
  `md-5`, `aes`, `cbc`.
- **Redaction improvements** (`src/redact.rs`): image XObject removal
  (detects `Do` operators referencing images whose CTM placement
  intersects redaction regions and removes them) and partial-string
  redaction (masks only individual characters whose bounding boxes
  intersect redaction regions, preserving surrounding text). CTM tracking
  for accurate image placement detection.
- **Multi-series stacked bar charts** (`src/chart.rs`,
  `src/elements.rs`, `src/pdf_generator/content_stream.rs`): new
  `ChartKind::StackedBar` variant and `ChartSeries` struct for named
  multi-series data. `series:` directive in chart fence declares series
  names; data lines use `Label, v1, v2, v3` format. Legend with colored
  series indicators rendered below chart.
- **REST API wrapper** (`src/api.rs`, behind `api` feature): axum-based
  HTTP server with endpoints for PDF generation (`/api/v1/generate`),
  merge (`/api/v1/merge`), split (`/api/v1/split`), search
  (`/api/v1/search`), redaction (`/api/v1/redact`), text extraction
  (`/api/v1/extract`), and health check (`/api/v1/health`). CORS is
  configurable via `router_with_cors` (no permissive default).
  New crates: `axum`, `tower-http`, `base64`. New byte-based helpers:
  `pdf_ops::merge_pdfs_from_bytes`, `pdf_ops::split_pdf_from_bytes`.
- **WASM polish**: Web Worker offloading (`wasm/worker.js`,
  `wasm/worker-client.js`) for off-main-thread PDF generation with
  zero-copy transfer. IndexedDB caching (`wasm/cache.js`) for the
  compiled WASM binary, keyed by crate version for auto-invalidation.
  New `version()` export for cache key management. `syntect` switched
  to `default-fancy` (pure Rust regex) for WASM compatibility.
  Updated `example.html` with mode toggle (worker vs main thread).
- **GitHub Actions CI** (`.github/workflows/ci.yml`): automated testing
  pipeline with rustfmt check, clippy (advisory), multi-OS test matrix
  (ubuntu/macos/windows), WASM build verification, minimal-feature build +
  test, and criterion benchmark compile check.
- **Security audit workflow** (`.github/workflows/audit.yml`): `cargo-audit`
  on every push/PR plus weekly schedule for dependency vulnerability scanning.
- **Release workflow** (`.github/workflows/release.yml`): tag-triggered
  `cargo publish` to crates.io + GitHub Release with auto-generated notes.
- `rust-toolchain.toml` pins stable Rust with rustfmt + clippy components.


### Changed

- **API hardening** (`src/api.rs`): request bodies are limited via
  `RequestBodyLimitLayer` (50 MB default, `AppState.max_body`), CPU-heavy
  handlers run in `tokio::task::spawn_blocking`, CORS is no longer
  permissive by default (`router_with_cors` attaches an explicit policy),
  and `api::serve` returns `Result` instead of `unwrap`/`process::exit`.
- **Regex caching**: all 26 hot-path `Regex::new` sites across
  `pdf_ops/{forms,structure,tables,security}`, `incremental`, `vector`,
  and `cli_repl` now use the `OnceLock` pattern via local `*_regex!`
  macros (matching `pdf.rs`/`elements.rs` conventions).
- Rasterizer allocations are clamped to 32,768 px per dimension and
  CIDFont `/W` ranges are bounded (65,535 glyphs max) to guard against
  malformed documents.
- HTML conversion caps DOM recursion at 128 levels; deeper subtrees are
  flattened iteratively so deep content still converts without stack risk.
- **Module split**: extracted the PDF validation cluster (structural, PDF/A-1b,
  PDF/A-3b, PDF/UA-1, screen reader compliance) from `src/pdf.rs` into a new
  `src/pdf/validation.rs` submodule. Public API is unchanged — all items are
  re-exported at `crate::pdf::`, so `crate::pdf::validate_pdf_bytes` and
  friends continue to work without code changes. `src/pdf.rs` shrank by ~430
  lines. Added 6 focused unit tests inside the new module; total test count
  grew from 389 → 395.


### Fixed

- `rc4_encrypt` returns an error on empty keys instead of panicking
  (`key[i % key.len()]` division-by-zero equivalent).
- Image redaction placement now maps the unit square through the full CTM
  (bbox of all four corners) instead of multiplying `/Width`×`CTM[0]`.
- `sign_pdf` incremental updates: object numbers are allocated past the
  document maximum instead of the colliding `999`, the original catalog is
  copied and extended (not hardcoded `1 0 R`), the digest/`/ByteRange`
  splice is byte-level with fixed-width values (no more lossy-UTF-8
  rewrite of the entire file), and malformed `startxref` is an error
  instead of a slice panic.
- `escape_pdf_name` applied `#` escaping after injecting `#20`, mangling
  names containing spaces.
- Redaction no longer truncates output at the last `/` in the stream when
  removing a `Do` (name operands are tracked explicitly, so `/` inside
  string literals survives).
- `search::collect_font_metrics` only visited catalog-level resources;
  it now scans every object's `/Resources`, so per-page font width tables
  resolve for text extraction, search, and redaction.
- `search::decompress_stream` now validates the full zlib header
  (mod-31 FCHECK), matching `pdf.rs`, and both copies are unified.
- Removed dead code: unused `TextSpan`/`SpanCollector` fields in
  `pdf_to_md.rs`, test-only `prepare_unicode_font_support` gated behind
  `#[cfg(test)]`.

- **Rasterizer text rendering** (`src/raster.rs`): three bugs conspired to
  render all text as gray bars. (1) `extract_font_name` read the font *size*
  token instead of the *name* token before `Tf`, and the `Tf` handler wrongly
  required two numeric operands (the `/Name` token is not numeric), so font
  metrics were never resolved. (2) Glyph outlines were positioned with the
  text-matrix translation applied twice, throwing them off-page. (3) CIDFont
  `/W` arrays (which live on the descendant CIDFont for Type0 fonts) were
  never parsed, so every glyph used the default advance and overlapped.
  Base-14 fonts in the raw-scan path now use the built-in width tables.
- **Search on CID-keyed PDFs** (`src/search.rs`): `search-pdf` found no
  matches in documents using Type0/Identity-H fonts because hex string
  operands were decoded as UTF-8 instead of via the document's `/ToUnicode`
  CMap. Text extraction now uses `decode_pdf_hex_string_with_map`.
- **Table width** (`src/table_renderer.rs`): tables narrower than the content
  area no longer stay cramped; columns expand proportionally to fill the
  available page width.
- **WASM build**: `main.rs` unconditionally imported `parallel` module
  (feature-gated behind `parallel`). Split into conditional import with
  sequential `pdf_ops::merge_pdfs` fallback when `parallel` feature is off.
- **Formatting**: `cargo fmt` applied to fix `cargo fmt --check` failures.
- **Clippy**: resolved all 57 clippy warnings (41 auto-fixed, 16 manual).
  Key fixes: regex-in-loop → `OnceLock` cached regexes; collapsed nested
  matches; `vec![]` → array literal; `as_bytes` after slice; unused variable
  prefixed with `_`; `#[allow(clippy::type_complexity)]` and
  `#[allow(clippy::too_many_arguments)]` on public API functions where
  refactoring would harm readability. CI now enforces `clippy -- -D warnings`.
- **Security: path traversal in `CertificateStore`**: `import`, `get`, and
  `remove` methods used the `id` parameter directly in file paths without
  sanitization. Added `validate_cert_id()` that rejects empty IDs and IDs
  containing `/`, `\`, or `..`. Regression test covers all attack vectors.
- **Misleading function name**: `flatten_cubic_into_unsafe` in `raster.rs`
  contained no `unsafe` code; renamed to `flatten_cubic_into_segments`.

## [0.2.0] — 2026-07-26

Five new capabilities, all pure Rust with **no new dependencies**. Test count
grew from 336 → 389.

### Added

- **Native PDF → PNG rasterization** (`src/raster.rs`, ~1700 LOC).
  Pure-Rust rasterizer with an inline PNG encoder (signature + IHDR +
  zlib-compressed IDAT via `flate2` + IEND, built-in CRC-32). Renders the
  operators emitted by `pdfrs` plus the common content-stream subset from
  other producers (`q`/`Q`, `cm`, color ops, path construction, path
  painting, `BT`/`ET`, `Tf`, text-positioning ops, `Tj`/`TJ`). Base-14 PDF
  font width tables (Helvetica, Times-Roman, Courier). Text is rendered as
  gray glyph-block rectangles sized to advance widths (schematic rasterizer).
  New APIs: `raster::rasterize_page`, `raster::rasterize_all`,
  `RasterPage::to_png`. CLI: `rasterize-pdf`.

- **Full-text search with per-hit bounding boxes** (`src/search.rs`,
  ~1240 LOC). Walks each page's content stream, computes the bounding
  rectangle of every text-show operation, and matches the query
  (case-insensitive substring). Returns `Vec<SearchHit>` with page, matched
  text, snippet, and `Rect` bbox. `Rect::intersects` / `Rect::contains`
  helpers for viewer/redaction integration. CLI: `search-pdf` with optional
  `--json` output. Also the shared content-stream helpers hub used by the
  raster, redact, and pdf_to_md modules.

- **True content-stream redaction** (`src/redact.rs`, ~480 LOC). Rewrites
  page content streams to mask intersecting text instead of relying on
  opaque overlays. `RedactionStyle::BlackBox` (default) replaces intersecting
  text with whitespace-equivalent masks AND appends a solid-black filled
  rectangle over each region; `RedactionStyle::Strip` masks text without the
  overlay. Stream compression preserved (FlateDecode streams are recompressed
  after rewriting). CLI: `redact-pdf` with repeatable
  `--region page,x,y,w,h`.

- **Full SVG document rendering** (`src/vector.rs`, ~900 LOC added). Parses
  a full SVG document with an inline minimal XML parser: `<svg>`, `<g>`,
  `<rect>`, `<circle>`, `<ellipse>`, `<line>`, `<polyline>`, `<polygon>`,
  `<path d="...">`, `<text>`, `<defs>`, `<symbol>`, `<tspan>`. Transform
  composition via `parse_svg_transform` supporting `translate`, `scale`,
  `rotate` (with optional centre), `matrix`, `skewX`, `skewY`. Style
  attributes (`fill`, `stroke`, `stroke-width`, `opacity`) inherited through
  parent `<g>`. Paint parsing supports named colours, `#rgb`/`#rrggbb` hex,
  and `rgb(r,g,b)`. Y-axis flipped so SVG top-left maps to PDF bottom-left.
  New APIs: `parse_svg_document`, `svg_document_to_pdf_bytes`,
  `svg_document_file_to_pdf`. CLI: `draw-svg-file`. Backwards compatible
  with existing `extract_svg_path_d` / `svg_path_to_pdf_bytes`.

- **Structured PDF → Markdown conversion** (`src/pdf_to_md.rs`, ~520 LOC).
  Replaces the plain-text dump produced by `pdf::extract_text`. Walks
  content streams, groups text spans into lines by Y proximity, emits
  real Markdown. Body font size detected by character-count-weighted mode.
  Heading levels 1-5 inferred from `line.max_font_size / body_size` ratios.
  Bullet lists, numbered lists, code blocks (Courier detection), and
  horizontal rules reconstructed. ToUnicode-aware decoding of CID-font
  glyph-ID hex strings. CLI: `pdf-to-md` upgraded; falls back to plain
  `extract_text` on conversion errors.

- **Integration tests** (`tests/capabilities_v2.rs`, 7 end-to-end tests):
  rasterize→search→redact round trip, full SVG document, PDF→MD structure,
  multi-page rasterize, search page attribution, strip-style redact, SVG
  transform composition.

### Changed

- README, SPEC (FR20-FR24), TODO (brainstorming items checked off),
  ARCHITECTURE (5 new module sections) all updated.
- Shared content-stream helpers (`collect_pages_from_doc`,
  `collect_font_metrics`, `tokenize`, `extract_string`, `extract_tj_array`,
  `extract_font_name`, `decompress_stream`, `as_ref_id`, `parse_kids_string`,
  `raw_kids_for_object`) made `pub(crate)` in `search.rs` so the new modules
  reuse a single implementation.
- `pdf::collect_tounicode_gid_map` and `pdf::decode_pdf_hex_string_with_map`
  promoted to `pub(crate)` so `pdf_to_md` can decode CID-font glyph IDs.
- `collect_pages_from_doc` accepts an optional raw-bytes slice and falls back
  to `raw_kids_for_object` to recover from the whitespace-tokenised dict
  parser in `pdf.rs` (which truncates `/Kids [a b c]` to `[a`).

## [0.1.5] — 2026-07

Initial crates.io release: Markdown ↔ PDF, Unicode/CJK with embedded TTF,
charts, multi-column, thesis TOC/citations, merge/split/rotate/reorder,
watermark, annotations, forms, linearized + incremental PDF, PDF/A + PDF/UA
validation, tagged PDF generation, sanitization, sandboxing, digital
signatures + certificate store, plugin system, builder API, WASM build,
streaming + parallel generators, optimization profiles, and `pdfcli` binary.

[Unreleased]: https://github.com/yingkitw/pdfrs/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/yingkitw/pdfrs/releases/tag/v0.2.0
[0.1.5]: https://github.com/yingkitw/pdfrs/releases/tag/v0.1.5
