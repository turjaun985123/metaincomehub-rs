//! Admin-written broadcast formatting (user report 2026-12-09:
//! Telegram styles did not render — sends carried no parse mode).
//!
//! Admins write the constructs they know from Telegram chats:
//! `**bold**` (or `*bold*`), `_italic_`, `__underline__`, `~~strike~~`,
//! `||spoiler||`, `` `code` ``, ```` ```pre blocks``` ```` and
//! `[text](url)`. [`to_markdown_v2`] converts that into SAFE
//! MarkdownV2: the constructs become real entities and every other
//! MarkdownV2-reserved character in plain text is escaped, so a
//! message like "v1.0 — Active!" is never rejected for its
//! punctuation. [`to_html`] renders the same parse for the admin
//! preview, so what the admin sees is what Telegram delivers.
//!
//! The parser is deliberately small: constructs do not nest, and an
//! unclosed or whitespace-padded marker degrades to plain (escaped)
//! text instead of producing an entity Telegram would reject.

/// MarkdownV2 reserved characters that must be escaped in plain text.
const RESERVED: &[char] = &[
    '\\', '_', '*', '[', ']', '(', ')', '~', '`', '>', '#', '+', '-', '=', '|', '{', '}', '.', '!',
];

#[derive(Debug, PartialEq)]
enum Segment {
    Plain(String),
    Bold(String),
    Italic(String),
    Underline(String),
    Strike(String),
    Spoiler(String),
    Code(String),
    Pre(String),
    Link { text: String, url: String },
}

/// Try to read a delimited construct starting at `i` (the delimiter is
/// `delim` chars wide). Returns the inner text and the index just past
/// the closing delimiter. The inner text must be non-empty and may not
/// start or end with whitespace — Telegram rejects such entities, so
/// they degrade to plain text instead.
fn delimited(chars: &[char], i: usize, delim: &str) -> Option<(String, usize)> {
    let d: Vec<char> = delim.chars().collect();
    let start = i + d.len();
    if start >= chars.len() {
        return None;
    }
    let mut j = start;
    while j + d.len() <= chars.len() {
        if chars[j..j + d.len()] == d[..] {
            let inner: String = chars[start..j].iter().collect();
            if !inner.is_empty() && !inner.starts_with(char::is_whitespace) && !inner.ends_with(char::is_whitespace) {
                return Some((inner, j + d.len()));
            }
            return None;
        }
        j += 1;
    }
    None
}

fn parse(input: &str) -> Vec<Segment> {
    let chars: Vec<char> = input.chars().collect();
    let mut segments = Vec::new();
    let mut plain = String::new();
    let mut flush = |plain: &mut String, segments: &mut Vec<Segment>| {
        if !plain.is_empty() {
            segments.push(Segment::Plain(std::mem::take(plain)));
        }
    };

    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let matched: Option<(Segment, usize)> = if rest.starts_with("```") {
            delimited(&chars, i, "```").map(|(inner, next)| (Segment::Pre(inner), next))
        } else if chars[i] == '`' {
            delimited(&chars, i, "`").map(|(inner, next)| (Segment::Code(inner), next))
        } else if chars[i] == '[' {
            parse_link(&chars, i)
        } else if rest.starts_with("**") {
            delimited(&chars, i, "**").map(|(inner, next)| (Segment::Bold(inner), next))
        } else if rest.starts_with("__") {
            delimited(&chars, i, "__").map(|(inner, next)| (Segment::Underline(inner), next))
        } else if rest.starts_with("~~") {
            delimited(&chars, i, "~~").map(|(inner, next)| (Segment::Strike(inner), next))
        } else if rest.starts_with("||") {
            delimited(&chars, i, "||").map(|(inner, next)| (Segment::Spoiler(inner), next))
        } else if chars[i] == '*' {
            delimited(&chars, i, "*").map(|(inner, next)| (Segment::Bold(inner), next))
        } else if chars[i] == '_' {
            delimited(&chars, i, "_").map(|(inner, next)| (Segment::Italic(inner), next))
        } else {
            None
        };

        match matched {
            Some((segment, next)) => {
                flush(&mut plain, &mut segments);
                segments.push(segment);
                i = next;
            }
            None => {
                plain.push(chars[i]);
                i += 1;
            }
        }
    }
    flush(&mut plain, &mut segments);
    segments
}

/// `[text](url)` at position `i`.
fn parse_link(chars: &[char], i: usize) -> Option<(Segment, usize)> {
    let mut close = None;
    let mut j = i + 1;
    while j + 1 < chars.len() {
        if chars[j] == ']' && chars[j + 1] == '(' {
            close = Some(j);
            break;
        }
        j += 1;
    }
    let close = close?;
    let text: String = chars[i + 1..close].iter().collect();
    if text.is_empty() {
        return None;
    }
    let url_start = close + 2;
    let mut end = url_start;
    while end < chars.len() && chars[end] != ')' {
        end += 1;
    }
    if end >= chars.len() || end == url_start {
        return None;
    }
    let url: String = chars[url_start..end].iter().collect();
    Some((Segment::Link { text, url }, end + 1))
}

fn escape_md_plain(text: &str, out: &mut String) {
    for c in text.chars() {
        if RESERVED.contains(&c) {
            out.push('\\');
        }
        out.push(c);
    }
}

/// Inside code/pre entities only `\` and the backtick need escaping.
fn escape_md_code(text: &str, out: &mut String) {
    for c in text.chars() {
        if c == '\\' || c == '`' {
            out.push('\\');
        }
        out.push(c);
    }
}

/// Inside a link URL only `\` and `)` need escaping.
fn escape_md_url(text: &str, out: &mut String) {
    for c in text.chars() {
        if c == '\\' || c == ')' {
            out.push('\\');
        }
        out.push(c);
    }
}

/// Convert admin-written text into safe Telegram MarkdownV2.
pub fn to_markdown_v2(input: &str) -> String {
    let mut out = String::new();
    for segment in parse(input) {
        match &segment {
            Segment::Plain(text) => escape_md_plain(text, &mut out),
            Segment::Bold(text) => {
                out.push('*');
                escape_md_plain(text, &mut out);
                out.push('*');
            }
            Segment::Italic(text) => {
                out.push('_');
                escape_md_plain(text, &mut out);
                out.push('_');
            }
            Segment::Underline(text) => {
                out.push_str("__");
                escape_md_plain(text, &mut out);
                out.push_str("__");
            }
            Segment::Strike(text) => {
                out.push('~');
                escape_md_plain(text, &mut out);
                out.push('~');
            }
            Segment::Spoiler(text) => {
                out.push_str("||");
                escape_md_plain(text, &mut out);
                out.push_str("||");
            }
            Segment::Code(text) => {
                out.push('`');
                escape_md_code(text, &mut out);
                out.push('`');
            }
            Segment::Pre(text) => {
                out.push_str("```");
                escape_md_code(text, &mut out);
                out.push_str("```");
            }
            Segment::Link { text, url } => {
                out.push('[');
                escape_md_plain(text, &mut out);
                out.push_str("](");
                escape_md_url(url, &mut out);
                out.push(')');
            }
        }
    }
    out
}

fn escape_html(text: &str, out: &mut String) {
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
}

/// Render admin-written text as preview HTML (same parse as
/// [`to_markdown_v2`]); spoilers become a covered span.
pub fn to_html(input: &str) -> String {
    let mut out = String::new();
    for segment in parse(input) {
        match &segment {
            Segment::Plain(text) => escape_html(text, &mut out),
            Segment::Bold(text) => {
                out.push_str("<strong>");
                escape_html(text, &mut out);
                out.push_str("</strong>");
            }
            Segment::Italic(text) => {
                out.push_str("<em>");
                escape_html(text, &mut out);
                out.push_str("</em>");
            }
            Segment::Underline(text) => {
                out.push_str("<u>");
                escape_html(text, &mut out);
                out.push_str("</u>");
            }
            Segment::Strike(text) => {
                out.push_str("<s>");
                escape_html(text, &mut out);
                out.push_str("</s>");
            }
            Segment::Spoiler(text) => {
                out.push_str("<span class=\"tg-spoiler\">");
                escape_html(text, &mut out);
                out.push_str("</span>");
            }
            Segment::Code(text) => {
                out.push_str("<code>");
                escape_html(text, &mut out);
                out.push_str("</code>");
            }
            Segment::Pre(text) => {
                out.push_str("<pre>");
                escape_html(text, &mut out);
                out.push_str("</pre>");
            }
            Segment::Link { text, url } => {
                out.push_str("<a href=\"");
                escape_html(url, &mut out);
                out.push_str("\">");
                escape_html(text, &mut out);
                out.push_str("</a>");
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn converts_each_construct() {
        assert_eq!(to_markdown_v2("**bold**"), "*bold*");
        assert_eq!(to_markdown_v2("*bold*"), "*bold*");
        assert_eq!(to_markdown_v2("_italic_"), "_italic_");
        assert_eq!(to_markdown_v2("__under__"), "__under__");
        assert_eq!(to_markdown_v2("~~gone~~"), "~gone~");
        assert_eq!(to_markdown_v2("||secret||"), "||secret||");
        assert_eq!(to_markdown_v2("`a.b`"), "`a.b`");
        assert_eq!(to_markdown_v2("```x = 1```"), "```x = 1```");
        assert_eq!(
            to_markdown_v2("[Join](https://t.me/example)"),
            "[Join](https://t.me/example)"
        );
    }

    #[test]
    fn escapes_plain_reserved_characters() {
        assert_eq!(to_markdown_v2("v1.0 — Active"), "v1\\.0 — Active");
        assert_eq!(to_markdown_v2("Free & Instant"), "Free & Instant");
        assert_eq!(to_markdown_v2("100+50=150!"), "100\\+50\\=150\\!");
        assert_eq!(
            to_markdown_v2("(new) [offer] {today}"),
            "\\(new\\) \\[offer\\] \\{today\\}"
        );
        assert_eq!(to_markdown_v2("a ** b"), "a \\*\\* b");
    }

    #[test]
    fn user_sample_message_survives() {
        // The shape of the user's own broadcast: styled spans plus
        // plain punctuation that must not break the send.
        let sample = "🔹 **MIH Premium** v1.0 — Active\nFree & Instant — get *instant* access!\n||hidden price|| ~~old price~~ [Join now](https://t.me/example)";
        let converted = to_markdown_v2(sample);
        assert_eq!(
            converted,
            "🔹 *MIH Premium* v1\\.0 — Active\nFree & Instant — get *instant* access\\!\n||hidden price|| ~old price~ [Join now](https://t.me/example)"
        );
    }

    #[test]
    fn html_preview_renders_constructs() {
        assert_eq!(to_html("**Hello** world"), "<strong>Hello</strong> world");
        assert_eq!(to_html("||secret||"), "<span class=\"tg-spoiler\">secret</span>");
        assert_eq!(to_html("`x<y`"), "<code>x&lt;y</code>");
        assert_eq!(
            to_html("[Join](https://t.me/example)"),
            "<a href=\"https://t.me/example\">Join</a>"
        );
        assert!(!to_html("**bold** and _calm_").contains("**"));
    }
}
