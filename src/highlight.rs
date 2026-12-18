//! Syntax highlighting of the Code editor (Code editor FR-15 and FR-16):
//! the class of every character of the code and the colour of each class.

/// The class of one character of the code (FR-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    /// Part of a `--` comment, short or long.
    Comment,
    /// Part of a quoted string or a long-bracket string.
    String,
    /// Part of a number.
    Number,
    /// Part of one of the 22 Lua keywords.
    Keyword,
    /// Everything else: other names, operators and whitespace.
    Other,
}

impl Class {
    /// The colour in which a character of this class is drawn (FR-16).
    ///
    /// Returns red, green and blue, each from 0 to 255.
    pub fn rgb(self) -> (u8, u8, u8) {
        match self {
            Class::Comment => (125, 135, 125),
            Class::String => (152, 195, 121),
            Class::Number => (209, 154, 102),
            Class::Keyword => (198, 120, 221),
            Class::Other => (225, 225, 225),
        }
    }
}

/// Finds the class of every character of `code` by the rules of FR-15.
///
/// Returns one [`Class`] per character (not per byte) of `code`, in order;
/// empty code gives an empty list.
pub fn classify(code: &str) -> Vec<Class> {
    let code: Vec<char> = code.chars().collect();
    let mut classes = Vec::with_capacity(code.len());
    while classes.len() < code.len() {
        let (end, class) = token(&code, classes.len());
        classes.resize(end, class);
    }
    classes
}

/// The 22 Lua keywords (FR-15).
const KEYWORDS: [&str; 22] = [
    "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto", "if", "in",
    "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
];

/// Whether `code` holds the characters of `text` at place `at`.
fn starts(code: &[char], at: usize, text: &str) -> bool {
    text.chars()
        .enumerate()
        .all(|(n, c)| code.get(at + n) == Some(&c))
}

/// The first place from `from` on where `stop` holds, or the end of `code`.
fn run_end(code: &[char], from: usize, stop: impl Fn(char) -> bool) -> usize {
    code[from..]
        .iter()
        .position(|&c| stop(c))
        .map_or(code.len(), |n| from + n)
}

/// When an opening long bracket starts at `at`, the place behind the closing
/// long bracket with the same number of `=`, or the end of `code` when there
/// is none.
fn long_bracket_end(code: &[char], at: usize) -> Option<usize> {
    if code.get(at) != Some(&'[') {
        return None;
    }
    let second = run_end(code, at + 1, |c| c != '=');
    if code.get(second) != Some(&'[') {
        return None;
    }
    let close = format!("]{}]", "=".repeat(second - at - 1));
    let end = (second + 1..code.len()).find(|&place| starts(code, place, &close));
    Some(end.map_or(code.len(), |place| place + close.chars().count()))
}

/// The place behind the quoted string that starts at `at`.
fn quoted_end(code: &[char], at: usize) -> usize {
    let quote = code[at];
    let mut place = at + 1;
    while place < code.len() && code[place] != '\n' {
        match code[place] {
            '\\' => place += 2,
            c if c == quote => return place + 1,
            _ => place += 1,
        }
    }
    place.min(code.len())
}

/// The place behind the number that starts at `at`.
fn number_end(code: &[char], at: usize) -> usize {
    let exponent = if starts(code, at, "0x") || starts(code, at, "0X") {
        'p'
    } else {
        'e'
    };
    let mut place = at + 1;
    while let Some(&c) = code.get(place) {
        let sign = matches!(c, '+' | '-') && code[place - 1].to_ascii_lowercase() == exponent;
        if !(sign || c.is_alphanumeric() || c == '.') {
            break;
        }
        place += 1;
    }
    place
}

/// Whether `c` can be part of a name.
fn is_name(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Whether a number starts at `at`: a digit, or a `.` directly followed by
/// a digit.
fn number_starts(code: &[char], at: usize) -> bool {
    let digit_at = |place: usize| code.get(place).is_some_and(char::is_ascii_digit);
    digit_at(at) || (code[at] == '.' && digit_at(at + 1))
}

/// The place behind the name or single character that starts at `at`, and
/// its class: keyword or other.
fn name_token(code: &[char], at: usize) -> (usize, Class) {
    let end = run_end(code, at, |c| !is_name(c)).max(at + 1);
    let name: String = code[at..end].iter().collect();
    if KEYWORDS.contains(&name.as_str()) {
        (end, Class::Keyword)
    } else {
        (end, Class::Other)
    }
}

/// The place behind the token that starts at `at`, and its class.
fn token(code: &[char], at: usize) -> (usize, Class) {
    if starts(code, at, "--") {
        let line_end = run_end(code, at, |c| c == '\n');
        let end = long_bracket_end(code, at + 2).unwrap_or(line_end);
        (end, Class::Comment)
    } else if matches!(code[at], '"' | '\'') {
        (quoted_end(code, at), Class::String)
    } else if let Some(end) = long_bracket_end(code, at) {
        (end, Class::String)
    } else if number_starts(code, at) {
        (number_end(code, at), Class::Number)
    } else {
        name_token(code, at)
    }
}

#[cfg(test)]
mod tests {
    use super::Class::{Comment as C, Keyword as K, Number as N, Other as O, String as S};
    use super::*;

    /// Asserts that the code made of `parts` joined has, for each part, the
    /// class given with it.
    fn check(parts: &[(&str, Class)]) {
        let code: String = parts.iter().map(|(text, _)| *text).collect();
        let want: Vec<Class> = parts
            .iter()
            .flat_map(|(text, class)| text.chars().map(|_| *class))
            .collect();
        assert_eq!(classify(&code), want, "{code:?}");
    }

    #[test]
    fn fr_16_each_class_has_its_colour() {
        assert_eq!(C.rgb(), (125, 135, 125));
        assert_eq!(S.rgb(), (152, 195, 121));
        assert_eq!(N.rgb(), (209, 154, 102));
        assert_eq!(K.rgb(), (198, 120, 221));
        assert_eq!(O.rgb(), (225, 225, 225));
    }

    #[test]
    fn fr_15_empty_code_has_no_classes() {
        assert_eq!(classify(""), Vec::<Class>::new());
    }

    #[test]
    fn fr_15_whitespace_only_is_other() {
        check(&[(" \t\r\n", O)]);
    }

    #[test]
    fn fr_15_crlf_between_keywords_is_other() {
        check(&[("local", K), (" x\r\n", O), ("end", K)]);
    }

    #[test]
    fn fr_15_classes_are_counted_in_characters_not_bytes() {
        check(&[("\u{e9} = ", O), ("1", N)]);
    }

    #[test]
    fn fr_15_every_keyword_is_a_keyword() {
        let keywords = [
            "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "goto",
            "if", "in", "local", "nil", "not", "or", "repeat", "return", "then", "true", "until",
            "while",
        ];
        for keyword in keywords {
            check(&[(keyword, K)]);
        }
    }

    #[test]
    fn fr_15_names_that_only_contain_a_keyword_are_other() {
        check(&[("do_ end2 If _nil", O)]);
    }

    #[test]
    fn fr_15_a_digit_inside_a_name_is_not_a_number() {
        check(&[("x1 = ", O), ("2", N)]);
    }

    #[test]
    fn fr_15_line_comment_ends_before_the_line_break() {
        check(&[("-- a", C), ("\nx", O)]);
    }

    #[test]
    fn fr_15_comment_with_a_single_bracket_is_a_line_comment() {
        check(&[("--[ a", C), ("\nb", O)]);
    }

    #[test]
    fn fr_15_long_comment_needs_the_same_number_of_equal_signs() {
        check(&[("--[=[ a ]] b\n ]=]", C), (" x", O)]);
    }

    #[test]
    fn fr_15_a_quote_inside_a_comment_starts_no_string() {
        check(&[("-- \"a", C), ("\nx", O)]);
    }

    #[test]
    fn fr_15_a_single_minus_is_other() {
        check(&[("5", N), ("-", O), ("3", N), (" a - b", O)]);
    }

    #[test]
    fn fr_15_escaped_quote_does_not_end_the_string() {
        check(&[("'a\\'b'", S), (" x", O)]);
    }

    #[test]
    fn fr_15_escaped_backslash_does_not_hide_the_closing_quote() {
        check(&[("\"a\\\\\"", S), (" x", O)]);
    }

    #[test]
    fn fr_15_escaped_line_break_is_part_of_the_string() {
        check(&[("\"a\\\nb\"", S), (" x", O)]);
    }

    #[test]
    fn fr_15_the_other_quote_character_does_not_end_the_string() {
        check(&[("\"it's\"", S), (" y", O)]);
    }

    #[test]
    fn fr_15_two_minus_signs_inside_a_string_start_no_comment() {
        check(&[("\"--x\"", S), (" y", O)]);
    }

    #[test]
    fn fr_15_string_without_closing_quote_ends_at_the_end_of_its_line() {
        // The class of the line break itself is not stated by the spec.
        let classes = classify("'ab\nend");
        assert_eq!(classes.len(), 7);
        assert_eq!(classes[..3], [S; 3]);
        assert_eq!(classes[4..], [K; 3]);
    }

    #[test]
    fn fr_15_long_string_runs_through_its_own_closing_bracket() {
        check(&[("[==[a]]\nb]==]", S), (" x", O)]);
    }

    #[test]
    fn fr_15_long_string_without_closing_bracket_runs_to_the_end() {
        check(&[("x = ", O), ("[=[ a\nb ]]", S)]);
    }

    #[test]
    fn fr_15_a_single_bracket_is_other() {
        check(&[("a[", O), ("1", N), ("]", O)]);
    }

    #[test]
    fn fr_15_sign_after_exponent_of_a_decimal_number_is_part_of_it() {
        check(&[("1E+5", N), (" ", O), ("1p", N), ("+", O), ("1", N)]);
    }

    #[test]
    fn fr_15_sign_after_exponent_of_a_hex_number_is_part_of_it() {
        check(&[("0Xp-1", N), (" ", O), ("0xe", N), ("-", O), ("1", N)]);
    }

    #[test]
    fn fr_15_number_runs_over_letters_digits_and_dots() {
        check(&[("1..2", N), (" ", O), ("3abc", N)]);
    }
}
