/// Pure-Rust syntax tokenizer and word-level diff highlighter (zero UI dependency).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Rust,
    JsTs,
    Python,
    Go,
    CFamily,
    TomlYaml,
    Json,
    Markdown,
    Shell,
    HtmlCss,
    Plain,
}

impl Lang {
    pub fn from_path(path: &str) -> Self {
        let ext = path.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
        match ext.as_str() {
            "rs" => Self::Rust,
            "js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" => Self::JsTs,
            "py" | "pyi" => Self::Python,
            "go" => Self::Go,
            "c" | "h" | "cc" | "cpp" | "hpp" | "cxx" | "cs" | "java" | "kt" | "swift" => {
                Self::CFamily
            }
            "toml" | "yaml" | "yml" | "ini" => Self::TomlYaml,
            "json" | "jsonc" => Self::Json,
            "md" | "markdown" => Self::Markdown,
            "sh" | "bash" | "zsh" | "ps1" => Self::Shell,
            "html" | "htm" | "css" | "scss" | "xml" | "svg" => Self::HtmlCss,
            _ => Self::Plain,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    StringLit,
    Comment,
    Number,
    TypeName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HighlightSpan {
    pub start: usize,
    pub end: usize,
    pub kind: TokenKind,
}

fn is_keyword(lang: Lang, word: &str) -> bool {
    match lang {
        Lang::Rust => matches!(
            word,
            "as" | "async"
                | "await"
                | "break"
                | "const"
                | "continue"
                | "crate"
                | "dyn"
                | "else"
                | "enum"
                | "extern"
                | "false"
                | "fn"
                | "for"
                | "if"
                | "impl"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "move"
                | "mut"
                | "pub"
                | "ref"
                | "return"
                | "self"
                | "Self"
                | "static"
                | "struct"
                | "super"
                | "trait"
                | "true"
                | "type"
                | "unsafe"
                | "use"
                | "where"
                | "while"
        ),
        Lang::JsTs => matches!(
            word,
            "async"
                | "await"
                | "break"
                | "case"
                | "catch"
                | "class"
                | "const"
                | "continue"
                | "default"
                | "delete"
                | "else"
                | "enum"
                | "export"
                | "extends"
                | "false"
                | "finally"
                | "for"
                | "from"
                | "function"
                | "if"
                | "implements"
                | "import"
                | "in"
                | "interface"
                | "let"
                | "new"
                | "null"
                | "of"
                | "return"
                | "static"
                | "switch"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "type"
                | "typeof"
                | "undefined"
                | "var"
                | "void"
                | "while"
        ),
        Lang::Python => matches!(
            word,
            "and"
                | "as"
                | "assert"
                | "async"
                | "await"
                | "break"
                | "class"
                | "continue"
                | "def"
                | "elif"
                | "else"
                | "except"
                | "False"
                | "finally"
                | "for"
                | "from"
                | "if"
                | "import"
                | "in"
                | "is"
                | "lambda"
                | "None"
                | "not"
                | "or"
                | "pass"
                | "raise"
                | "return"
                | "True"
                | "try"
                | "while"
                | "with"
                | "yield"
        ),
        Lang::Go => matches!(
            word,
            "break"
                | "case"
                | "chan"
                | "const"
                | "continue"
                | "default"
                | "defer"
                | "else"
                | "false"
                | "for"
                | "func"
                | "go"
                | "if"
                | "import"
                | "interface"
                | "map"
                | "nil"
                | "package"
                | "range"
                | "return"
                | "select"
                | "struct"
                | "switch"
                | "true"
                | "type"
                | "var"
        ),
        Lang::CFamily => matches!(
            word,
            "auto"
                | "bool"
                | "break"
                | "case"
                | "catch"
                | "char"
                | "class"
                | "const"
                | "continue"
                | "default"
                | "double"
                | "else"
                | "enum"
                | "false"
                | "float"
                | "for"
                | "if"
                | "int"
                | "long"
                | "namespace"
                | "new"
                | "null"
                | "nullptr"
                | "private"
                | "protected"
                | "public"
                | "return"
                | "short"
                | "static"
                | "struct"
                | "switch"
                | "template"
                | "this"
                | "throw"
                | "true"
                | "try"
                | "typedef"
                | "using"
                | "virtual"
                | "void"
                | "while"
        ),
        Lang::TomlYaml | Lang::Json => matches!(word, "true" | "false" | "null"),
        Lang::Shell => matches!(
            word,
            "if" | "then"
                | "else"
                | "elif"
                | "fi"
                | "for"
                | "in"
                | "do"
                | "done"
                | "while"
                | "case"
                | "esac"
                | "function"
                | "return"
                | "export"
                | "local"
                | "true"
                | "false"
        ),
        _ => false,
    }
}

fn push_span(out: &mut Vec<HighlightSpan>, start: usize, end: usize, kind: TokenKind) {
    if start >= end {
        return;
    }
    if let Some(last) = out.last_mut()
        && last.kind == kind
        && last.end == start
    {
        last.end = end;
        return;
    }
    out.push(HighlightSpan { start, end, kind });
}

/// Maximum line length (bytes) tokenized for syntax highlighting (`PERF-12`).
const MAX_TOKENIZE_LINE_BYTES: usize = 4_096;

/// Fast single-pass line tokenizer returning non-overlapping UTF-8 byte spans.
pub fn tokenize_line(line: &str, lang: Lang) -> Vec<HighlightSpan> {
    if lang == Lang::Plain || line.is_empty() || line.len() > MAX_TOKENIZE_LINE_BYTES {
        return vec![HighlightSpan {
            start: 0,
            end: line.len(),
            kind: TokenKind::Plain,
        }];
    }
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut out = Vec::with_capacity(8);

    // Markdown headings
    if lang == Lang::Markdown && line.trim_start().starts_with('#') {
        return vec![HighlightSpan {
            start: 0,
            end: len,
            kind: TokenKind::Keyword,
        }];
    }

    while i < len {
        let b = bytes[i];
        // Line comments
        let is_slash_comment = matches!(
            lang,
            Lang::Rust | Lang::JsTs | Lang::Go | Lang::CFamily | Lang::Json
        ) && b == b'/'
            && i + 1 < len
            && bytes[i + 1] == b'/';
        let is_hash_comment =
            matches!(lang, Lang::Python | Lang::TomlYaml | Lang::Shell) && b == b'#';
        if is_slash_comment || is_hash_comment {
            push_span(&mut out, i, len, TokenKind::Comment);
            break;
        }
        // Strings
        if b == b'"' || (b == b'\'' && !matches!(lang, Lang::Rust)) {
            let quote = b;
            let start = i;
            i += 1;
            while i < len {
                if bytes[i] == b'\\' && i + 1 < len {
                    i += 2;
                    continue;
                }
                i += 1;
                if bytes[i - 1] == quote {
                    break;
                }
            }
            push_span(&mut out, start, i, TokenKind::StringLit);
            continue;
        }
        // Numbers
        if b.is_ascii_digit() && (i == 0 || !bytes[i - 1].is_ascii_alphanumeric()) {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                i += 1;
            }
            push_span(&mut out, start, i, TokenKind::Number);
            continue;
        }
        // Identifiers / Keywords / Types
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &line[start..i];
            let kind = if is_keyword(lang, word) {
                TokenKind::Keyword
            } else if word.starts_with(|c: char| c.is_ascii_uppercase()) && word.len() > 1 {
                TokenKind::TypeName
            } else {
                TokenKind::Plain
            };
            push_span(&mut out, start, i, kind);
            continue;
        }
        // Advance one UTF-8 char
        let step = line[i..].chars().next().map(|c| c.len_utf8()).unwrap_or(1);
        push_span(&mut out, i, i + step, TokenKind::Plain);
        i += step;
    }
    out
}

/// Computes character-aligned byte ranges of the differing middle section between two lines
/// for crisp inline word-level diff highlighting.
pub type WordDiffRanges = (Option<(usize, usize)>, Option<(usize, usize)>);

pub fn word_diff_ranges(old_line: &str, new_line: &str) -> WordDiffRanges {
    let ob = old_line.as_bytes();
    let nb = new_line.as_bytes();
    let min_len = ob.len().min(nb.len());

    let mut prefix = 0;
    while prefix < min_len && ob[prefix] == nb[prefix] {
        prefix += 1;
    }
    while prefix > 0 && (!old_line.is_char_boundary(prefix) || !new_line.is_char_boundary(prefix)) {
        prefix -= 1;
    }

    let mut old_end = ob.len();
    let mut new_end = nb.len();
    while old_end > prefix && new_end > prefix && ob[old_end - 1] == nb[new_end - 1] {
        old_end -= 1;
        new_end -= 1;
    }
    while old_end < ob.len() && !old_line.is_char_boundary(old_end) {
        old_end += 1;
    }
    while new_end < nb.len() && !new_line.is_char_boundary(new_end) {
        new_end += 1;
    }

    // Avoid noisy full-line highlight when lines are completely unrelated.
    if prefix == 0 && old_end == ob.len() && new_end == nb.len() {
        return (None, None);
    }
    let old_r = (prefix < old_end).then_some((prefix, old_end));
    let new_r = (prefix < new_end).then_some((prefix, new_end));
    (old_r, new_r)
}

/// Splits a relative repo path into `(dim_folder_prefix, filename)`.
pub fn split_display_path(path: &str) -> (&str, &str) {
    match path.rsplit_once('/') {
        Some((dir, name)) => (dir, name),
        None => ("", path),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn highlights_rust_keywords_and_strings() {
        let spans = tokenize_line("pub fn hello() -> &'static str { \"world\" }", Lang::Rust);
        assert!(spans.iter().any(|s| s.kind == TokenKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == TokenKind::StringLit));
    }

    #[test]
    fn computes_word_diff_middle_range() {
        let (o, n) = word_diff_ranges("let count = 10;", "let count = 42;");
        assert_eq!(o, Some((12, 14)));
        assert_eq!(n, Some((12, 14)));
    }
}
