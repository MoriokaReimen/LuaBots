//! The automatic format of the Code editor (Code editor FR-17 to FR-19):
//! formatting the code with StyLua and placing the cursor afterwards.

use stylua_lib::{Config, IndentType, LuaVersion, OutputVerification, format_code};

/// Tells whether the automatic format is due (FR-17).
///
/// `seconds_since_change` is the time since the last change of the code made
/// by typing, Enter, Tab, Backspace, Delete, Ctrl+V or Ctrl+X; `selected` is
/// whether code is selected. Returns `true` when 1 second or more has passed
/// and nothing is selected.
pub fn format_due(seconds_since_change: f64, selected: bool) -> bool {
    seconds_since_change >= 1.0 && !selected
}

/// Formats `code` with StyLua for Lua 5.4 syntax and an indentation of two
/// spaces (FR-18).
///
/// Returns the formatted code, or `code` unchanged when StyLua cannot read it
/// (a syntax error).
pub fn format(code: &str) -> String {
    let config = Config {
        syntax: LuaVersion::Lua54,
        indent_type: IndentType::Spaces,
        indent_width: 2,
        ..Config::new()
    };
    // Any error means that StyLua cannot read the code: it stays as it is.
    format_code(code, config, None, OutputVerification::None).unwrap_or_else(|_| code.to_string())
}

/// The place of the cursor after a format (FR-19).
///
/// `code` is the code before the format, `cursor` the place of the cursor in
/// it and `formatted` the code after the format. Places are counted in
/// characters. Returns the place of the cursor in `formatted`.
pub fn cursor_after_format(code: &str, cursor: usize, formatted: &str) -> usize {
    let before: Vec<char> = code.chars().take(cursor).collect();
    let gap = before.iter().rev().take_while(|c| is_space(**c));
    let breaks = gap.filter(|c| **c == '\n').count();
    let solid = before.iter().filter(|c| !is_space(**c)).count();
    let formatted: Vec<char> = formatted.chars().collect();
    let place = after_solid(&formatted, solid);
    if breaks == 0 {
        place
    } else {
        after_breaks(&formatted, place, breaks)
    }
}

/// The place directly behind the `solid`-th character of `code` that is not
/// whitespace: the start when `solid` is 0, the end when there are fewer.
fn after_solid(code: &[char], solid: usize) -> usize {
    let Some(nth) = solid.checked_sub(1) else {
        return 0;
    };
    let mut solids = (0..code.len()).filter(|&at| !is_space(code[at]));
    solids.nth(nth).map_or(code.len(), |at| at + 1)
}

/// Moves forward from `place` over the whitespace of `code` until `breaks`
/// line breaks are passed or the next character is not whitespace, then
/// over the spaces and tabs that directly follow. Returns the new place.
fn after_breaks(code: &[char], mut place: usize, breaks: usize) -> usize {
    let mut passed = 0;
    while passed < breaks && code.get(place).is_some_and(|c| is_space(*c)) {
        passed += usize::from(code[place] == '\n');
        place += 1;
    }
    while matches!(code.get(place), Some(' ' | '\t')) {
        place += 1;
    }
    place
}

/// Formats `code` as [`format`] does and moves the cursor with it (FR-19).
///
/// `cursor` is the place of the cursor in `code`, in characters. Returns the
/// formatted code and the place of the cursor in it; on a syntax error both
/// come back unchanged.
pub fn format_with_cursor(code: &str, cursor: usize) -> (String, usize) {
    let formatted = format(code);
    let cursor = cursor_after_format(code, cursor, &formatted);
    (formatted, cursor)
}

/// Whether `c` is whitespace as the Code editor counts it: a space, a tab, a
/// carriage return or a line break.
fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\r' | '\n')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_17_format_is_due_after_one_second_without_selection() {
        assert!(!format_due(0.0, false));
        assert!(!format_due(0.99, false));
        assert!(format_due(1.0, false));
        assert!(format_due(60.0, false));
    }

    #[test]
    fn fr_17_format_is_not_due_while_code_is_selected() {
        assert!(!format_due(1.0, true));
        assert!(!format_due(60.0, true));
    }

    #[test]
    fn fr_18_empty_code_stays_empty() {
        assert_eq!(format(""), "");
    }

    #[test]
    fn fr_18_whitespace_only_code_becomes_empty() {
        assert_eq!(format(" \t\r\n \n"), "");
    }

    #[test]
    fn fr_18_code_without_trailing_newline_gets_one() {
        assert_eq!(format("local x = 1"), "local x = 1\n");
    }

    #[test]
    fn fr_18_crlf_becomes_a_line_break() {
        assert_eq!(
            format("local x = 1\r\nlocal y = 2"),
            "local x = 1\nlocal y = 2\n"
        );
    }

    #[test]
    fn fr_18_indentation_is_two_spaces() {
        assert_eq!(
            format("if x then\n\tprint(x)\nend\n"),
            "if x then\n  print(x)\nend\n"
        );
    }

    #[test]
    fn fr_18_formatted_code_stays_as_it_is() {
        let code = "function update(input)\n  return { throttle = 50 }\nend\n";
        assert_eq!(format(code), code);
    }

    #[test]
    fn fr_18_code_with_a_syntax_error_stays_as_it_is() {
        assert_eq!(format("x = ("), "x = (");
        assert_eq!(format("x   =  1\r\ny = ("), "x   =  1\r\ny = (");
    }

    #[test]
    fn fr_19_cursor_goes_after_the_same_character() {
        assert_eq!(cursor_after_format("local   x=1", 9, "local x = 1\n"), 7);
        assert_eq!(cursor_after_format("x  =  1", 5, "x = 1\n"), 3);
    }

    #[test]
    fn fr_19_cursor_at_the_start_stays_at_the_start() {
        assert_eq!(cursor_after_format("  x=1", 0, "x = 1\n"), 0);
        assert_eq!(cursor_after_format("  x=1", 2, "x = 1\n"), 0);
        assert_eq!(cursor_after_format("", 0, ""), 0);
    }

    #[test]
    fn fr_19_cursor_goes_to_the_end_when_characters_are_missing() {
        assert_eq!(cursor_after_format("abc", 3, "ab"), 2);
        assert_eq!(cursor_after_format("abc", 3, ""), 0);
    }

    #[test]
    fn fr_19_cursor_after_a_line_break_goes_behind_the_indentation() {
        let formatted = "if x then\n  print(x)\nend\n";
        assert_eq!(
            cursor_after_format("if x then\nprint(x)\nend", 10, formatted),
            12
        );
        let tabs = "if x then\n\t\tprint(x)\nend\n";
        assert_eq!(
            cursor_after_format("if x then\nprint(x)\nend", 10, tabs),
            12
        );
    }

    #[test]
    fn fr_19_cursor_passes_no_more_line_breaks_than_the_code_has() {
        assert_eq!(
            cursor_after_format("local x = 1\n\n\n", 14, "local x = 1\n"),
            12
        );
    }

    #[test]
    fn fr_19_cursor_stops_before_the_next_character_that_is_not_whitespace() {
        assert_eq!(cursor_after_format("a\n\n\nb", 4, "a\n\nb\n"), 3);
        assert_eq!(cursor_after_format("\n\nx", 1, "x\n"), 0);
    }

    #[test]
    fn fr_19_cursor_passes_only_as_many_line_breaks_as_before() {
        assert_eq!(cursor_after_format("a\n\n\nb", 2, "a\n\nb\n"), 2);
    }

    #[test]
    fn fr_19_carriage_return_is_whitespace_and_no_line_break() {
        assert_eq!(cursor_after_format("a\r\nb", 3, "a\nb\n"), 2);
        assert_eq!(cursor_after_format("a\r\nb", 2, "a\nb\n"), 1);
    }

    #[test]
    fn fr_19_places_are_counted_in_characters_not_bytes() {
        assert_eq!(
            cursor_after_format("s  =  \"\u{e9}\"", 9, "s = \"\u{e9}\"\n"),
            7
        );
    }

    #[test]
    fn fr_19_format_with_cursor_formats_and_moves_the_cursor() {
        assert_eq!(
            format_with_cursor("local   x=1", 9),
            ("local x = 1\n".to_string(), 7)
        );
    }

    #[test]
    fn fr_19_syntax_error_keeps_the_code_and_the_cursor() {
        assert_eq!(format_with_cursor("x = (", 3), ("x = (".to_string(), 3));
    }
}
