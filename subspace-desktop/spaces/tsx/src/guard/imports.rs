//! A draft's imports: every `import`, `export … from` and `require` names
//! nsh's own modules or a file inside the draft.

use std::iter::Peekable;
use std::str::Chars;

use super::refused_name;
use crate::drafts::RelPath;

/// Refuses any import, export or require of something other than nsh's
/// own modules or a file inside the draft, with comments left out first,
/// so a comment cannot hide a dynamic import's argument.
///
/// - `from` is followed by a module name as a string, or by a word (prose
///   or a name; no module expression starts with one).
/// - `require` is followed by `(` and a string.
/// - `import` is followed by a string, `(` and a string, `.meta`, or the
///   start of a static import (`{`, `*` or a name), whose `from` is checked.
///
/// A member such as `Array.from` is not a keyword.
pub(crate) fn check_imports(path: &RelPath, text: &str) -> Result<(), String> {
    let code = strip_comments(text);
    for (keyword, before, rest) in keywords_in(&code, &["from", "import", "require"]) {
        if !before.trim_end().ends_with('.') {
            check_keyword(path, keyword, rest.trim_start())?;
        }
    }
    Ok(())
}

/// Checks what follows one `keyword`: a module name as a string, a call
/// with a string, or a form that names no module here.
fn check_keyword(path: &RelPath, keyword: &str, after: &str) -> Result<(), String> {
    if let Some(specifier) = literal(after) {
        return check_specifier(path, specifier);
    }
    if let Some(call) = after.strip_prefix('(') {
        return match literal(call.trim_start()) {
            Some(specifier) if keyword != "from" => check_specifier(path, specifier),
            _ => Err(unchecked(path, keyword)),
        };
    }
    let starts_word = after.starts_with(|c: char| c.is_alphabetic() || c == '_' || c == '$');
    let allowed = match keyword {
        "from" => starts_word,
        "import" => starts_word || after.starts_with(['{', '*']) || after.starts_with(".meta"),
        _ => false,
    };
    if allowed {
        Ok(())
    } else {
        Err(unchecked(path, keyword))
    }
}

fn unchecked(path: &RelPath, keyword: &str) -> String {
    format!(
        "{path}: every `{keyword}` in a draft names its module as a string, such as {keyword}{} \"./src/view\", so the draft can be checked before it runs.",
        if keyword == "from" { " " } else { "(" }
    )
}

/// `text` with its `//` and `/* */` comments as spaces, keeping line
/// breaks. Strings and template literals are kept as they are.
pub(super) fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match (c, chars.peek()) {
            ('/', Some('/')) => skip_line_comment(&mut chars, &mut out),
            ('/', Some('*')) => skip_block_comment(&mut chars, &mut out),
            ('"' | '\'' | '`', _) => copy_string(c, &mut chars, &mut out),
            _ => out.push(c),
        }
    }
    out
}

/// Skips a `//` comment up to its line break, which it keeps.
fn skip_line_comment(chars: &mut Peekable<Chars<'_>>, out: &mut String) {
    for next in chars.by_ref() {
        if next == '\n' {
            out.push('\n');
            break;
        }
    }
}

/// Skips a `/* */` comment, leaving one space and its line breaks.
fn skip_block_comment(chars: &mut Peekable<Chars<'_>>, out: &mut String) {
    chars.next();
    out.push(' ');
    let mut star = false;
    for next in chars.by_ref() {
        if next == '\n' {
            out.push('\n');
        }
        if star && next == '/' {
            break;
        }
        star = next == '*';
    }
}

/// Copies a string or template literal that opens with `open`, up to and
/// including its closing quote, as it is.
fn copy_string(open: char, chars: &mut Peekable<Chars<'_>>, out: &mut String) {
    out.push(open);
    let mut escaped = false;
    for c in chars.by_ref() {
        out.push(c);
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            c if c == open => return,
            _ => {}
        }
    }
}

/// Each whole-word `keyword` in `text`, with the text before and after it.
fn keywords_in<'a>(
    text: &'a str,
    words: &'a [&'a str],
) -> impl Iterator<Item = (&'a str, &'a str, &'a str)> {
    keywords(text, words).map(move |(word, rest)| {
        let at = text.len() - rest.len() - word.len();
        (word, &text[..at], rest)
    })
}

/// Each whole-word `keyword` in `text`, with the text after it.
fn keywords<'a>(text: &'a str, words: &'a [&'a str]) -> impl Iterator<Item = (&'a str, &'a str)> {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    text.char_indices().filter_map(move |(at, _)| {
        let before = text[..at].chars().next_back();
        if before.is_some_and(ident) {
            return None;
        }
        words.iter().find_map(|word| {
            let rest = text[at..].strip_prefix(word)?;
            (!rest.starts_with(ident)).then_some((*word, rest))
        })
    })
}

/// The string literal `text` starts with, if any.
fn literal(text: &str) -> Option<&str> {
    let quote = text.chars().next().filter(|c| matches!(c, '"' | '\''))?;
    let body = &text[1..];
    body.find(quote).map(|end| &body[..end])
}

/// Whether `specifier`, imported from `from`, is nsh or a file in the
/// draft.
fn check_specifier(from: &RelPath, specifier: &str) -> Result<(), String> {
    let nsh = specifier == "nsh" || specifier.starts_with("nsh/");
    let relative = specifier.starts_with("./") || specifier.starts_with("../");
    if nsh || (relative && stays_inside(from, specifier)) {
        return Ok(());
    }
    Err(format!(
        "{from} imports \"{specifier}\". A draft imports only nsh's modules (nsh, nsh/...) and its own files (./ or ../ inside the draft)."
    ))
}

/// Whether the relative `specifier`, from the folder of `from`, names a
/// file inside the draft through no hidden, refused or odd part.
fn stays_inside(from: &RelPath, specifier: &str) -> bool {
    let components = from.components();
    let mut depth = components.len() - 1;
    for part in specifier.split('/') {
        match part {
            "." => {}
            ".." if depth == 0 => return false,
            ".." => depth -= 1,
            "" => return false,
            part if part.starts_with('.') || part.contains(['\\', ':']) => return false,
            part if refused_name(part).is_some() => return false,
            _ => depth += 1,
        }
    }
    true
}
