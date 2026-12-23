//! Turns normal (logical order) Arabic into a string that an engine without
//! Arabic shaping or right-to-left support can draw from left to right.
//!
//! The reordering is a small subset of the Unicode Bidirectional Algorithm,
//! not a full implementation of UAX #9.

#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Wrap lines to at most this many characters (tags are not counted).
    pub wrap: Option<usize>,
    /// Remove short vowel marks (tashkeel).
    pub strip_tashkeel: bool,
}

/// First presentation form and number of forms, stored in the order
/// isolated, final, initial, medial.
fn letter(c: char) -> Option<(u32, u8)> {
    Some(match c {
        'ء' => (0xFE80, 1),
        'آ' => (0xFE81, 2),
        'أ' => (0xFE83, 2),
        'ؤ' => (0xFE85, 2),
        'إ' => (0xFE87, 2),
        'ئ' => (0xFE89, 4),
        'ا' => (0xFE8D, 2),
        'ب' => (0xFE8F, 4),
        'ة' => (0xFE93, 2),
        'ت' => (0xFE95, 4),
        'ث' => (0xFE99, 4),
        'ج' => (0xFE9D, 4),
        'ح' => (0xFEA1, 4),
        'خ' => (0xFEA5, 4),
        'د' => (0xFEA9, 2),
        'ذ' => (0xFEAB, 2),
        'ر' => (0xFEAD, 2),
        'ز' => (0xFEAF, 2),
        'س' => (0xFEB1, 4),
        'ش' => (0xFEB5, 4),
        'ص' => (0xFEB9, 4),
        'ض' => (0xFEBD, 4),
        'ط' => (0xFEC1, 4),
        'ظ' => (0xFEC5, 4),
        'ع' => (0xFEC9, 4),
        'غ' => (0xFECD, 4),
        'ف' => (0xFED1, 4),
        'ق' => (0xFED5, 4),
        'ك' => (0xFED9, 4),
        'ل' => (0xFEDD, 4),
        'م' => (0xFEE1, 4),
        'ن' => (0xFEE5, 4),
        'ه' => (0xFEE9, 4),
        'و' => (0xFEED, 2),
        'ى' => (0xFEEF, 2),
        'ي' => (0xFEF1, 4),
        'پ' => (0xFB56, 4),
        'چ' => (0xFB7A, 4),
        'ژ' => (0xFB8A, 2),
        'ڤ' => (0xFB6A, 4),
        'گ' => (0xFB92, 4),
        _ => return None,
    })
}

fn is_mark(c: char) -> bool {
    matches!(c, '\u{0610}'..='\u{061A}' | '\u{064B}'..='\u{065F}' | '\u{0670}')
}

/// Invisible joining and direction controls.
fn is_control(c: char) -> bool {
    matches!(
        c,
        '\u{200C}' | '\u{200D}' | '\u{200E}' | '\u{200F}' | '\u{061C}'
    )
}

fn is_digit(c: char) -> bool {
    matches!(c, '0'..='9' | '\u{0660}'..='\u{0669}' | '\u{06F0}'..='\u{06F9}')
}

fn is_rtl_letter(c: char) -> bool {
    matches!(c, '\u{0620}'..='\u{064A}' | '\u{0671}'..='\u{06D3}' | '\u{061B}' | '\u{061F}'
        | '\u{FB50}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Class {
    Rtl,
    Ltr,
    Number,
    Neutral,
}

#[derive(Debug)]
struct Glyph {
    /// The character, or `None` for a placeholder kept as one piece.
    ch: Option<char>,
    text: String,
    marks: String,
    /// Paired tags around this glyph, outermost first.
    tags: Vec<usize>,
    class: Class,
}

struct Tag {
    open: String,
    close: String,
}

enum Token {
    Char(char),
    Atom(String),
    /// A line break: a real newline or the two characters `\n`.
    Break(&'static str),
    Open(usize),
    Close,
}

/// Returns (is_closing, name) if `inner` looks like a rich-text tag.
fn tag_name(inner: &str) -> Option<(bool, String)> {
    let (closing, body) = match inner.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inner),
    };
    if !closing && body.starts_with('#') {
        return Some((false, "color".to_string()));
    }
    if !body.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return None;
    }
    let end = body
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .unwrap_or(body.len());
    let (name, rest) = body.split_at(end);
    let valid = rest.is_empty() || (!closing && rest.starts_with(['=', ' ', '/']));
    valid.then(|| (closing, name.to_ascii_lowercase()))
}

/// Length in bytes of a `{...}` or printf-style placeholder at the start of `s`.
fn placeholder_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.first() == Some(&b'{') {
        let end = s.find('}')?;
        let inner = &s[1..end];
        return (inner.is_ascii() && !inner.contains(['{', '\n'])).then_some(end + 1);
    }
    if b.first() != Some(&b'%') {
        return None;
    }
    if b.get(1) == Some(&b'%') {
        return Some(2);
    }
    let mut i = 1;
    while b
        .get(i)
        .is_some_and(|c| c.is_ascii_digit() || b"$-+#.".contains(c))
    {
        i += 1;
    }
    let conversion = b.get(i).is_some_and(|c| b"sdiufxXc@".contains(c));
    let word_follows = b.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic());
    (conversion && !word_follows).then_some(i + 1)
}

fn tokenize(input: &str) -> (Vec<Token>, Vec<Tag>) {
    // Find tags first, so that only matched pairs are treated as styling.
    let mut found: Vec<(usize, usize, bool, String)> = Vec::new();
    for (start, _) in input.match_indices('<') {
        let rest = &input[start + 1..];
        let Some(len) = rest.find(['<', '>', '\n']) else {
            continue;
        };
        if rest.as_bytes()[len] != b'>' {
            continue;
        }
        if let Some((closing, name)) = tag_name(&rest[..len]) {
            found.push((start, start + len + 2, closing, name));
        }
    }

    let mut tags = Vec::new();
    // For each found tag: Some(Some(id)) opens a pair, Some(None) closes one.
    let mut role: Vec<Option<Option<usize>>> = vec![None; found.len()];
    let mut stack: Vec<usize> = Vec::new();
    for (i, (start, end, closing, name)) in found.iter().enumerate() {
        if !closing {
            stack.push(i);
        } else if let Some(pos) = stack.iter().rposition(|&o| found[o].3 == *name) {
            let o = stack[pos];
            stack.truncate(pos);
            role[o] = Some(Some(tags.len()));
            role[i] = Some(None);
            tags.push(Tag {
                open: input[found[o].0..found[o].1].to_string(),
                close: input[*start..*end].to_string(),
            });
        }
    }

    let mut tokens = Vec::new();
    let mut at = 0;
    let mut next_tag = 0;
    while at < input.len() {
        while next_tag < found.len() && found[next_tag].0 < at {
            next_tag += 1;
        }
        let rest = &input[at..];
        if next_tag < found.len() && found[next_tag].0 == at {
            let end = found[next_tag].1;
            tokens.push(match role[next_tag] {
                Some(Some(id)) => Token::Open(id),
                Some(None) => Token::Close,
                None => Token::Atom(input[at..end].to_string()),
            });
            at = end;
        } else if rest.starts_with("\\n") {
            tokens.push(Token::Break("\\n"));
            at += 2;
        } else if let Some(len) = placeholder_len(rest) {
            tokens.push(Token::Atom(rest[..len].to_string()));
            at += len;
        } else {
            let c = rest.chars().next().expect("not at end");
            tokens.push(if c == '\n' {
                Token::Break("\n")
            } else {
                Token::Char(c)
            });
            at += c.len_utf8();
        }
    }
    (tokens, tags)
}

fn joins_previous(g: &Glyph) -> bool {
    g.ch.is_some_and(|c| c == 'ـ' || c == '\u{200D}' || letter(c).is_some_and(|l| l.1 >= 2))
}

fn joins_next(g: &Glyph) -> bool {
    g.ch.is_some_and(|c| c == 'ـ' || c == '\u{200D}' || letter(c).is_some_and(|l| l.1 == 4))
}

/// Replaces Arabic letters with their contextual presentation forms.
fn shape(glyphs: &mut Vec<Glyph>) {
    let links: Vec<bool> = glyphs
        .windows(2)
        .map(|w| joins_next(&w[0]) && joins_previous(&w[1]))
        .collect();
    let mut out = Vec::with_capacity(glyphs.len());
    let mut iter = std::mem::take(glyphs).into_iter().enumerate().peekable();
    while let Some((i, mut g)) = iter.next() {
        let before = i > 0 && links[i - 1];
        let after = links.get(i).copied().unwrap_or(false);
        let ligature = match (g.ch, iter.peek().and_then(|(_, n)| n.ch)) {
            (Some('ل'), Some('آ')) => Some(0xFEF5),
            (Some('ل'), Some('أ')) => Some(0xFEF7),
            (Some('ل'), Some('إ')) => Some(0xFEF9),
            (Some('ل'), Some('ا')) => Some(0xFEFB),
            _ => None,
        };
        let code = if let Some(base) = ligature {
            let (_, alef) = iter.next().expect("peeked");
            g.marks.push_str(&alef.marks);
            Some(base + u32::from(before))
        } else {
            g.ch.and_then(letter).map(|(base, forms)| {
                base + match (forms, before, after) {
                    (4, true, true) => 3,
                    (4, false, true) => 2,
                    (2 | 4, true, false) => 1,
                    _ => 0,
                }
            })
        };
        if let Some(c) = code.and_then(char::from_u32) {
            g.text = c.to_string();
        } else if g.ch.is_some_and(is_control) {
            g.text.clear();
        }
        out.push(g);
    }
    *glyphs = out;
}

fn mirror(c: char) -> Option<char> {
    const PAIRS: [(char, char); 5] = [('(', ')'), ('[', ']'), ('{', '}'), ('<', '>'), ('«', '»')];
    PAIRS.iter().find_map(|&(a, b)| {
        if c == a {
            Some(b)
        } else if c == b {
            Some(a)
        } else {
            None
        }
    })
}

/// Decides for every glyph whether it reads right-to-left or left-to-right.
fn resolve_directions(glyphs: &mut [Glyph]) {
    let n = glyphs.len();

    // Signs, percent marks and separators that belong to a number.
    for i in 0..n {
        let Some(c) = glyphs[i].ch else { continue };
        let digit_before = i > 0 && glyphs[i - 1].ch.is_some_and(is_digit);
        let digit_after = i + 1 < n && glyphs[i + 1].ch.is_some_and(is_digit);
        let part_of_number = match c {
            '+' | '-' | '−' => {
                digit_after && (i == 0 || matches!(glyphs[i - 1].ch, Some(' ' | '(' | '[')))
            }
            '%' | '٪' => digit_before,
            '.' | ',' | ':' | '/' | '٫' | '٬' => {
                // Both sides must be the same kind of digit.
                let arabic_indic = |g: &Glyph| matches!(g.ch, Some('\u{0660}'..='\u{0669}'));
                digit_before
                    && digit_after
                    && arabic_indic(&glyphs[i - 1]) == arabic_indic(&glyphs[i + 1])
            }
            _ => false,
        };
        if part_of_number {
            glyphs[i].class = Class::Number;
        }
    }

    // A number that follows left-to-right text is part of it ("Dark Souls 3").
    let mut last_strong = Class::Rtl;
    for g in glyphs.iter_mut() {
        match g.class {
            Class::Ltr | Class::Rtl => last_strong = g.class,
            // Arabic-Indic digits keep their own direction.
            Class::Number
                if last_strong == Class::Ltr && !matches!(g.ch, Some('\u{0660}'..='\u{0669}')) =>
            {
                g.class = Class::Ltr
            }
            _ => {}
        }
    }

    // Brackets around left-to-right text stay with that text.
    let mut stack: Vec<usize> = Vec::new();
    for i in 0..n {
        match glyphs[i].ch {
            Some('(' | '[') => stack.push(i),
            Some(c @ (')' | ']')) => {
                let open = if c == ')' { '(' } else { '[' };
                let Some(pos) = stack.iter().rposition(|&o| glyphs[o].ch == Some(open)) else {
                    continue;
                };
                let o = stack[pos];
                stack.truncate(pos);
                let inside = &glyphs[o + 1..i];
                let has_rtl = inside
                    .iter()
                    .any(|g| matches!(g.class, Class::Rtl | Class::Number));
                let has_ltr = inside.iter().any(|g| g.class == Class::Ltr);
                let after_ltr = glyphs[..o]
                    .iter()
                    .rev()
                    .find(|g| g.class != Class::Neutral)
                    .is_some_and(|g| g.class == Class::Ltr);
                // With nothing directional inside, the brackets stay neutral.
                if has_rtl || has_ltr {
                    let class = if !has_rtl && after_ltr {
                        Class::Ltr
                    } else {
                        Class::Rtl
                    };
                    glyphs[o].class = class;
                    glyphs[i].class = class;
                }
            }
            _ => {}
        }
    }

    // Other neutrals are left-to-right only when both neighbours are. A number
    // on its own counts as right-to-left here, so "3-5" reads from the right.
    let mut i = 0;
    while i < n {
        if glyphs[i].class != Class::Neutral {
            i += 1;
            continue;
        }
        let end = (i..n)
            .find(|&j| glyphs[j].class != Class::Neutral)
            .unwrap_or(n);
        let resolved = if i > 0
            && end < n
            && glyphs[i - 1].class == Class::Ltr
            && glyphs[end].class == Class::Ltr
        {
            Class::Ltr
        } else {
            Class::Rtl
        };
        glyphs[i..end].iter_mut().for_each(|g| g.class = resolved);
        i = end;
    }
}

/// Puts one line of a right-to-left paragraph into left-to-right drawing order.
fn visual_order(line: &[Glyph]) -> Vec<(&Glyph, bool)> {
    let mut out = Vec::with_capacity(line.len());
    let mut end = line.len();
    while end > 0 {
        let rtl = line[end - 1].class == Class::Rtl;
        let start = line[..end]
            .iter()
            .rposition(|g| (g.class == Class::Rtl) != rtl)
            .map_or(0, |p| p + 1);
        if rtl {
            out.extend(line[start..end].iter().rev().map(|g| (g, true)));
        } else {
            out.extend(line[start..end].iter().map(|g| (g, false)));
        }
        end = start;
    }
    out
}

/// Writes glyphs, reopening tags so every pair still opens before it closes.
fn emit<'a>(glyphs: impl IntoIterator<Item = (&'a Glyph, bool)>, tags: &[Tag], out: &mut String) {
    let mut open: Vec<usize> = Vec::new();
    for (g, rtl) in glyphs {
        let keep = open.iter().zip(&g.tags).take_while(|(a, b)| a == b).count();
        while open.len() > keep {
            out.push_str(&tags[open.pop().expect("non-empty")].close);
        }
        for &t in &g.tags[keep..] {
            out.push_str(&tags[t].open);
            open.push(t);
        }
        match g.ch.and_then(mirror) {
            Some(m) if rtl => out.push(m),
            _ => out.push_str(&g.text),
        }
        out.push_str(&g.marks);
    }
    while let Some(t) = open.pop() {
        out.push_str(&tags[t].close);
    }
}

/// Splits at spaces so that each line holds at most `width` characters.
fn wrap(mut glyphs: Vec<Glyph>, width: usize) -> Vec<Vec<Glyph>> {
    let mut lines = Vec::new();
    loop {
        let mut used = 0;
        let mut last_space = None;
        let mut cut = None;
        for (i, g) in glyphs.iter().enumerate() {
            used += g.text.chars().count();
            if g.ch == Some(' ') {
                if used > width + 1 {
                    cut = last_space.or(Some(i));
                    break;
                }
                last_space = Some(i);
            } else if used > width && last_space.is_some() {
                cut = last_space;
                break;
            }
        }
        let Some(cut) = cut else { break };
        let rest = glyphs.split_off(cut + 1);
        glyphs.pop(); // the space we broke at
        lines.push(glyphs);
        glyphs = rest;
    }
    if !glyphs.is_empty() || lines.is_empty() {
        lines.push(glyphs);
    }
    lines
}

fn process_paragraph(mut glyphs: Vec<Glyph>, tags: &[Tag], options: &Options, out: &mut String) {
    if !glyphs.iter().any(|g| g.class == Class::Rtl) {
        emit(glyphs.iter().map(|g| (g, false)), tags, out);
        return;
    }
    shape(&mut glyphs);
    resolve_directions(&mut glyphs);
    let lines = match options.wrap {
        Some(width) if width > 0 => wrap(glyphs, width),
        _ => vec![glyphs],
    };
    for (i, line) in lines.iter().enumerate() {
        if i > 0 {
            out.push_str("\\n");
        }
        emit(visual_order(line), tags, out);
    }
}

/// Converts one string. Text without any Arabic is returned unchanged.
pub fn fix(input: &str, options: &Options) -> String {
    if !input.chars().any(is_rtl_letter) {
        return input.to_string();
    }
    let (tokens, tags) = tokenize(input);
    let mut out = String::new();
    let mut paragraph: Vec<Glyph> = Vec::new();
    let mut active: Vec<usize> = Vec::new();
    for token in tokens {
        let (ch, text, class) = match token {
            Token::Open(id) => {
                active.push(id);
                continue;
            }
            Token::Close => {
                active.pop();
                continue;
            }
            Token::Break(br) => {
                process_paragraph(std::mem::take(&mut paragraph), &tags, options, &mut out);
                out.push_str(br);
                continue;
            }
            Token::Atom(s) => (None, s, Class::Ltr),
            Token::Char(c) if is_mark(c) => {
                if !options.strip_tashkeel {
                    match paragraph.last_mut() {
                        Some(g) => g.marks.push(c),
                        None => out.push(c),
                    }
                }
                continue;
            }
            Token::Char(c) => {
                let class = if is_digit(c) {
                    Class::Number
                } else if is_rtl_letter(c) {
                    Class::Rtl
                } else if c.is_alphabetic() {
                    Class::Ltr
                } else {
                    Class::Neutral
                };
                (Some(c), c.to_string(), class)
            }
        };
        paragraph.push(Glyph {
            ch,
            text,
            marks: String::new(),
            tags: active.clone(),
            class,
        });
    }
    process_paragraph(paragraph, &tags, options, &mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(s: &str) -> String {
        fix(s, &Options::default())
    }

    #[test]
    fn shapes_and_reverses_a_word() {
        assert_eq!(plain("مرحبا"), "\u{FE8E}\u{FE92}\u{FEA3}\u{FEAE}\u{FEE3}");
    }

    #[test]
    fn joins_lam_alef() {
        assert_eq!(plain("سلام"), "\u{FEE1}\u{FEFC}\u{FEB3}");
        assert_eq!(plain("لا"), "\u{FEFB}");
    }

    #[test]
    fn leaves_english_untouched() {
        assert_eq!(plain("<b>New Game</b> {0}"), "<b>New Game</b> {0}");
    }

    #[test]
    fn keeps_numbers_in_order() {
        for n in ["25", "-5", "+10", "50%", "3/10", "1,000", "٢٥"] {
            assert!(plain(&format!("القيمة {n} الآن")).contains(n), "{n}");
        }
    }

    #[test]
    fn orders_separate_numbers_from_the_right() {
        assert!(plain("من 3-5 دقائق").contains("5-3"));
        assert!(plain("لديك 5 HP").contains("HP 5"));
        assert!(plain("لعبة Dark Souls 3").contains("Dark Souls 3"));
        assert!(plain("لعبة PS5 (2020)").contains("PS5 (2020)"));
    }

    #[test]
    fn keeps_placeholders_whole() {
        for p in ["{name}", "{0:N2}", "%s", "%1$d", "%.2f", "<sprite=3>"] {
            assert!(plain(&format!("أهلا {p} هنا")).contains(p), "{p}");
        }
    }

    #[test]
    fn tags_still_open_before_they_close() {
        let out = plain("اضغط <color=red>هنا</color> الآن");
        let inside = plain("هنا");
        assert!(
            out.contains(&format!("<color=red>{inside}</color>")),
            "{out}"
        );
    }

    #[test]
    fn nested_tags_survive_reordering() {
        let out = plain("<b><i>نعم</i> لا</b>");
        let (yes, no) = (plain("نعم"), plain("لا"));
        assert_eq!(out, format!("<b>{no} <i>{yes}</i></b>"));
    }

    #[test]
    fn mirrors_brackets_around_arabic() {
        assert_eq!(plain("(لا)"), "(\u{FEFB})");
    }

    #[test]
    fn keeps_english_phrases_together() {
        let out = plain("لعبة Dark Souls (Remastered) جديدة");
        assert!(out.contains("Dark Souls (Remastered)"), "{out}");
    }

    #[test]
    fn keeps_line_breaks_in_place() {
        assert_eq!(plain("لا\\nلا"), "\u{FEFB}\\n\u{FEFB}");
        assert_eq!(plain("لا\nOK"), "\u{FEFB}\nOK");
    }

    #[test]
    fn wraps_before_reordering() {
        let options = Options {
            wrap: Some(5),
            ..Options::default()
        };
        let expected = format!("{}\\n{}", plain("مرحبا"), plain("بكم"));
        assert_eq!(fix("مرحبا بكم", &options), expected);
    }

    #[test]
    fn marks_follow_their_letter_or_are_removed() {
        assert_eq!(plain("بَ"), "\u{FE8F}\u{064E}");
        let options = Options {
            strip_tashkeel: true,
            ..Options::default()
        };
        assert_eq!(fix("بَ", &options), "\u{FE8F}");
    }

    #[test]
    fn survives_odd_input() {
        for s in [
            "",
            "<",
            "<<لا>>",
            "{لا",
            "%",
            "</b>لا<i>",
            "َ",
            "لا %",
            "\\n\\nلا",
        ] {
            fix(
                s,
                &Options {
                    wrap: Some(1),
                    strip_tashkeel: false,
                },
            );
        }
    }
}
