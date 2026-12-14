//! Liang hyphenation with embedded TeX pattern sets (hyph-utf8).
//!
//! Implements Frank Liang's pattern algorithm as used by TeX: patterns
//! like `.ach4` assign odd/even inter-letter values; a break between
//! letters is allowed where the merged value is odd. Per-language
//! `\lefthyphenmin`/`\righthyphenmin` restrict how close a break may come
//! to the word's ends. The `\hyphenation` exception list overrides the
//! patterns wholesale for listed words.
//!
//! English (ushyphmax) patterns are ASCII-only: only ASCII-alphabetic
//! words are hyphenated. German/French/Spanish (hyph-utf8 de-1996, fr,
//! es) patterns cover their language's accented letters, so any
//! alphabetic word hyphenates; words containing digits or punctuation
//! are returned unbreakable for every language.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

/// Embedded pattern files, zlib-compressed by `build.rs` into OUT_DIR so
/// the binary carries ~90 KiB instead of ~360 KiB of pattern text.
/// Decompressed once into [`PATTERNS`] on first use. Each file has a
/// `[patterns]` section (Liang patterns) then an `[exceptions]` section
/// (hyphenated words like `as-so-ciate`).
static PATTERNS_EN_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hyph_en_us.z"));
static PATTERNS_DE_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hyph_de.z"));
static PATTERNS_FR_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hyph_fr.z"));
static PATTERNS_ES_Z: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/hyph_es.z"));

/// Decompressed pattern texts, indexed like [`HyphenationLang`]'s spec order
/// (en, de, fr, es). Lives for the whole process once initialized.
static PATTERNS: OnceLock<[String; 4]> = OnceLock::new();

fn patterns_text(idx: usize) -> &'static str {
    PATTERNS.get_or_init(|| {
        [PATTERNS_EN_Z, PATTERNS_DE_Z, PATTERNS_FR_Z, PATTERNS_ES_Z].map(|blob| {
            let mut out = Vec::new();
            flate2::read::ZlibDecoder::new(blob)
                .read_to_end(&mut out)
                .expect("embedded hyphenation blob is valid zlib");
            String::from_utf8(out).expect("hyphenation blob is UTF-8")
        })
    })[idx]
        .as_str()
}

/// TeX's `\hyphenpenalty`: demerit cost of breaking at a hyphen
/// (used by the typesetter's `Node::Hyphen` breakpoints).
pub const HYPHEN_PENALTY: f32 = 50.0;

/// A hyphenation pattern language.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HyphenationLang {
    /// American English (ushyphmax, `\lefthyphenmin` 2 / `\righthyphenmin` 3).
    En,
    /// German, reformed orthography (hyph-utf8 de-1996, 2 / 2).
    De,
    /// French (hyph-utf8 fr, 2 / 2).
    Fr,
    /// Spanish (hyph-utf8 es, 2 / 2).
    Es,
}

impl HyphenationLang {
    /// Resolve a BCP-47-ish tag (`en`, `en-US`, `de`, `fr`, `es`, ...) to a
    /// pattern language. Returns `None` for languages without embedded
    /// patterns — callers should disable hyphenation rather than apply the
    /// wrong patterns.
    pub fn from_bcp47(tag: &str) -> Option<Self> {
        let primary = tag.split(['-', '_']).next().unwrap_or(tag);
        match primary.to_ascii_lowercase().as_str() {
            "en" => Some(Self::En),
            "de" => Some(Self::De),
            "fr" => Some(Self::Fr),
            "es" => Some(Self::Es),
            _ => None,
        }
    }

    fn spec(self) -> LangSpec {
        let (txt, left, right) = match self {
            Self::En => (patterns_text(0), 2, 3),
            Self::De => (patterns_text(1), 2, 2),
            Self::Fr => (patterns_text(2), 2, 2),
            Self::Es => (patterns_text(3), 2, 2),
        };
        LangSpec {
            txt,
            left_min: left,
            right_min: right,
        }
    }
}

struct LangSpec {
    txt: &'static str,
    left_min: usize,
    right_min: usize,
}

/// Parsed pattern table: letters (including `.` boundary marks) ->
/// digit levels, `digits[k]` being the value between `letters[k-1]`
/// and `letters[k]` (`0` = unset, odd = break allowed).
struct Tables {
    patterns: HashMap<String, Vec<u8>>,
    /// Exception word (no hyphens, lowercase) -> break-before char indices.
    exceptions: HashMap<String, Vec<usize>>,
    left_min: usize,
    right_min: usize,
}

fn tables(lang: HyphenationLang) -> &'static Tables {
    static TABLES: OnceLock<HashMap<HyphenationLang, Tables>> = OnceLock::new();
    TABLES
        .get_or_init(|| {
            [
                HyphenationLang::En,
                HyphenationLang::De,
                HyphenationLang::Fr,
                HyphenationLang::Es,
            ]
            .map(|lang| {
                let spec = lang.spec();
                let mut section = 0;
                let mut patterns = HashMap::new();
                let mut exceptions = HashMap::new();
                for line in spec.txt.lines() {
                    let line = line.trim();
                    if line.is_empty() || line.starts_with('%') {
                        continue;
                    }
                    if line == "[patterns]" {
                        section = 1;
                        continue;
                    }
                    if line == "[exceptions]" {
                        section = 2;
                        continue;
                    }
                    match section {
                        1 => {
                            let (letters, digits) = parse_pattern(line);
                            patterns.insert(letters, digits);
                        }
                        2 => {
                            let word = line.replace('-', "");
                            let breaks: Vec<usize> = line
                                .char_indices()
                                .filter(|&(_, c)| c == '-')
                                .map(|(i, _)| {
                                    // char index in the de-hyphenated word
                                    line[..i].chars().filter(|&c| c != '-').count()
                                })
                                .collect();
                            exceptions.insert(word, breaks);
                        }
                        _ => {}
                    }
                }
                (
                    lang,
                    Tables {
                        patterns,
                        exceptions,
                        left_min: spec.left_min,
                        right_min: spec.right_min,
                    },
                )
            })
            .into_iter()
            .collect()
        })
        .get(&lang)
        .expect("all four languages are pre-populated")
}

/// Split a Liang pattern into letters (the map key) and inter-letter
/// digit levels (`letters.len() + 1` slots, `gaps[k]` sitting between
/// `letters[k-1]` and `letters[k]`, i.e. after `k` letters). Example:
/// `.ach4` -> letters `.ach`, gaps `[0, 0, 0, 0, 4]`; `4ab.` ->
/// letters `ab.`, gaps `[4, 0, 0, 0]`; `1ca` -> letters `ca`, gaps
/// `[1, 0, 0]`.
fn parse_pattern(pattern: &str) -> (String, Vec<u8>) {
    let mut letters = String::with_capacity(pattern.len());
    // gaps[k] is the value after `k` letters (0 = unset). Count letters
    // in CHARS, not bytes — German/French patterns contain multi-byte
    // letters (ä, é, ß) and the gap index is per-letter.
    let mut letter_count = 0usize;
    let mut gaps: Vec<u8> = vec![0];
    for ch in pattern.chars() {
        match ch {
            '0'..='9' => {
                gaps[letter_count] = ch as u8 - b'0';
            }
            _ => {
                letters.push(ch);
                letter_count += 1;
                gaps.push(0);
            }
        }
    }
    (letters, gaps)
}

/// Hyphenation points for `word` in `lang`: char indices where a line
/// break may replace the implicit letter join with a hyphen (`break
/// before word[i]`). Empty for words the language's patterns would not
/// hyphenate (too short, non-alphabetic, or exception-listed as
/// unbreakable).
pub fn hyphenation_points(word: &str, lang: HyphenationLang) -> Vec<usize> {
    let chars: Vec<char> = word.chars().collect();
    let tables = tables(lang);
    if chars.len() < tables.left_min + tables.right_min {
        return Vec::new();
    }
    let ascii_only = lang == HyphenationLang::En;
    if !chars.iter().all(|&c| {
        if ascii_only {
            c.is_ascii_alphabetic()
        } else {
            c.is_alphabetic()
        }
    }) {
        return Vec::new();
    }

    let lower: String = if lang == HyphenationLang::En {
        word.to_ascii_lowercase()
    } else {
        word.to_lowercase()
    };
    if let Some(breaks) = tables.exceptions.get(&lower) {
        return breaks
            .iter()
            .copied()
            .filter(|&i| i >= tables.left_min && chars.len() - i >= tables.right_min)
            .collect();
    }

    // Liang: wrap the lowercase word in boundary dots and merge the
    // digit levels of every matching pattern substring.
    let w: Vec<char> = std::iter::once('.')
        .chain(lower.chars())
        .chain(std::iter::once('.'))
        .collect();
    let mut levels = vec![0u8; w.len() + 1];
    for start in 0..w.len() {
        let mut key = String::new();
        for end in (start + 1)..=w.len() {
            key.push(w[end - 1]);
            if let Some(digits) = tables.patterns.get(&key) {
                for (offset, &value) in digits.iter().enumerate() {
                    if value > levels[start + offset] {
                        levels[start + offset] = value;
                    }
                }
            }
        }
    }

    // Odd levels between word letters are candidate breaks.
    let mut points = Vec::new();
    for (c, &level) in levels.iter().enumerate().skip(tables.left_min + 1) {
        // Position c in `w` sits between w[c-1] and w[c]; w[c] is
        // word[c-1] (offset by the leading dot).
        let word_index = c - 1;
        if word_index >= tables.left_min
            && word_index < chars.len()
            && chars.len() - word_index >= tables.right_min
            && level % 2 == 1
        {
            points.push(word_index);
        }
    }
    points
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_pattern_digits() {
        let (letters, gaps) = parse_pattern(".ach4");
        assert_eq!(letters, ".ach");
        assert_eq!(gaps, vec![0, 0, 0, 0, 4]);

        let (letters, gaps) = parse_pattern("4ab.");
        assert_eq!(letters, "ab.");
        assert_eq!(gaps, vec![4, 0, 0, 0]);

        let (letters, gaps) = parse_pattern("1ca");
        assert_eq!(letters, "ca");
        assert_eq!(gaps, vec![1, 0, 0]);

        let (letters, gaps) = parse_pattern("o2n");
        assert_eq!(letters, "on");
        assert_eq!(gaps, vec![0, 2, 0]);
    }

    #[test]
    fn classic_words_hyphenate_like_tex() {
        // Reference hyphenations from TeX with ushyphmax patterns.
        // hy-phen-ation, al-go-rithm, doc-u-men-ta-tion, jus-ti-fi-ca-tion.
        assert_eq!(
            hyphenation_points("hyphenation", HyphenationLang::En),
            vec![2, 6]
        );
        assert_eq!(
            hyphenation_points("algorithm", HyphenationLang::En),
            vec![2, 4]
        );
        assert_eq!(
            hyphenation_points("documentation", HyphenationLang::En),
            vec![3, 4, 7, 9]
        );
        assert_eq!(
            hyphenation_points("justification", HyphenationLang::En),
            vec![3, 5, 7, 9]
        );
        assert!(
            hyphenation_points("supercalifragilisticexpialidocious", HyphenationLang::En).len() > 3,
            "long nonsense word should hyphenate"
        );
    }

    #[test]
    fn exceptions_override_patterns() {
        // `ta-ble` and `reci-procity` are explicit exceptions; `present`
        // and `project` are exception-listed as NOT hyphenated.
        assert_eq!(hyphenation_points("table", HyphenationLang::En), vec![2]);
        assert_eq!(
            hyphenation_points("reciprocity", HyphenationLang::En),
            vec![4]
        );
        assert!(hyphenation_points("present", HyphenationLang::En).is_empty());
        assert!(hyphenation_points("project", HyphenationLang::En).is_empty());
    }

    #[test]
    fn short_words_are_never_hyphenated() {
        assert!(hyphenation_points("the", HyphenationLang::En).is_empty());
        assert!(hyphenation_points("table", HyphenationLang::En).len() == 1); // exception wins
        assert!(hyphenation_points("go", HyphenationLang::En).is_empty());
    }

    #[test]
    fn non_alphabetic_words_are_never_hyphenated() {
        assert!(hyphenation_points("x86", HyphenationLang::En).is_empty());
        assert!(hyphenation_points("don't", HyphenationLang::En).is_empty());
        assert!(hyphenation_points("über", HyphenationLang::En).is_empty());
        assert!(hyphenation_points("hy-phen", HyphenationLang::En).is_empty());
    }

    #[test]
    fn case_insensitive() {
        assert_eq!(
            hyphenation_points("Hyphenation", HyphenationLang::En),
            vec![2, 6]
        );
        assert_eq!(
            hyphenation_points("HYPHENATION", HyphenationLang::En),
            vec![2, 6]
        );
    }

    #[test]
    fn points_respect_minima() {
        // Every point must leave >= 2 letters before and >= 3 after.
        for word in ["justification", "documentation", "reciprocity"] {
            for &p in &hyphenation_points(word, HyphenationLang::En) {
                assert!(p >= 2, "break too early in {word} at {p}");
                assert!(
                    word.chars().count() - p >= 3,
                    "break too late in {word} at {p}"
                );
            }
        }
    }

    #[test]
    fn german_hyphenates_like_pyphen() {
        // Reference values from pyphen (hyph_de_DE, reformed orthography).
        assert_eq!(
            hyphenation_points("Aktiengesellschaft", HyphenationLang::De),
            vec![2, 4, 6, 8, 12]
        );
        assert_eq!(
            hyphenation_points("Bibliothek", HyphenationLang::De),
            vec![2, 6]
        );
        assert_eq!(
            hyphenation_points("Zusammensetzung", HyphenationLang::De),
            vec![2, 5, 8, 11]
        );
        // ß long compound.
        assert_eq!(
            hyphenation_points("Straßenverkehrsordnung", HyphenationLang::De),
            vec![4, 7, 10, 15, 18]
        );
    }

    #[test]
    fn french_hyphenates_like_pyphen() {
        // Reference values from pyphen (hyph_fr).
        assert_eq!(
            hyphenation_points("internationalisation", HyphenationLang::Fr),
            vec![2, 5, 7, 10, 12, 14, 16]
        );
        assert_eq!(
            hyphenation_points("constitutionnelle", HyphenationLang::Fr),
            vec![6, 8, 12]
        );
        assert_eq!(
            hyphenation_points("dactylographie", HyphenationLang::Fr),
            vec![3, 5, 7, 10]
        );
    }

    #[test]
    fn spanish_hyphenates_like_pyphen() {
        // Reference values from pyphen (hyph_es).
        assert_eq!(
            hyphenation_points("constitucion", HyphenationLang::Es),
            vec![4, 6, 8]
        );
        assert_eq!(
            hyphenation_points("internacionalizacion", HyphenationLang::Es),
            vec![2, 5, 7, 10, 12, 14, 16]
        );
        assert_eq!(
            hyphenation_points("electricidad", HyphenationLang::Es),
            vec![4, 7, 9]
        );
    }

    #[test]
    fn from_bcp47_resolves_primary_subtags() {
        assert_eq!(HyphenationLang::from_bcp47("en"), Some(HyphenationLang::En));
        assert_eq!(
            HyphenationLang::from_bcp47("en-US"),
            Some(HyphenationLang::En)
        );
        assert_eq!(HyphenationLang::from_bcp47("de"), Some(HyphenationLang::De));
        assert_eq!(HyphenationLang::from_bcp47("fr"), Some(HyphenationLang::Fr));
        assert_eq!(HyphenationLang::from_bcp47("es"), Some(HyphenationLang::Es));
        assert_eq!(HyphenationLang::from_bcp47("it"), None);
        assert_eq!(HyphenationLang::from_bcp47(""), None);
    }
}
