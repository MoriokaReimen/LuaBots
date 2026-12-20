//! Integration tests for `specs/code-editor/requirement.md`: the file ACs
//! (AC-6 to AC-9 and AC-21), the edit area (AC-11 to AC-13), the syntax highlighting
//! (AC-14 to AC-16), the automatic format (AC-17 to AC-19) and the guide
//! (AC-23 to AC-26).
//!
//! The feature adds no command and no argument, so these call the library
//! functions behind `Save`, `Load`, the start of the editor and the edit
//! area; only AC-26 runs a binary, `luabots-sim`. AC-1 to AC-5 are unit tests
//! in `src/editor.rs`; AC-10, AC-20, AC-22 (the file dialog of `Load`) and
//! AC-27 (the guide on the screen) are manual.

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;

use luabots::buffer::TextBuffer;
use luabots::editor::{GUIDE, TEMPLATE, build, load, loaded, save, start_code};
use luabots::formatter::{format, format_with_cursor};
use luabots::highlight::Class::{Comment, Keyword, Number, Other, String as Str};
use luabots::highlight::{Class, classify};

const CODE: &str = "function update() return {} end";
const CANNOT_READ: &str = "error: player.lua: cannot read file";

/// A new empty directory for the test `name`, under the system's temporary
/// directory; the process ID keeps parallel test runs apart.
fn empty_dir(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("luabots-code-editor-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temporary directory is created");
    dir
}

/// An otherwise empty directory whose `player.lua` holds `bytes`.
fn dir_with_file(name: &str, bytes: &[u8]) -> PathBuf {
    let dir = empty_dir(name);
    fs::write(dir.join("player.lua"), bytes).expect("player.lua is written");
    dir
}

#[test]
fn ac_6_save_writes_player_lua_and_load_reads_it_back() {
    let path = empty_dir("ac-6").join("player.lua");
    assert_eq!(save(&path, CODE), "saved player.lua");
    let bytes = fs::read(&path).expect("player.lua exists");
    assert_eq!(bytes, CODE.as_bytes());
    assert_eq!(load(&path), Ok(CODE.to_string()));
    assert_eq!(loaded(&path), "loaded player.lua");
}

#[test]
fn fr_7_save_replaces_the_file_and_keeps_crlf_and_the_missing_newline() {
    let path = dir_with_file(
        "fr-7-replace",
        b"old content that is longer than the new one\n",
    )
    .join("player.lua");
    let code = "function update()\r\n  return {}\r\nend";
    assert_eq!(save(&path, code), "saved player.lua");
    let bytes = fs::read(&path).expect("player.lua exists");
    assert_eq!(bytes, code.as_bytes());
    assert_eq!(load(&path), Ok(code.to_string()));
}

#[test]
fn fr_7_fr_8_empty_code_is_saved_and_loaded_as_an_empty_file() {
    let path = empty_dir("fr-7-empty").join("player.lua");
    assert_eq!(save(&path, ""), "saved player.lua");
    let bytes = fs::read(&path).expect("player.lua exists");
    assert_eq!(bytes, b"");
    assert_eq!(load(&path), Ok(String::new()));
}

#[test]
fn ac_7_save_into_a_missing_directory_cannot_write() {
    let dir = empty_dir("ac-7").join("missing");
    assert_eq!(
        save(&dir.join("player.lua"), CODE),
        "error: player.lua: cannot write file"
    );
    assert!(!dir.exists());
}

#[test]
fn fr_7_fr_10_save_that_cannot_write_names_the_file_without_its_directory() {
    let dir = empty_dir("fr-7-name").join("missing");
    assert_eq!(
        save(&dir.join("hunter.lua"), CODE),
        "error: hunter.lua: cannot write file"
    );
    assert!(!dir.exists());
}

#[test]
fn ac_8_load_without_player_lua_cannot_read() {
    let dir = empty_dir("ac-8-missing");
    assert_eq!(load(&dir.join("player.lua")), Err(CANNOT_READ.to_string()));
}

#[test]
fn ac_8_load_of_a_file_that_is_not_utf8_cannot_read() {
    let dir = dir_with_file("ac-8-not-utf8", &[0xFF, 0xFE]);
    assert_eq!(load(&dir.join("player.lua")), Err(CANNOT_READ.to_string()));
}

#[test]
fn ac_21_load_and_save_use_hunter_lua_and_leave_no_player_lua() {
    let dir = empty_dir("ac-21");
    let path = dir.join("hunter.lua");
    fs::write(&path, CODE).expect("hunter.lua is written");
    assert_eq!(load(&path), Ok(CODE.to_string()));
    assert_eq!(loaded(&path), "loaded hunter.lua");
    assert_eq!(save(&path, "x = 1"), "saved hunter.lua");
    assert_eq!(fs::read(&path).expect("hunter.lua exists"), b"x = 1");
    assert!(!dir.join("player.lua").exists());
}

#[test]
fn ac_21_load_of_missing_lua_names_that_file() {
    let dir = empty_dir("ac-21-missing");
    assert_eq!(
        load(&dir.join("missing.lua")),
        Err("error: missing.lua: cannot read file".to_string())
    );
}

#[test]
fn ac_9_start_code_is_the_content_of_player_lua() {
    let dir = dir_with_file("ac-9-file", CODE.as_bytes());
    assert_eq!(start_code(&dir), CODE);
}

#[test]
fn ac_9_start_code_is_the_template_without_player_lua() {
    let dir = empty_dir("ac-9-missing");
    assert_eq!(start_code(&dir), TEMPLATE);
}

#[test]
fn ac_9_start_code_is_the_template_when_the_file_is_not_utf8() {
    let dir = dir_with_file("ac-9-not-utf8", &[0xFF, 0xFE]);
    assert_eq!(start_code(&dir), TEMPLATE);
}

#[test]
fn ac_9_the_template_is_bots_template_lua() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/bots/template.lua");
    assert_eq!(
        TEMPLATE,
        fs::read_to_string(path).expect("template is read")
    );
}

/// A buffer that holds `code` with the cursor at `cursor`.
fn buffer_at(code: &str, cursor: usize) -> TextBuffer {
    let mut buffer = TextBuffer::new(code);
    buffer.set_cursor(cursor, false);
    buffer
}

/// The code and the cursor of `buffer`.
fn state(buffer: &TextBuffer) -> (&str, usize) {
    (buffer.text(), buffer.cursor())
}

/// Asserts that the code made of `parts` joined has, for each part, the class
/// given with it.
fn assert_classes(parts: &[(&str, Class)]) {
    let code: String = parts.iter().map(|(text, _)| *text).collect();
    let want: Vec<Class> = parts
        .iter()
        .flat_map(|(text, class)| text.chars().map(|_| *class))
        .collect();
    assert_eq!(classify(&code), want, "{code:?}");
}

#[test]
fn ac_11_down_end_and_home_move_the_cursor() {
    let mut buffer = buffer_at("abcdef\nab\nabcdef", 5);
    buffer.move_down(false);
    assert_eq!(buffer.cursor(), 9);
    buffer.move_down(false);
    assert_eq!(buffer.cursor(), 12);
    buffer.move_end(false);
    assert_eq!(buffer.cursor(), 16);
    buffer.move_home(false);
    assert_eq!(buffer.cursor(), 10);
    assert_eq!(buffer.text(), "abcdef\nab\nabcdef");
}

#[test]
fn ac_11_typing_enter_and_tab_insert_at_the_cursor() {
    let mut buffer = buffer_at("abcdef\nab\nabcdef", 0);
    buffer.insert_char('x');
    buffer.enter();
    buffer.tab();
    assert_eq!(state(&buffer), ("x\n  abcdef\nab\nabcdef", 4));
}

#[test]
fn ac_12_shift_right_twice_and_cut() {
    let mut buffer = buffer_at("hello world", 0);
    buffer.move_right(true);
    buffer.move_right(true);
    assert_eq!(buffer.cut(), Some("he".to_string()));
    assert_eq!(state(&buffer), ("llo world", 0));
}

#[test]
fn ac_12_select_all_and_typing_replaces_the_code() {
    let mut buffer = TextBuffer::new("hello world");
    buffer.select_all();
    buffer.insert_char('x');
    assert_eq!(state(&buffer), ("x", 1));
}

#[test]
fn ac_12_backspace_removes_only_the_selected_code() {
    let mut buffer = buffer_at("abc", 1);
    buffer.move_right(true);
    assert_eq!(buffer.selection(), Some((1, 2)));
    buffer.backspace();
    assert_eq!(state(&buffer), ("ac", 1));
}

#[test]
fn ac_12_paste_drops_carriage_returns() {
    let mut buffer = TextBuffer::new("");
    buffer.paste("a\r\nb");
    assert_eq!(buffer.text(), "a\nb");
}

#[test]
fn ac_13_undo_and_redo_of_a_typed_character() {
    let mut buffer = buffer_at("ab", 1);
    buffer.insert_char('c');
    assert_eq!(state(&buffer), ("acb", 2));
    buffer.undo();
    assert_eq!(state(&buffer), ("ab", 1));
    buffer.redo();
    assert_eq!(state(&buffer), ("acb", 2));
}

#[test]
fn ac_13_typing_after_undo_forgets_the_change_taken_back() {
    let mut buffer = buffer_at("ab", 1);
    buffer.insert_char('c');
    buffer.undo();
    buffer.insert_char('d');
    assert_eq!(buffer.text(), "adb");
    buffer.redo();
    assert_eq!(state(&buffer), ("adb", 2));
}

#[test]
fn ac_13_undo_without_changes_changes_nothing() {
    let mut buffer = buffer_at("ab", 1);
    buffer.undo();
    assert_eq!(state(&buffer), ("ab", 1));
}

#[test]
fn ac_14_keyword_number_and_comment_of_one_line() {
    assert_classes(&[
        ("local", Keyword),
        (" x = ", Other),
        ("10", Number),
        (" ", Other),
        ("-- n", Comment),
    ]);
}

#[test]
fn ac_15_quoted_and_long_bracket_strings() {
    assert_classes(&[
        ("s = ", Other),
        ("\"a\\\"b\"", Str),
        (" .. ", Other),
        ("[[x]]", Str),
        (" .. ", Other),
        ("'c'", Str),
    ]);
}

#[test]
fn ac_15_string_without_closing_quote_ends_with_its_line() {
    // The class of the line break itself is not stated by the spec.
    let classes = classify("\"abc\ny");
    assert_eq!(classes.len(), 6);
    assert_eq!(classes[..4], [Str; 4]);
    assert_eq!(classes[5], Other);
}

#[test]
fn ac_15_long_comment_runs_through_its_closing_bracket() {
    assert_classes(&[
        ("--[==[ a\nb ]==]", Comment),
        (" ", Other),
        ("nil", Keyword),
    ]);
}

#[test]
fn ac_15_long_comment_without_closing_bracket_runs_to_the_end() {
    assert_classes(&[("--[[ a", Comment)]);
}

#[test]
fn ac_16_numbers() {
    assert_classes(&[
        ("0x1F", Number),
        (" ", Other),
        ("1e-3", Number),
        (" ", Other),
        (".5", Number),
        (" ", Other),
        ("3.14", Number),
        (" ", Other),
        ("0xAp+2", Number),
        (" ", Other),
        ("0xE", Number),
        ("+", Other),
        ("1", Number),
    ]);
}

#[test]
fn ac_16_names_that_are_no_keywords_are_other() {
    assert_classes(&[("a.b _end endx format", Other)]);
}

#[test]
fn ac_16_empty_code_has_no_classes() {
    assert_eq!(classify(""), Vec::<Class>::new());
}

#[test]
fn ac_17_format_breaks_a_function_into_three_lines() {
    assert_eq!(
        format("function update(input) return {throttle=50} end"),
        "function update(input)\n  return { throttle = 50 }\nend\n"
    );
}

#[test]
fn ac_17_format_turns_crlf_into_line_breaks() {
    assert_eq!(
        format("local x = 1\r\nlocal y = 2"),
        "local x = 1\nlocal y = 2\n"
    );
}

#[test]
fn ac_17_format_of_empty_and_whitespace_only_code_is_empty() {
    assert_eq!(format(""), "");
    assert_eq!(format(" \t\r\n \n"), "");
}

#[test]
fn ac_18_format_leaves_code_with_a_syntax_error_as_it_is() {
    assert_eq!(format("x = ("), "x = (");
}

#[test]
fn ac_18_format_leaves_the_template_as_it_is() {
    assert_eq!(format(TEMPLATE), TEMPLATE);
}

#[test]
fn ac_19_cursor_stays_after_the_same_character() {
    assert_eq!(
        format_with_cursor("local   x=1", 9),
        ("local x = 1\n".to_string(), 7)
    );
}

#[test]
fn ac_19_cursor_at_a_line_start_goes_behind_the_new_indentation() {
    let (_, cursor) = format_with_cursor("if x then\nprint(x)\nend", 10);
    assert_eq!(cursor, 12);
}

#[test]
fn ac_19_cursor_after_removed_line_breaks_goes_to_the_end() {
    let (_, cursor) = format_with_cursor("local x = 1\n\n\n", 14);
    assert_eq!(cursor, 12);
}

#[test]
fn ac_19_cursor_at_the_start_stays_at_the_start() {
    let (_, cursor) = format_with_cursor("  x=1", 0);
    assert_eq!(cursor, 0);
}

#[test]
fn ac_23_the_guide_builds() {
    assert_eq!(build(GUIDE, 1).err(), None);
}

#[test]
fn ac_23_format_leaves_the_guide_as_it_is() {
    assert_eq!(format(GUIDE), GUIDE);
}

#[test]
fn ac_24_the_guide_is_ascii_in_lines_of_at_most_60_characters() {
    for (index, line) in GUIDE.split('\n').enumerate() {
        let number = index + 1;
        assert!(
            line.chars().all(|c| (' '..='~').contains(&c)),
            "line {number} has another character: {line:?}"
        );
        assert!(line.len() <= 60, "line {number} is too long: {line:?}");
    }
}

#[test]
fn ac_25_the_guide_names_every_key_function_and_button() {
    let words: HashSet<&str> = GUIDE
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    let wanted = [
        // Output keys (Battle FR-39, FR-51).
        "cannon",
        "machine_gun",
        "missile",
        "melee",
        "shield",
        "boost",
        "throttle",
        "turn",
        "aim",
        // `input` (Battle FR-40).
        "frame",
        "field",
        "view_radius",
        "self",
        "enemies",
        "obstacles",
        "packs",
        "bullets",
        // Tables in `input` (Battle FR-40); keys named above are left out.
        "width",
        "height",
        "id",
        "x",
        "y",
        "vx",
        "vy",
        "angle",
        "turret",
        "hp",
        "boost_left",
        "ammo",
        "wait",
        "shield_time",
        "shield_strength",
        "shield_wait",
        "type",
        "owner",
        // Functions that are not available (Battle FR-33).
        "load",
        "loadfile",
        "dofile",
        "collectgarbage",
        "setmetatable",
        "getmetatable",
        "pcall",
        "xpcall",
        "require",
        // Buttons (FR-1).
        "Build",
        "Save",
        "Load",
        "Play",
        "Docs",
    ];
    let missing: Vec<&str> = wanted.into_iter().filter(|w| !words.contains(w)).collect();
    assert_eq!(missing, Vec::<&str>::new());
}

#[test]
fn ac_26_the_guide_plays_a_match_without_an_error() {
    let out = Command::new(env!("CARGO_BIN_EXE_luabots-sim"))
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["--seed", "1", "bots/guide.lua", "bots/hunter.lua"])
        .output()
        .expect("luabots-sim starts");
    assert_eq!(String::from_utf8_lossy(&out.stderr), "");
    assert_eq!(out.status.code(), Some(0));
}
