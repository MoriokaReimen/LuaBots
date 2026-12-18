//! The logic behind the buttons of the Code editor screen (Code editor FR-4
//! and FR-6 to FR-10): building the player's code and saving and loading the
//! file `player.lua`. The window code only shows what these functions return.

use std::fs;
use std::path::Path;

use crate::script::Script;

/// Name of the player's file; status messages use it whatever the directory
/// is (FR-10).
pub const FILE_NAME: &str = "player.lua";

/// The code the editor starts with when the file cannot be read (FR-4, Game
/// window FR-29).
pub const TEMPLATE: &str = include_str!("../bots/template.lua");

/// Status line after a successful `Build` (FR-6).
pub const BUILD_OK: &str = "build ok";

/// Status line after a successful `Save` (FR-7).
pub const SAVED: &str = "saved player.lua";

/// Status line after a successful `Load` (FR-8).
pub const LOADED: &str = "loaded player.lua";

/// Status line when `Save` cannot write the file (FR-7).
pub const CANNOT_WRITE: &str = "error: player.lua: cannot write file";

/// Status line when `Load` cannot read the file as UTF-8 text (FR-8).
pub const CANNOT_READ: &str = "error: player.lua: cannot read file";

/// Loads `code` as the Lua file `player.lua` of robot ID 1 without calling
/// `update` (FR-6); `Build` and `Play` both use it (FR-9).
///
/// `code` is the text of the edit area and `seed` is the seed of the run.
/// Returns the loaded script, with which `Play` can start the match; the
/// status line is then [`BUILD_OK`].
///
/// # Errors
/// Returns the status line `player.lua: <message>`, with the message of
/// Battle FR-7 to FR-9.
pub fn build(code: &str, seed: u64) -> Result<Script, String> {
    Script::from_source(FILE_NAME, code, seed, 1).map_err(|message| {
        // Lua starts a message that has a line number with the chunk name
        // itself (`player.lua:1: ...`); the name is shown once (AC-3).
        let twice = format!("{FILE_NAME}: {FILE_NAME}:");
        match message.strip_prefix(&twice) {
            Some(rest) => format!("{FILE_NAME}:{rest}"),
            None => message,
        }
    })
}

/// Writes `code` to `player.lua` in the directory `dir`, replacing the file
/// (FR-7).
///
/// Returns the status line: [`SAVED`], or [`CANNOT_WRITE`] when the file
/// cannot be written (e.g. `dir` does not exist).
pub fn save(dir: &Path, code: &str) -> String {
    match fs::write(dir.join(FILE_NAME), code) {
        Ok(()) => SAVED.to_string(),
        Err(_) => CANNOT_WRITE.to_string(),
    }
}

/// Reads `player.lua` in the directory `dir` (FR-8).
///
/// Returns the content of the file, unchanged; the status line is then
/// [`LOADED`].
///
/// # Errors
/// Returns the status line [`CANNOT_READ`] when the file is missing or is not
/// UTF-8 text; the caller then keeps its code.
pub fn load(dir: &Path) -> Result<String, String> {
    fs::read_to_string(dir.join(FILE_NAME)).map_err(|_| CANNOT_READ.to_string())
}

/// The code the editor shows when the command starts (FR-4): the content of
/// `player.lua` in the directory `dir` if it can be read as UTF-8 text,
/// otherwise [`TEMPLATE`].
pub fn start_code(dir: &Path) -> String {
    load(dir).unwrap_or_else(|_| TEMPLATE.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `build` reduced to the text of the status line (FR-6).
    fn build_status(code: &str) -> String {
        match build(code, 1) {
            Ok(_) => BUILD_OK.to_string(),
            Err(message) => message,
        }
    }

    const NO_UPDATE: &str = "player.lua: function 'update' is not defined";

    #[test]
    fn fr_10_status_texts_name_player_lua() {
        assert_eq!(FILE_NAME, "player.lua");
        assert_eq!(BUILD_OK, "build ok");
        assert_eq!(SAVED, "saved player.lua");
        assert_eq!(LOADED, "loaded player.lua");
        assert_eq!(CANNOT_WRITE, "error: player.lua: cannot write file");
        assert_eq!(CANNOT_READ, "error: player.lua: cannot read file");
    }

    #[test]
    fn ac_1_building_the_template_gives_build_ok() {
        assert_eq!(build_status(TEMPLATE), "build ok");
    }

    #[test]
    fn ac_2_update_that_is_not_a_function_is_not_defined() {
        assert_eq!(build_status("update = 1"), NO_UPDATE);
    }

    #[test]
    fn ac_3_syntax_error_is_one_line_with_the_line_number() {
        let status = build_status("x = (");
        assert!(status.starts_with("player.lua:1:"), "{status}");
        assert_eq!(status.lines().count(), 1, "{status}");
    }

    #[test]
    fn ac_4_endless_top_level_loop_exceeds_the_instruction_limit() {
        assert_eq!(
            build_status("while true do end"),
            "player.lua: instruction limit exceeded"
        );
    }

    #[test]
    fn ac_5_build_does_not_call_update() {
        let code = "calls = 0 function update(input) error(\"called\") end";
        assert_eq!(build_status(code), "build ok");
    }

    #[test]
    fn fr_6_top_level_error_gives_its_first_line() {
        assert_eq!(build_status("error('boom', 0)"), "player.lua: boom");
    }

    #[test]
    fn fr_6_empty_code_has_no_update() {
        assert_eq!(build_status(""), NO_UPDATE);
    }

    #[test]
    fn fr_6_whitespace_only_code_has_no_update() {
        assert_eq!(build_status(" \t\r\n \n"), NO_UPDATE);
    }

    #[test]
    fn fr_6_code_with_crlf_and_no_trailing_newline_builds() {
        let code = "function update(input)\r\n  return {}\r\nend";
        assert_eq!(build_status(code), "build ok");
    }

    #[test]
    fn fr_6_syntax_error_after_crlf_lines_names_line_3() {
        let status = build_status("x = 1\r\ny = 2\r\nz = (");
        assert!(status.starts_with("player.lua:3:"), "{status}");
    }
}
