//! Integration tests for `specs/code-editor/requirement.md`: the file ACs
//! (AC-6 to AC-9).
//!
//! The feature adds no command and no argument, so these call the library
//! functions behind `Save`, `Load` and the start of the editor. AC-1 to AC-5
//! are unit tests in `src/editor.rs`; AC-10 is manual.

use std::fs;
use std::path::PathBuf;

use luabots::editor::{TEMPLATE, load, save, start_code};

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
    let dir = empty_dir("ac-6");
    assert_eq!(save(&dir, CODE), "saved player.lua");
    let bytes = fs::read(dir.join("player.lua")).expect("player.lua exists");
    assert_eq!(bytes, CODE.as_bytes());
    assert_eq!(load(&dir), Ok(CODE.to_string()));
}

#[test]
fn fr_7_save_replaces_the_file_and_keeps_crlf_and_the_missing_newline() {
    let dir = dir_with_file(
        "fr-7-replace",
        b"old content that is longer than the new one\n",
    );
    let code = "function update()\r\n  return {}\r\nend";
    assert_eq!(save(&dir, code), "saved player.lua");
    let bytes = fs::read(dir.join("player.lua")).expect("player.lua exists");
    assert_eq!(bytes, code.as_bytes());
    assert_eq!(load(&dir), Ok(code.to_string()));
}

#[test]
fn fr_7_fr_8_empty_code_is_saved_and_loaded_as_an_empty_file() {
    let dir = empty_dir("fr-7-empty");
    assert_eq!(save(&dir, ""), "saved player.lua");
    let bytes = fs::read(dir.join("player.lua")).expect("player.lua exists");
    assert_eq!(bytes, b"");
    assert_eq!(load(&dir), Ok(String::new()));
}

#[test]
fn ac_7_save_into_a_missing_directory_cannot_write() {
    let dir = empty_dir("ac-7").join("missing");
    assert_eq!(save(&dir, CODE), "error: player.lua: cannot write file");
    assert!(!dir.exists());
}

#[test]
fn ac_8_load_without_player_lua_cannot_read() {
    let dir = empty_dir("ac-8-missing");
    assert_eq!(load(&dir), Err(CANNOT_READ.to_string()));
}

#[test]
fn ac_8_load_of_a_file_that_is_not_utf8_cannot_read() {
    let dir = dir_with_file("ac-8-not-utf8", &[0xFF, 0xFE]);
    assert_eq!(load(&dir), Err(CANNOT_READ.to_string()));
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
