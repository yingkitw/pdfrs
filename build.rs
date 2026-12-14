//! Compress the embedded hyphenation pattern files into OUT_DIR so the
//! release binary carries ~90 KiB of zlib data instead of ~360 KiB of text.
//! `src/hyphenate.rs` decompresses them once on first use.

use std::env;
use std::fs;
use std::io::Write;
use std::path::Path;

fn main() {
    let src_dir = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("src");
    let out_dir = Path::new(&env::var("OUT_DIR").unwrap()).to_path_buf();
    for name in ["hyph_en_us", "hyph_de", "hyph_fr", "hyph_es"] {
        let src = src_dir.join(format!("{name}.txt"));
        println!("cargo:rerun-if-changed={}", src.display());
        let data = fs::read(&src).expect("hyphenation pattern file must exist");
        let mut encoder = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
        encoder
            .write_all(&data)
            .expect("hyphenation pattern compression failed");
        let compressed = encoder.finish().expect("hyphenation pattern flush failed");
        fs::write(out_dir.join(format!("{name}.z")), compressed)
            .expect("failed to write compressed hyphenation blob");
    }
}
