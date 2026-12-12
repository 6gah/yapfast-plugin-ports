//! Shiki Codeblocks: colours code blocks by language.
//!
//! Re-implemented from the behaviour of Vencord's ShikiCodeblocks (GPL-3.0),
//! which runs the Shiki highlighter; no code of either is used. This is a small
//! tokenizer with a table per language: comments, strings, numbers, keywords,
//! types, function names, operators and punctuation, each a tone the theme
//! colours. The spans always spell the block exactly, as Yapfast requires.

use kit::{CodeBlockRequest, Colour, Host};
use yapfast_pdk::json::{Value, json};
use yapfast_pdk::prelude::*;

const MANIFEST: &str = include_str!("../yapfast-plugin.json");
/// The most spans an answer may carry.
const MOST_SPANS: usize = 512;

#[derive(Default)]
struct Shiki {
    host: Host,
}

/// What a language looks like, as far as colouring goes.
#[derive(Debug)]
pub struct Language {
    pub keywords: &'static [&'static str],
    pub types: &'static [&'static str],
    pub line_comments: &'static [&'static str],
    pub block_comment: Option<(&'static str, &'static str)>,
    pub quotes: &'static str,
    /// `$name` and `@name` are variables, as in shells, PHP and Perl.
    pub sigils: bool,
    /// Keys before a colon are names, as in JSON and YAML.
    pub keyed: bool,
    pub markup: bool,
}

const C_LIKE: Language = Language {
    keywords: &["if", "else", "for", "while", "do", "switch", "case", "default", "break", "continue", "return",
        "goto", "struct", "union", "enum", "typedef", "const", "static", "extern", "sizeof", "true", "false",
        "null", "new", "delete", "class", "public", "private", "protected", "virtual", "this", "namespace",
        "using", "template", "typename", "try", "catch", "throw", "import", "package", "void", "nullptr"],
    types: &["int", "char", "float", "double", "long", "short", "unsigned", "signed", "bool", "size_t", "auto"],
    line_comments: &["//"],
    block_comment: Some(("/*", "*/")),
    quotes: "\"'",
    sigils: false,
    keyed: false,
    markup: false,
};

/// The language a fence names, by the names people write.
pub fn language(name: &str) -> Option<&'static Language> {
    static RUST: Language = Language {
        keywords: &["as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern",
            "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref",
            "return", "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
            "where", "while", "macro_rules"],
        types: &["i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "f32",
            "f64", "bool", "char", "str", "String", "Vec", "Option", "Result", "Box", "Some", "None", "Ok", "Err"],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static JS: Language = Language {
        keywords: &["var", "let", "const", "function", "return", "if", "else", "for", "while", "do", "switch",
            "case", "default", "break", "continue", "new", "delete", "typeof", "instanceof", "in", "of", "class",
            "extends", "super", "this", "import", "export", "from", "as", "async", "await", "yield", "try",
            "catch", "finally", "throw", "true", "false", "null", "undefined", "void", "interface", "type",
            "enum", "implements", "public", "private", "protected", "readonly", "static", "declare", "keyof"],
        types: &["string", "number", "boolean", "any", "unknown", "never", "object", "Promise", "Array", "Map",
            "Set", "Record"],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'`",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static PYTHON: Language = Language {
        keywords: &["and", "as", "assert", "async", "await", "break", "class", "continue", "def", "del", "elif",
            "else", "except", "finally", "for", "from", "global", "if", "import", "in", "is", "lambda",
            "nonlocal", "not", "or", "pass", "raise", "return", "try", "while", "with", "yield", "True", "False",
            "None", "self", "match", "case"],
        types: &["int", "str", "float", "bool", "list", "dict", "set", "tuple", "bytes", "object"],
        line_comments: &["#"],
        block_comment: None,
        quotes: "\"'",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static GO: Language = Language {
        keywords: &["break", "case", "chan", "const", "continue", "default", "defer", "else", "fallthrough",
            "for", "func", "go", "goto", "if", "import", "interface", "map", "package", "range", "return",
            "select", "struct", "switch", "type", "var", "true", "false", "nil"],
        types: &["int", "int8", "int16", "int32", "int64", "uint", "uint8", "uint32", "uint64", "float32",
            "float64", "string", "bool", "byte", "rune", "error", "any"],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'`",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static SHELL: Language = Language {
        keywords: &["if", "then", "else", "elif", "fi", "for", "while", "until", "do", "done", "case", "esac",
            "in", "function", "return", "local", "export", "set", "unset", "echo", "exit", "source", "sudo"],
        types: &[],
        line_comments: &["#"],
        block_comment: None,
        quotes: "\"'",
        sigils: true,
        keyed: false,
        markup: false,
    };
    static LUA: Language = Language {
        keywords: &["and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
            "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while", "continue",
            "export", "type"],
        types: &["string", "number", "boolean", "table", "Instance", "Vector3", "CFrame"],
        line_comments: &["--"],
        block_comment: Some(("--[[", "]]")),
        quotes: "\"'`",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static SQL: Language = Language {
        keywords: &["select", "from", "where", "insert", "into", "values", "update", "set", "delete", "create",
            "table", "drop", "alter", "join", "left", "right", "inner", "outer", "on", "and", "or", "not",
            "null", "as", "order", "by", "group", "having", "limit", "distinct", "primary", "key", "index",
            "SELECT", "FROM", "WHERE", "INSERT", "INTO", "VALUES", "UPDATE", "SET", "DELETE", "CREATE",
            "TABLE", "JOIN", "ON", "AND", "OR", "NOT", "NULL", "AS", "ORDER", "BY", "GROUP", "LIMIT"],
        types: &["int", "integer", "text", "varchar", "boolean", "real", "INTEGER", "TEXT", "VARCHAR"],
        line_comments: &["--"],
        block_comment: Some(("/*", "*/")),
        quotes: "'\"",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static DATA: Language = Language {
        keywords: &["true", "false", "null", "yes", "no", "on", "off"],
        types: &[],
        line_comments: &["#"],
        block_comment: None,
        quotes: "\"'",
        sigils: false,
        keyed: true,
        markup: false,
    };
    static JSON: Language = Language {
        keywords: &["true", "false", "null"],
        types: &[],
        line_comments: &[],
        block_comment: None,
        quotes: "\"",
        sigils: false,
        keyed: true,
        markup: false,
    };
    static MARKUP: Language = Language {
        keywords: &[],
        types: &[],
        line_comments: &[],
        block_comment: Some(("<!--", "-->")),
        quotes: "\"'",
        sigils: false,
        keyed: false,
        markup: true,
    };
    static CSS: Language = Language {
        keywords: &["important", "inherit", "initial", "none", "auto", "flex", "grid", "block", "inline"],
        types: &[],
        line_comments: &[],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'",
        sigils: false,
        keyed: true,
        markup: false,
    };
    static PHP: Language = Language {
        keywords: &["function", "return", "if", "else", "elseif", "foreach", "for", "while", "echo", "class",
            "public", "private", "protected", "static", "new", "use", "namespace", "true", "false", "null",
            "array", "as", "fn", "match"],
        types: &["int", "string", "bool", "float", "array", "void", "mixed"],
        line_comments: &["//", "#"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'",
        sigils: true,
        keyed: false,
        markup: false,
    };
    static RUBY: Language = Language {
        keywords: &["def", "end", "if", "elsif", "else", "unless", "while", "until", "for", "in", "do",
            "return", "class", "module", "self", "nil", "true", "false", "and", "or", "not", "yield",
            "begin", "rescue", "ensure", "require", "puts", "attr_accessor"],
        types: &[],
        line_comments: &["#"],
        block_comment: None,
        quotes: "\"'",
        sigils: true,
        keyed: false,
        markup: false,
    };
    static KOTLIN_SWIFT: Language = Language {
        keywords: &["fun", "func", "val", "var", "let", "if", "else", "when", "switch", "case", "for", "while",
            "return", "class", "struct", "object", "interface", "protocol", "extension", "import", "package",
            "private", "public", "internal", "override", "true", "false", "null", "nil", "self", "this",
            "guard", "in", "is", "as", "init", "data", "sealed", "enum", "async", "await", "try", "catch"],
        types: &["Int", "String", "Boolean", "Bool", "Double", "Float", "Unit", "Any", "List", "Array"],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'",
        sigils: false,
        keyed: false,
        markup: false,
    };
    static CSHARP_JAVA: Language = Language {
        keywords: &["abstract", "as", "base", "break", "case", "catch", "class", "const", "continue", "default",
            "do", "else", "enum", "extends", "final", "finally", "for", "foreach", "if", "implements",
            "import", "in", "interface", "is", "namespace", "new", "null", "override", "package", "private",
            "protected", "public", "readonly", "return", "sealed", "static", "super", "switch", "this",
            "throw", "throws", "true", "false", "try", "using", "var", "virtual", "void", "while", "async",
            "await", "record"],
        types: &["int", "long", "short", "byte", "char", "float", "double", "boolean", "bool", "string",
            "String", "object", "Object", "List", "Map"],
        line_comments: &["//"],
        block_comment: Some(("/*", "*/")),
        quotes: "\"'",
        sigils: false,
        keyed: false,
        markup: false,
    };
    Some(match name.trim().to_lowercase().as_str() {
        "rust" | "rs" => &RUST,
        "js" | "javascript" | "jsx" | "ts" | "typescript" | "tsx" | "mjs" | "cjs" => &JS,
        "py" | "python" | "python3" => &PYTHON,
        "go" | "golang" => &GO,
        "sh" | "bash" | "zsh" | "shell" | "console" | "fish" | "ps1" | "powershell" => &SHELL,
        "lua" | "luau" => &LUA,
        "sql" | "sqlite" | "postgres" | "mysql" => &SQL,
        "yaml" | "yml" | "toml" | "ini" | "properties" => &DATA,
        "json" | "jsonc" | "json5" => &JSON,
        "html" | "xml" | "svg" | "vue" | "svelte" => &MARKUP,
        "css" | "scss" | "sass" | "less" => &CSS,
        "php" => &PHP,
        "rb" | "ruby" => &RUBY,
        "kotlin" | "kt" | "swift" => &KOTLIN_SWIFT,
        "java" | "cs" | "csharp" | "c#" | "dart" | "scala" => &CSHARP_JAVA,
        "c" | "h" | "cpp" | "c++" | "cc" | "hpp" | "cxx" | "objc" | "glsl" | "hlsl" | "zig" => &C_LIKE,
        _ => return None,
    })
}

/// What to colour, beyond what the language says.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub functions: bool,
    pub types: bool,
    pub operators: bool,
}

/// The block as `(tone, text)` spans that spell it exactly.
pub fn colour(text: &str, language: &Language, options: Options) -> Vec<(&'static str, String)> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<(&'static str, String)> = Vec::new();
    let push = |tone: &'static str, piece: String, out: &mut Vec<(&'static str, String)>| {
        if piece.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, text)) if *last == tone => text.push_str(&piece),
            _ => out.push((tone, piece)),
        }
    };
    let starts = |at: usize, pattern: &str| -> bool {
        let pattern: Vec<char> = pattern.chars().collect();
        chars.len() >= at + pattern.len() && chars[at..at + pattern.len()] == pattern[..]
    };
    let mut at = 0;
    let mut in_tag = false;
    while at < chars.len() {
        let c = chars[at];
        // Block comments, then line comments.
        if let Some((open, close)) = language.block_comment
            && starts(at, open)
        {
            let mut end = at + open.chars().count();
            while end < chars.len() && !starts(end, close) {
                end += 1;
            }
            end = (end + close.chars().count()).min(chars.len());
            push("comment", chars[at..end].iter().collect(), &mut out);
            at = end;
            continue;
        }
        if language.line_comments.iter().any(|open| starts(at, open)) {
            let mut end = at;
            while end < chars.len() && chars[end] != '\n' {
                end += 1;
            }
            push("comment", chars[at..end].iter().collect(), &mut out);
            at = end;
            continue;
        }
        if language.markup {
            if c == '<' {
                in_tag = true;
                let mut end = at + 1;
                if end < chars.len() && (chars[end] == '/' || chars[end] == '!' || chars[end] == '?') {
                    end += 1;
                }
                push("punctuation", chars[at..end].iter().collect(), &mut out);
                let name_end = (end..chars.len())
                    .find(|&i| !(chars[i].is_alphanumeric() || chars[i] == '-' || chars[i] == ':'))
                    .unwrap_or(chars.len());
                push("keyword", chars[end..name_end].iter().collect(), &mut out);
                at = name_end;
                continue;
            }
            if c == '>' && in_tag {
                in_tag = false;
                push("punctuation", ">".into(), &mut out);
                at += 1;
                continue;
            }
            if !in_tag {
                let end = (at..chars.len()).find(|&i| chars[i] == '<').unwrap_or(chars.len()).max(at + 1);
                push("plain", chars[at..end].iter().collect(), &mut out);
                at = end;
                continue;
            }
        }
        if language.quotes.contains(c) {
            let mut end = at + 1;
            while end < chars.len() && chars[end] != c {
                if chars[end] == '\\' {
                    end += 1;
                }
                if c != '`' && end < chars.len() && chars[end] == '\n' {
                    break;
                }
                end += 1;
            }
            end = (end + 1).min(chars.len());
            let piece: String = chars[at..end].iter().collect();
            let next = (end..chars.len()).find(|&i| !chars[i].is_whitespace()).map(|i| chars[i]);
            let tone = if (language.keyed || language.markup) && next == Some(':') || (language.markup && next == Some('=')) {
                "variable"
            } else {
                "string"
            };
            push(tone, piece, &mut out);
            at = end;
            continue;
        }
        if c.is_ascii_digit() || (c == '.' && at + 1 < chars.len() && chars[at + 1].is_ascii_digit()) {
            let mut end = at + 1;
            while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '.' || chars[end] == '_') {
                end += 1;
            }
            push("number", chars[at..end].iter().collect(), &mut out);
            at = end;
            continue;
        }
        if language.sigils && (c == '$' || c == '@') && at + 1 < chars.len()
            && (chars[at + 1].is_alphanumeric() || chars[at + 1] == '_' || chars[at + 1] == '{')
        {
            let mut end = at + 1;
            while end < chars.len() && (chars[end].is_alphanumeric() || "_{}".contains(chars[end])) {
                end += 1;
            }
            push("variable", chars[at..end].iter().collect(), &mut out);
            at = end;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut end = at + 1;
            while end < chars.len() && (chars[end].is_alphanumeric() || chars[end] == '_') {
                end += 1;
            }
            let word: String = chars[at..end].iter().collect();
            let next = (end..chars.len()).find(|&i| chars[i] != ' ').map(|i| chars[i]);
            let tone = if language.keywords.contains(&word.as_str()) {
                "keyword"
            } else if language.types.contains(&word.as_str()) {
                "type"
            } else if language.keyed && next == Some(':') {
                "variable"
            } else if language.markup && in_tag {
                "variable"
            } else if options.functions && (next == Some('(') || next == Some('!')) {
                "function"
            } else if options.types && word.chars().next().is_some_and(char::is_uppercase) && word.len() > 1 {
                "type"
            } else {
                "plain"
            };
            push(tone, word, &mut out);
            at = end;
            continue;
        }
        let tone = if !options.operators || c.is_whitespace() {
            "plain"
        } else if "+-*/%=<>!&|^~?:".contains(c) {
            "operator"
        } else if "(){}[];,.".contains(c) {
            "punctuation"
        } else {
            "plain"
        };
        push(tone, c.to_string(), &mut out);
        at += 1;
    }
    // At most 512 spans: the rest of the block stays plain.
    if out.len() > MOST_SPANS {
        let tail: String = out.drain(MOST_SPANS - 1..).map(|(_, text)| text).collect();
        out.push(("plain", tail));
    }
    out
}

impl Colour for Shiki {
    fn code_block(&mut self, request: CodeBlockRequest) -> Option<Value> {
        let named = request.language.as_deref().unwrap_or("").trim().to_lowercase();
        let skip = self.host.string("skip").to_lowercase();
        if !named.is_empty() && skip.split(',').any(|one| one.trim() == named) {
            return None;
        }
        let language = match language(&named) {
            Some(language) => language,
            None if named.is_empty() && self.host.boolean("guess") => &C_LIKE,
            None if !named.is_empty() && self.host.boolean("guess") => &C_LIKE,
            None => return None,
        };
        let options = Options {
            functions: self.host.boolean("functions"),
            types: self.host.boolean("types"),
            operators: self.host.boolean("operators"),
        };
        let spans = colour(&request.text, language, options);
        if spans.is_empty() || spans.iter().all(|(tone, _)| *tone == "plain") {
            return None;
        }
        // Types in another tone when the theme's type colour is too close to
        // its comments (Types look like, in the settings).
        let types_as = match self.host.string("types_as").as_str() {
            "function" => "function",
            "keyword" => "keyword",
            _ => "type",
        };
        Some(Value::Array(
            spans
                .into_iter()
                .map(|(tone, text)| json!({ "text": text, "tone": if tone == "type" { types_as } else { tone } }))
                .collect(),
        ))
    }
}

impl Plugin for Shiki {
    fn activate(&mut self, _ctx: &Context<'_>, _activation: Activation) -> Result<()> {
        self.host.load(MANIFEST);
        Ok(())
    }

    fn answered(&mut self, ctx: &Context<'_>) {
        self.host.absorb(ctx);
    }
}

yapfast_plugin!(Shiki);
kit::export!(code_block: Shiki);

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Options = Options { functions: true, types: true, operators: true };

    fn spelled(text: &str, name: &str) -> Vec<(&'static str, String)> {
        let spans = colour(text, language(name).unwrap(), ALL);
        assert_eq!(spans.iter().map(|(_, t)| t.as_str()).collect::<String>(), text, "spells the block");
        assert!(spans.iter().all(|(_, t)| !t.is_empty()));
        spans
    }

    fn tone_of(spans: &[(&'static str, String)], piece: &str) -> &'static str {
        spans.iter().find(|(_, t)| t.contains(piece)).map(|(tone, _)| *tone).unwrap_or("missing")
    }

    #[test]
    fn rust() {
        let spans = spelled("// hi\nfn main() { let x: u32 = 5; println!(\"{x}\"); }", "rust");
        assert_eq!(tone_of(&spans, "// hi"), "comment");
        assert_eq!(tone_of(&spans, "fn"), "keyword");
        assert_eq!(tone_of(&spans, "main"), "function");
        assert_eq!(tone_of(&spans, "u32"), "type");
        assert_eq!(tone_of(&spans, "5"), "number");
        assert_eq!(tone_of(&spans, "\"{x}\""), "string");
    }

    #[test]
    fn others_spell_exactly() {
        spelled("def f(x):\n    return 'a' # c", "py");
        spelled("const a = `t ${b}`; /* c */", "ts");
        spelled("{\"a\": [1, true, null]}", "json");
        spelled("<div class=\"x\">hi <!-- c --></div>", "html");
        spelled("echo \"$HOME\" # c", "bash");
        spelled("local x = 1 -- c\n--[[ b ]]", "lua");
        spelled("SELECT * FROM t WHERE a = 'b'; -- c", "sql");
        spelled("unterminated \"string", "c");
        spelled("ünïcödé = «»", "py");
    }

    #[test]
    fn json_keys_are_names() {
        let spans = spelled("{\"key\": \"value\"}", "json");
        assert_eq!(tone_of(&spans, "\"key\""), "variable");
        assert_eq!(tone_of(&spans, "\"value\""), "string");
    }

    #[test]
    fn long_blocks_stay_within_the_cap() {
        let text = "a + b; ".repeat(400);
        let spans = spelled(&text, "c");
        assert!(spans.len() <= MOST_SPANS);
    }
}
