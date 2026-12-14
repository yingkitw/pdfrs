//! Lightweight syntax highlighting for code blocks.
//!
//! A small hand-rolled scanner (no syntect): per-line tokenization into
//! comments, strings, numbers, and keywords using per-language profiles.
//! Trade-off vs. syntect's Sublime-syntax engine: no cross-line state, so
//! block comments and multi-line strings only color correctly within a
//! single line, and highlighting is approximate. It covers the common
//! cases — comments, quoted strings, numbers, and language keywords —
//! which is what PDF code listings need.

use super::Color;

/// Palette chosen to read well on the default white page background.
/// (`Color::rgb` is not const, so these use struct literals.)
const COLOR_PLAIN: Color = Color {
    r: 0.15,
    g: 0.15,
    b: 0.15,
};
const COLOR_KEYWORD: Color = Color {
    r: 0.05,
    g: 0.05,
    b: 0.60,
};
const COLOR_STRING: Color = Color {
    r: 0.10,
    g: 0.45,
    b: 0.10,
};
const COLOR_COMMENT: Color = Color {
    r: 0.45,
    g: 0.45,
    b: 0.45,
};
const COLOR_NUMBER: Color = Color {
    r: 0.60,
    g: 0.25,
    b: 0.00,
};

/// How a language delimits comments and strings, plus its keyword set.
struct LangProfile {
    /// Line comment prefix (e.g. `//`, `#`, `--`), if any.
    line_comment: Option<&'static str>,
    /// Block comment delimiters (e.g. `/*` `*/`), if any.
    block_comment: Option<(&'static str, &'static str)>,
    /// `'` starts a string literal. Disabled for Rust, where `'a` lifetimes
    /// would be misread as unterminated strings.
    single_quote_strings: bool,
    /// `` ` `` starts a string literal (JS/TS template strings, Go raw strings).
    backtick_strings: bool,
    /// `"""` / `'''` act as string delimiters (Python docstrings).
    triple_quotes: bool,
    /// Keyword comparison ignores ASCII case (SQL is case-insensitive).
    keywords_ci: bool,
    keywords: &'static [&'static str],
}

const NO_KEYWORDS: &[&str] = &[];

const RUST: LangProfile = LangProfile {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: false,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "Self", "static", "struct", "super", "trait",
        "true", "type", "unsafe", "use", "where", "while",
    ],
};

const C_LIKE: LangProfile = LangProfile {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "auto",
        "bool",
        "break",
        "case",
        "catch",
        "char",
        "class",
        "const",
        "continue",
        "default",
        "delete",
        "do",
        "double",
        "else",
        "enum",
        "explicit",
        "export",
        "extern",
        "false",
        "final",
        "finally",
        "float",
        "for",
        "friend",
        "goto",
        "if",
        "implements",
        "import",
        "inline",
        "instanceof",
        "int",
        "interface",
        "long",
        "namespace",
        "new",
        "noexcept",
        "null",
        "nullptr",
        "operator",
        "override",
        "package",
        "private",
        "protected",
        "public",
        "register",
        "restrict",
        "return",
        "short",
        "signed",
        "sizeof",
        "static",
        "struct",
        "switch",
        "template",
        "this",
        "throw",
        "throws",
        "true",
        "try",
        "typedef",
        "typename",
        "union",
        "unsigned",
        "using",
        "virtual",
        "void",
        "volatile",
        "while",
    ],
};

const GO: LangProfile = LangProfile {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: false, // Go has no single-quoted strings (rune literals only)
    backtick_strings: true,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "break",
        "case",
        "chan",
        "const",
        "continue",
        "default",
        "defer",
        "else",
        "fallthrough",
        "false",
        "for",
        "func",
        "go",
        "goto",
        "if",
        "import",
        "interface",
        "map",
        "nil",
        "package",
        "range",
        "return",
        "select",
        "struct",
        "switch",
        "true",
        "type",
        "var",
    ],
};

const PYTHON: LangProfile = LangProfile {
    line_comment: Some("#"),
    block_comment: None,
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: true,
    keywords_ci: false,
    keywords: &[
        "and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del",
        "elif", "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is",
        "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with",
        "yield", "False", "None", "True", "self",
    ],
};

const RUBY: LangProfile = LangProfile {
    line_comment: Some("#"),
    block_comment: None,
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "alias", "and", "begin", "break", "case", "class", "def", "defined", "do", "else", "elsif",
        "end", "ensure", "false", "for", "if", "in", "module", "next", "nil", "not", "or", "redo",
        "rescue", "retry", "return", "self", "super", "then", "true", "undef", "unless", "until",
        "when", "while", "yield",
    ],
};

const PHP: LangProfile = LangProfile {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "abstract",
        "and",
        "array",
        "as",
        "break",
        "callable",
        "case",
        "catch",
        "class",
        "clone",
        "const",
        "continue",
        "declare",
        "default",
        "do",
        "echo",
        "else",
        "elseif",
        "empty",
        "enddeclare",
        "endfor",
        "endforeach",
        "endif",
        "endswitch",
        "endwhile",
        "eval",
        "exit",
        "extends",
        "false",
        "final",
        "finally",
        "fn",
        "for",
        "foreach",
        "function",
        "global",
        "goto",
        "if",
        "implements",
        "include",
        "include_once",
        "instanceof",
        "insteadof",
        "interface",
        "isset",
        "list",
        "match",
        "namespace",
        "new",
        "or",
        "print",
        "private",
        "protected",
        "public",
        "readonly",
        "require",
        "require_once",
        "return",
        "static",
        "switch",
        "throw",
        "trait",
        "true",
        "try",
        "unset",
        "use",
        "var",
        "while",
        "xor",
        "yield",
    ],
};

const SHELL: LangProfile = LangProfile {
    line_comment: Some("#"),
    block_comment: None,
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "case", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if", "in",
        "select", "then", "until", "while",
    ],
};

const HASH_COMMENT_ONLY: LangProfile = LangProfile {
    line_comment: Some("#"),
    block_comment: None,
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: NO_KEYWORDS,
};

const SQL: LangProfile = LangProfile {
    line_comment: Some("--"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: true,
    keywords: &[
        "add",
        "all",
        "alter",
        "and",
        "as",
        "asc",
        "begin",
        "between",
        "by",
        "case",
        "commit",
        "constraint",
        "create",
        "cross",
        "database",
        "delete",
        "desc",
        "distinct",
        "drop",
        "else",
        "end",
        "exists",
        "foreign",
        "from",
        "full",
        "group",
        "having",
        "in",
        "index",
        "inner",
        "insert",
        "into",
        "is",
        "join",
        "key",
        "left",
        "like",
        "limit",
        "not",
        "null",
        "offset",
        "on",
        "or",
        "order",
        "outer",
        "primary",
        "references",
        "right",
        "rollback",
        "select",
        "set",
        "table",
        "then",
        "union",
        "unique",
        "update",
        "values",
        "view",
        "when",
        "where",
    ],
};

const JS: LangProfile = LangProfile {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: true,
    backtick_strings: true,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "async",
        "await",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "default",
        "delete",
        "do",
        "else",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "function",
        "if",
        "import",
        "in",
        "instanceof",
        "let",
        "new",
        "null",
        "of",
        "return",
        "static",
        "super",
        "switch",
        "this",
        "throw",
        "true",
        "try",
        "typeof",
        "undefined",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ],
};

const TS: LangProfile = LangProfile {
    line_comment: Some("//"),
    block_comment: Some(("/*", "*/")),
    single_quote_strings: true,
    backtick_strings: true,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "abstract",
        "any",
        "async",
        "await",
        "boolean",
        "break",
        "case",
        "catch",
        "class",
        "const",
        "continue",
        "debugger",
        "declare",
        "default",
        "delete",
        "do",
        "else",
        "enum",
        "export",
        "extends",
        "false",
        "finally",
        "for",
        "from",
        "function",
        "get",
        "if",
        "implements",
        "import",
        "in",
        "infer",
        "instanceof",
        "interface",
        "is",
        "keyof",
        "let",
        "namespace",
        "never",
        "new",
        "null",
        "number",
        "of",
        "private",
        "protected",
        "public",
        "readonly",
        "require",
        "return",
        "set",
        "static",
        "string",
        "super",
        "switch",
        "symbol",
        "this",
        "throw",
        "true",
        "try",
        "type",
        "typeof",
        "undefined",
        "unknown",
        "var",
        "void",
        "while",
        "with",
        "yield",
    ],
};

const JSON: LangProfile = LangProfile {
    line_comment: None,
    block_comment: None,
    single_quote_strings: false,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &["false", "null", "true"],
};

const CSS: LangProfile = LangProfile {
    line_comment: None,
    block_comment: Some(("/*", "*/")),
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: &[
        "and",
        "charset",
        "font-face",
        "from",
        "import",
        "important",
        "in",
        "keyframes",
        "media",
        "not",
        "or",
        "supports",
        "to",
    ],
};

const MARKUP: LangProfile = LangProfile {
    line_comment: None,
    block_comment: Some(("<!--", "-->")),
    single_quote_strings: true,
    backtick_strings: false,
    triple_quotes: false,
    keywords_ci: false,
    keywords: NO_KEYWORDS,
};

fn profile_for(language: &str) -> Option<&'static LangProfile> {
    match language.to_lowercase().as_str() {
        "rust" | "rs" => Some(&RUST),
        "c" | "cpp" | "cxx" | "c++" | "objc" | "objective-c" | "c#" | "csharp" | "cs" | "java"
        | "kotlin" | "kt" | "scala" | "swift" | "dart" => Some(&C_LIKE),
        "go" | "golang" => Some(&GO),
        "python" | "py" => Some(&PYTHON),
        "ruby" | "rb" => Some(&RUBY),
        "php" => Some(&PHP),
        "shell" | "bash" | "sh" | "zsh" | "fish" | "powershell" | "ps1" => Some(&SHELL),
        "sql" => Some(&SQL),
        "javascript" | "js" | "jsx" | "mjs" | "cjs" | "node" => Some(&JS),
        "typescript" | "ts" | "tsx" => Some(&TS),
        "json" | "jsonc" | "json5" => Some(&JSON),
        "css" | "scss" | "less" => Some(&CSS),
        "html" | "htm" | "xml" | "svg" | "markdown" | "md" | "vue" | "svelte" => Some(&MARKUP),
        "yaml" | "yml" | "toml" | "ini" | "dockerfile" | "makefile" => Some(&HASH_COMMENT_ONLY),
        _ => None,
    }
}

fn is_word_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_word_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}

fn is_number_start(c: char) -> bool {
    c.is_ascii_digit()
}

fn is_number_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '.' || c == '_'
}

/// Does `chars` contain `pat` starting at char index `from`?
fn starts_with_at(chars: &[char], from: usize, pat: &str) -> bool {
    pat.chars()
        .enumerate()
        .all(|(k, p)| chars.get(from + k) == Some(&p))
}

/// Highlight a single code line. `language` is the fence info-string
/// (e.g. `rust`, `python`); unknown languages produce plain tokens.
pub(super) fn highlight_code(code: &str, language: &str) -> Vec<CodeToken> {
    if code.is_empty() {
        return Vec::new();
    }
    let Some(profile) = profile_for(language) else {
        return plain_tokens(code);
    };
    highlight_line(code, profile)
}

fn highlight_line(line: &str, profile: &LangProfile) -> Vec<CodeToken> {
    let chars: Vec<char> = line.chars().collect();
    let mut tokens: Vec<CodeToken> = Vec::new();
    let mut plain_start = 0usize; // char index where the current plain run began
    let mut i = 0usize;

    while i < chars.len() {
        // Line comment: everything from here to EOL is a comment.
        if let Some(prefix) = profile.line_comment
            && starts_with_at(&chars, i, prefix)
        {
            push_token(&mut tokens, &chars[plain_start..i], COLOR_PLAIN);
            push_token(&mut tokens, &chars[i..], COLOR_COMMENT);
            return tokens;
        }

        // Block comment: through the close delimiter or EOL.
        if let Some((open, close)) = profile.block_comment
            && starts_with_at(&chars, i, open)
        {
            push_token(&mut tokens, &chars[plain_start..i], COLOR_PLAIN);
            let body_start = i + open.chars().count();
            let end = find_subslice(&chars, body_start, close)
                .map(|e| e + close.chars().count())
                .unwrap_or(chars.len());
            push_token(&mut tokens, &chars[i..end], COLOR_COMMENT);
            i = end;
            plain_start = i;
            continue;
        }

        // Python triple-quoted string: to the closing delimiter or EOL.
        if profile.triple_quotes
            && (starts_with_at(&chars, i, "\"\"\"") || starts_with_at(&chars, i, "'''"))
        {
            push_token(&mut tokens, &chars[plain_start..i], COLOR_PLAIN);
            let delim: String = chars[i..i + 3].iter().collect();
            let end = find_subslice(&chars, i + 3, &delim)
                .map(|e| e + 3)
                .unwrap_or(chars.len());
            push_token(&mut tokens, &chars[i..end], COLOR_STRING);
            i = end;
            plain_start = i;
            continue;
        }

        // Quoted string.
        let quote = match chars[i] {
            '"' => Some('"'),
            '\'' if profile.single_quote_strings => Some('\''),
            '`' if profile.backtick_strings => Some('`'),
            _ => None,
        };
        if let Some(q) = quote {
            push_token(&mut tokens, &chars[plain_start..i], COLOR_PLAIN);
            let end = scan_quoted(&chars, i, q);
            push_token(&mut tokens, &chars[i..end], COLOR_STRING);
            i = end;
            plain_start = i;
            continue;
        }

        // Number.
        if is_number_start(chars[i]) {
            push_token(&mut tokens, &chars[plain_start..i], COLOR_PLAIN);
            let mut end = i + 1;
            while end < chars.len() && is_number_char(chars[end]) {
                end += 1;
            }
            push_token(&mut tokens, &chars[i..end], COLOR_NUMBER);
            i = end;
            plain_start = i;
            continue;
        }

        // Word: keyword gets its own color, otherwise it stays in the
        // plain run (plain_start is left untouched).
        if is_word_start(chars[i]) {
            let mut end = i + 1;
            while end < chars.len() && is_word_char(chars[end]) {
                end += 1;
            }
            let word: String = chars[i..end].iter().collect();
            let is_keyword = if profile.keywords_ci {
                profile
                    .keywords
                    .iter()
                    .any(|k| k.eq_ignore_ascii_case(word.as_str()))
            } else {
                profile.keywords.contains(&word.as_str())
            };
            if is_keyword {
                push_token(&mut tokens, &chars[plain_start..i], COLOR_PLAIN);
                push_token(&mut tokens, &chars[i..end], COLOR_KEYWORD);
                i = end;
                plain_start = i;
            } else {
                i = end;
            }
            continue;
        }

        i += 1;
    }
    push_token(&mut tokens, &chars[plain_start..], COLOR_PLAIN);
    tokens
}

/// Scan a quoted string starting at `start` (the quote char). Returns the
/// index just past the closing quote, or `chars.len()` if unterminated.
/// Backslash escapes the next char inside `"` and `'` strings; backtick
/// strings (JS/TS templates, Go raw) have no escapes.
fn scan_quoted(chars: &[char], start: usize, quote: char) -> usize {
    let mut i = start + 1;
    while i < chars.len() {
        match chars[i] {
            '\\' if quote != '`' => i += 2,
            c if c == quote => return i + 1,
            _ => i += 1,
        }
    }
    chars.len()
}

/// Find `needle` inside `chars` starting at char index `from`.
/// Returns the char index of the match start.
fn find_subslice(chars: &[char], from: usize, needle: &str) -> Option<usize> {
    let n: Vec<char> = needle.chars().collect();
    if n.is_empty() || chars.len() < from + n.len() {
        return None;
    }
    (from..=chars.len() - n.len()).find(|&i| chars[i..i + n.len()] == n[..])
}

fn push_token(tokens: &mut Vec<CodeToken>, chars: &[char], color: Color) {
    if chars.is_empty() {
        return;
    }
    let text: String = chars.iter().collect();
    // Merge with the previous token when colors match to keep output compact.
    if let Some(last) = tokens.last_mut()
        && last.color == color
    {
        last.text.push_str(&text);
        return;
    }
    tokens.push(CodeToken { text, color });
}

fn plain_tokens(code: &str) -> Vec<CodeToken> {
    vec![CodeToken {
        text: code.to_string(),
        color: COLOR_PLAIN,
    }]
}

/// Highlighted span for PDF code rendering.
#[derive(Debug, Clone)]
pub(super) struct CodeToken {
    pub(super) text: String,
    pub(super) color: Color,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rust_keywords_strings_comments_numbers() {
        // Callers pass one display line at a time.
        let tokens = highlight_code("fn main() { // hi", "rust");
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "fn" && t.color == COLOR_KEYWORD)
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.text.contains("// hi") && t.color == COLOR_COMMENT)
        );
        let tokens = highlight_code("    let x = \"hi\"; }", "rust");
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "let" && t.color == COLOR_KEYWORD)
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.text.contains("\"hi\"") && t.color == COLOR_STRING)
        );
    }

    #[test]
    fn rust_lifetimes_are_not_strings() {
        // `'a` must not be treated as an opening quote.
        let tokens = highlight_code("fn f<'a>(x: &'a str) -> &'a str { x }", "rust");
        assert!(!tokens.iter().any(|t| t.color == COLOR_STRING));
    }

    #[test]
    fn python_comments_strings_and_keywords() {
        let tokens = highlight_code("# comment", "python");
        assert!(
            tokens
                .iter()
                .any(|t| t.text.contains("# comment") && t.color == COLOR_COMMENT)
        );
        let tokens = highlight_code("x = 'it\\'s' + 42", "python");
        assert!(tokens.iter().any(|t| t.color == COLOR_STRING));
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "42" && t.color == COLOR_NUMBER)
        );
    }

    #[test]
    fn block_comment_runs_to_close_or_eol() {
        let tokens = highlight_code("a /* mid */ b", "rust");
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "/* mid */" && t.color == COLOR_COMMENT)
        );
        // Unterminated block comment colors to EOL.
        let tokens = highlight_code("a /* tail", "rust");
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "/* tail" && t.color == COLOR_COMMENT)
        );
    }

    #[test]
    fn sql_keywords_are_case_insensitive() {
        let tokens = highlight_code("SELECT * FROM t", "sql");
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "SELECT" && t.color == COLOR_KEYWORD)
        );
        assert!(
            tokens
                .iter()
                .any(|t| t.text == "FROM" && t.color == COLOR_KEYWORD)
        );
    }

    #[test]
    fn adjacent_same_color_tokens_merge() {
        let tokens = highlight_code("foo bar", "rust");
        // Two plain words with a space between them merge into one plain token.
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].text, "foo bar");
    }

    #[test]
    fn unknown_language_is_plain() {
        let tokens = highlight_code("fn main() {}", "cobol");
        assert_eq!(tokens.len(), 1);
        assert_eq!(tokens[0].color, COLOR_PLAIN);
    }

    #[test]
    fn empty_and_plain_fallback() {
        assert!(highlight_code("", "rust").is_empty());
        assert_eq!(highlight_code("plain", "").len(), 1);
    }

    #[test]
    fn reconstructed_text_is_lossless() {
        for (code, lang) in [
            ("let s = \"a // not comment\"; // real", "rust"),
            ("x = f(')', \"(\") # tail", "python"),
            ("SELECT '--' , col /* c */ FROM t", "sql"),
        ] {
            let tokens = highlight_code(code, lang);
            let joined: String = tokens.iter().map(|t| t.text.as_str()).collect();
            assert_eq!(joined, code, "lossless for {lang}: {code}");
        }
    }
}
