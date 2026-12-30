# Contributing to pdfrs

Thank you for your interest in contributing to **pdfrs**! This document provides guidelines for contributors.

## Code of Conduct

This project adheres to a code of conduct. By participating, you are expected to uphold this code.

## Getting Started

### Prerequisites

- Rust (latest stable version)
- Git

### Setup

1. Fork the repository
2. Clone your fork:
   ```bash
   git clone https://github.com/yingkitw/pdfrs.git
   cd pdfrs
   ```
3. Create a new branch for your feature:
   ```bash
   git checkout -b feature-name
   ```

## Development Workflow

### Building

```bash
cargo build
```

### Running Tests

```bash
cargo test
```

Develop on [**github.com/yingkitw/pdfrs**](https://github.com/yingkitw/pdfrs). CI
(`.github/workflows/ci.yml`, restored 2026-12-14) runs `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings` (default and `--features api`), and
the test matrix on every push and pull request — it is the canonical lint
backstop. Run the
full local gate before submitting changes:

```bash
cargo fmt --check
cargo test                                     # default features
cargo test --no-default-features
cargo build --lib --no-default-features --features wasm --target wasm32-unknown-unknown   # compile check
./scripts/build-wasm.sh   # wasm-pack (requires cdylib + rlib in Cargo.toml)
./scripts/refresh-readme-preview.sh   # after changing comprehensive.pdf
maturin develop --release && python -m pytest python/tests   # PyPI / PyO3 bindings
cargo doc --no-deps
cargo clippy --all-targets --all-features -- -D warnings
```

### Code Style

This project uses standard Rust formatting:

```bash
cargo fmt
```

### Linting

CI enforces `cargo clippy --all-targets -- -D warnings` and
`cargo clippy --all-targets --features api -- -D warnings`; `unsafe_code = "deny"`
in `Cargo.toml` enforces the no-unsafe rule at compile time on every build,
feature flag, and platform.

To catch the lint gates locally before each commit, enable the pre-commit hook
(a per-clone opt-in — git cannot ship auto-enabled hooks safely):

```bash
git config core.hooksPath .githooks
```

The hook mirrors the CI lint jobs exactly (fmt first, then both clippy
invocations, fast-fail), so a locally green commit is CI-green. Bypass a
single commit with `git commit --no-verify`; CI still catches it.

## Contributing Guidelines

### Types of Contributions

We welcome the following types of contributions:

1. **Bug Reports**: File issues for bugs you encounter
2. **Feature Requests**: Suggest new features
3. **Pull Requests**: Submit code improvements
4. **Documentation**: Improve documentation
5. **Tests**: Add or improve tests

### Submitting Changes

1. Ensure your code follows the project's style
2. Add tests for new functionality
3. Update documentation as needed
4. Ensure all tests pass
5. Commit your changes with descriptive messages
6. Push to your fork
7. Create a pull request

### Commit Message Format

Use conventional commit messages:

- `feat:` for new features
- `fix:` for bug fixes
- `docs:` for documentation changes
- `style:` for code style changes
- `refactor:` for code refactoring
- `test:` for adding tests
- `chore:` for maintenance tasks

Example:

```
feat: add PDF encryption support

- Implement password protection for PDFs
- Add user/owner permission controls
- Update CLI interface with encryption options
- Add tests for encryption functionality
```

### Code Review Process

1. All submissions require review
2. Maintainers may request changes
3. Address feedback promptly
4. Maintain a respectful, constructive tone

## Architecture

The project is organized into several modules (see [`ARCHITECTURE.md`](../ARCHITECTURE.md) for the full map):

- `pdf/`: PDF parsing, text extraction, structural validation, ToUnicode maps
- `pdf_generator/`: PDF creation from scratch (with accessibility + syntax highlighting submodules)
- `pdf_to_md/`: Structured PDF → Markdown reconstruction
- `markdown/`: Markdown parsing and conversion pipeline
- `elements/`: 27 structured `Element` variants produced by the Markdown parser
- `search/`: Full-text search with per-hit bounding boxes; shared content-stream helpers hub
- `redact/`: True content-stream redaction (`BlackBox` and `Strip` styles)
- `raster/`: Pure-Rust PDF → PNG rasterizer with inline PNG encoder
- `vector/`: Vector graphics + full SVG document rendering
- `image/`: JPEG/PNG/BMP image embedding
- `compression/`: Stream compression utilities (deflate)
- `optimization/`: Web/print/archive/ebook profiles
- `linearize/`, `incremental/`: Fast Web View + append-only updates
- `security/`: PDF permissions and spec-conformant encryption; PKCS#7/CMS signing helpers; certificate trust-chain evaluation (`trust`)
- `plugin/`: Parser/generator hooks (e.g. `CalloutPlugin`)

When adding features, consider which module they belong to or if a new module is needed.

## Testing

### Running Tests

```bash
# Run all tests
cargo test

# Run specific test
cargo test test_name

# Bounded formal proofs (formalmethods dev-dep)
cargo test --test proof_validation

# Run with output
cargo test -- --nocapture
```

### Adding Tests

1. Add unit tests inside each module under `#[cfg(test)] mod tests { ... }`
2. Add end-to-end tests under `tests/` (one file per capability area, e.g. `tests/capabilities_v2.rs`)
3. For parser/validation panic freedom on bounded garbage input, extend `tests/proof_validation.rs` (`formalmethods::proof`; keep domains within `domain_within_ci_limit`)
4. Test both success and failure cases
5. Use descriptive test names
6. Keep tests focused and isolated
7. Run `cargo test` (full suite) and `cargo test --doc` (doctests) before submitting

## Documentation

### Code Documentation

Add Rust doc comments to public functions:

```rust
/// Converts a PDF file to Markdown format
///
/// # Arguments
///
/// * `input_file` - Path to the input PDF file
/// * `output_file` - Path to the output Markdown file
///
/// # Returns
///
/// `Ok(())` if successful, `Err(e)` otherwise
pub fn pdf_to_markdown(input_file: &str, output_file: &str) -> Result<()> {
    // implementation
}
```

### User Documentation

Update relevant documentation files at the **project root**:

- `README.md` for user-facing features
- `CHANGELOG.md` for versioned release notes (Keep a Changelog format)
- `SPEC.md` for technical specifications (FR/NFR numbering)
- `TODO.md` for backlog / roadmap
- `ARCHITECTURE.md` for architectural decisions

Supplementary docs live under `docs/`.

## Performance Considerations

- Profile code changes with `cargo bench`
- Consider memory usage for large files
- Optimize for common use cases
- Document performance characteristics

## Security

- Follow secure coding practices
- Validate input data
- Handle errors gracefully
- Don't expose sensitive data in logs

## Release Process

Releases are versioned using semantic versioning:

1. **Major**: Breaking changes
2. **Minor**: New features (backward compatible)
3. **Patch**: Bug fixes (backward compatible)

## Getting Help

- Check existing issues before creating new ones
- Use the `discussions` tab for questions
- Join our community discussions

## License

By contributing, you agree that your contributions will be licensed under the
[Apache License 2.0](../LICENSE).
