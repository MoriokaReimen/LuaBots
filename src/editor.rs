//! The logic behind the buttons of the Code editor screen (Code editor FR-4
//! and FR-6 to FR-10): building the player's code and saving and loading its
//! file. The window code only shows what these functions return.

#[cfg(not(target_arch = "wasm32"))]
use std::fs;
use std::path::Path;

// The browser in the place of the files (Web version FR-6 and FR-7).
#[cfg(target_arch = "wasm32")]
use luabots_web as fs;

use crate::script::Script;

/// Name of the player's file at the start (FR-4); the messages of `Build`
/// and `Play` name the code with it, whatever the file is (FR-10).
pub const FILE_NAME: &str = "player.lua";

/// The code the editor starts with when the file cannot be read (FR-4, Game
/// window FR-29).
pub const TEMPLATE: &str = include_str!("../bots/template.lua");

/// The guide that `Docs` shows: how to write the code of a robot, as Lua code
/// that works (FR-29 to FR-31).
pub const GUIDE: &str = include_str!("../bots/guide.lua");

/// Status line after a successful `Build` (FR-6).
pub const BUILD_OK: &str = "build ok";

/// Loads `code` as the Lua file `player.lua` of robot ID 1 without calling
/// `update` (FR-6); `Build` and `Play` both use it (FR-9).
///
/// `code` is the text of the edit area and `seed` is the seed of the next match.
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

/// The name of the file `path` without its directory, as the status messages
/// of `Save` and `Load` show it (FR-10).
fn name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// Writes `code` to the file `path`, replacing it (FR-7).
///
/// Returns the status line: `saved <file name>`, or
/// `error: <file name>: cannot write file` when the file cannot be written
/// (e.g. its directory does not exist).
#[cfg(not(target_arch = "wasm32"))]
pub fn save(path: &Path, code: &str) -> String {
    saved(path, fs::write(path, code))
}

/// The status line after `Save` to the file `path` (FR-7, Web version
/// FR-5): `saved <file name>` when `result` is `Ok`, otherwise
/// `error: <file name>: cannot write file`, with the name of the file without
/// its directory (FR-10).
pub fn saved(path: &Path, result: std::io::Result<()>) -> String {
    match result {
        Ok(()) => format!("saved {}", name(path)),
        Err(_) => format!("error: {}: cannot write file", name(path)),
    }
}

/// Reads the file `path` (FR-8).
///
/// Returns the content of the file, unchanged; the status line is then
/// [`loaded`].
///
/// # Errors
/// Returns the status line `error: <file name>: cannot read file` when the
/// file is missing or is not UTF-8 text; the caller then keeps its code.
pub fn load(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|_| format!("error: {}: cannot read file", name(path)))
}

/// The status line after a successful `Load` of the file `path` (FR-8):
/// `loaded <file name>`, with the name of the file without its directory
/// (FR-10).
pub fn loaded(path: &Path) -> String {
    format!("loaded {}", name(path))
}

/// The code the editor shows when the command starts (FR-4): the content of
/// `player.lua` in the directory `dir` if it can be read as UTF-8 text,
/// otherwise [`TEMPLATE`].
pub fn start_code(dir: &Path) -> String {
    load(&dir.join(FILE_NAME)).unwrap_or_else(|_| TEMPLATE.to_string())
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
    fn fr_10_build_texts_name_player_lua() {
        assert_eq!(FILE_NAME, "player.lua");
        assert_eq!(BUILD_OK, "build ok");
    }

    #[test]
    fn fr_8_fr_10_loaded_names_the_file_without_its_directory() {
        assert_eq!(
            loaded(Path::new("/some/dir/hunter.lua")),
            "loaded hunter.lua"
        );
        assert_eq!(loaded(Path::new("bots/player.lua")), "loaded player.lua");
    }

    #[test]
    fn fr_8_loaded_of_a_bare_file_name_is_that_name() {
        assert_eq!(loaded(Path::new("hunter.lua")), "loaded hunter.lua");
    }

    #[test]
    fn fr_8_loaded_keeps_spaces_in_the_file_name() {
        assert_eq!(loaded(Path::new("/a b/my bot.lua")), "loaded my bot.lua");
    }

    /// A failed write for [`saved`].
    fn refused() -> std::io::Result<()> {
        Err(std::io::ErrorKind::PermissionDenied.into())
    }

    #[test]
    fn web_version_ac_18_a_save_names_the_file() {
        assert_eq!(saved(Path::new("hunter.lua"), Ok(())), "saved hunter.lua");
    }

    #[test]
    fn web_version_ac_18_a_failed_save_names_the_file() {
        assert_eq!(
            saved(Path::new("hunter.lua"), refused()),
            "error: hunter.lua: cannot write file"
        );
    }

    #[test]
    fn web_version_ac_18_a_failed_load_names_the_file() {
        // No file name can hold a NUL, so this fails without reading the disk.
        assert_eq!(
            load(Path::new("\0/hunter.lua")),
            Err("error: hunter.lua: cannot read file".to_string())
        );
    }

    #[test]
    fn fr_7_fr_10_saved_names_the_file_without_its_directory() {
        let path = Path::new("/a b/my größe.lua");
        assert_eq!(saved(path, Ok(())), "saved my größe.lua");
        assert_eq!(
            saved(path, refused()),
            "error: my größe.lua: cannot write file"
        );
    }

    #[test]
    fn ac_1_building_the_template_gives_build_ok() {
        assert_eq!(build_status(TEMPLATE), "build ok");
    }

    #[test]
    fn game_window_ac_44_template_names_every_output_key() {
        // Game window FR-29: the output keys of Battle FR-39.
        let keys = [
            "throttle",
            "turn",
            "aim",
            "cannon",
            "machine_gun",
            "missile",
            "melee",
            "shield",
            "boost",
        ];
        let missing: Vec<&str> = keys
            .into_iter()
            .filter(|key| !TEMPLATE.contains(&format!("{key} = ")))
            .collect();
        assert_eq!(missing, Vec::<&str>::new());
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
