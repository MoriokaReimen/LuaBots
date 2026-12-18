//! Pure layout and text helpers of the game window: no drawing, no I/O, so
//! they are unit-tested without a display (`specs/game-window/requirement.md`).

use std::path::Path;

use crate::arena::{FIELD_HEIGHT, FIELD_WIDTH, ROBOT_RADIUS};
use crate::battle::MAX_FRAMES;

/// Scale and position of the field in a window (FR-9).
///
/// `window_width` and `window_height` are the window size in pixels. Returns
/// `(scale, offset_x, offset_y)`: the one scale factor used for both axes
/// (the largest at which the whole 1920 × 1440 field fits) and the top-left
/// corner of the field that centers it in the window.
pub fn fit(window_width: f64, window_height: f64) -> (f64, f64, f64) {
    let scale = (window_width / FIELD_WIDTH).min(window_height / FIELD_HEIGHT);
    (
        scale,
        (window_width - FIELD_WIDTH * scale) / 2.0,
        (window_height - FIELD_HEIGHT * scale) / 2.0,
    )
}

/// The time left in the match as `<m>:<ss>` (FR-17).
///
/// `frames` is the number of frames simulated so far. The time left is
/// `ceil((3600 − frames) / 20)` seconds, so `3:00` at the start and `0:00`
/// at the end.
pub fn time_left(frames: u32) -> String {
    let seconds = MAX_FRAMES.saturating_sub(frames).div_ceil(20);
    format!("{}:{:02}", seconds / 60, seconds % 60)
}

/// The status line of one robot (FR-18).
///
/// `id` is the robot's ID (1 is the player), `path` the Lua file path as
/// given on the command line (only its last component is shown) and `hp` the
/// robot's HP, or `None` when it is destroyed. Returns
/// `#<id> <file name> HP <hp>` or `#<id> <file name> destroyed`, with
/// ` (you)` appended for the player.
pub fn robot_line(id: u32, path: &str, hp: Option<i32>) -> String {
    let name = Path::new(path)
        .file_name()
        .map_or(path.into(), |name| name.to_string_lossy());
    let state = hp.map_or("destroyed".to_string(), |hp| format!("HP {hp}"));
    let you = if id == 1 { " (you)" } else { "" };
    format!("#{id} {name} {state}{you}")
}

/// The banner showing the player's outcome (FR-19).
///
/// `result` is the text of `Match::result()` (`win <id>`, `draw <ids>`,
/// `no survivors`), or `None` while the match runs; `player_alive` tells
/// whether robot 1 is alive. Returns `None` when no banner is shown,
/// otherwise `YOU WIN`, `DRAW` or `GAME OVER`.
pub fn banner(result: Option<&str>, player_alive: bool) -> Option<&'static str> {
    match result {
        None if player_alive => None,
        Some(text) if player_alive => Some(survivor_banner(text)),
        _ => Some("GAME OVER"),
    }
}

/// The banner for the ended match with result text `result` when the
/// player's robot is still alive.
fn survivor_banner(result: &str) -> &'static str {
    let ids = result.strip_prefix("draw ").unwrap_or_default();
    if result == "win 1" {
        "YOU WIN"
    } else if ids.split(' ').any(|id| id == "1") {
        "DRAW"
    } else {
        "GAME OVER"
    }
}

/// The radius of a destroyed robot's explosion (FR-16).
///
/// `frames` is the number of frames simulated so far and `destroyed_at` the
/// index of the frame in which the robot was destroyed. Returns the radius,
/// growing from 24 to 72 over the 10 match frames after the destruction, or
/// `None` once those frames have passed.
pub fn explosion_radius(frames: u32, destroyed_at: u32) -> Option<f64> {
    let age = frames.checked_sub(destroyed_at + 1)?;
    (age < 10).then(|| ROBOT_RADIUS + 48.0 * f64::from(age) / 9.0)
}

/// The picture of `explosion.png` used for an explosion (FR-16).
///
/// `radius` is the explosion radius (24 to 72). Returns the index of the
/// picture in the row of five: `floor((radius − 24) × 5 / 48)`, never more
/// than 4 (and 0 for a radius below 24).
pub fn explosion_picture(radius: f64) -> usize {
    // A float-to-integer cast saturates, so a negative value gives 0.
    (((radius - ROBOT_RADIUS) * 5.0 / 48.0) as usize).min(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_9_native_size_is_unscaled() {
        assert_eq!(fit(1920.0, 1440.0), (1.0, 0.0, 0.0));
    }

    #[test]
    fn fr_9_width_limited_window_centers_vertically() {
        assert_eq!(fit(960.0, 900.0), (0.5, 0.0, 90.0));
    }

    #[test]
    fn fr_9_height_limited_window_centers_horizontally() {
        assert_eq!(fit(4500.0, 2880.0), (2.0, 330.0, 0.0));
    }

    #[test]
    fn fr_16_explosion_grows_from_24_to_72_over_10_frames() {
        // Destroyed in frame 5: 6 frames are simulated right after it.
        assert_eq!(explosion_radius(6, 5), Some(24.0));
        assert_eq!(explosion_radius(15, 5), Some(72.0));
        assert_eq!(explosion_radius(16, 5), None);
        let mid = explosion_radius(10, 5).expect("still exploding");
        assert!(24.0 < mid && mid < 72.0);
    }

    #[test]
    fn fr_16_explosion_picture_values_of_ac_15() {
        assert_eq!(explosion_picture(24.0), 0);
        assert_eq!(explosion_picture(48.0), 2);
        assert_eq!(explosion_picture(67.2), 4);
        assert_eq!(explosion_picture(72.0), 4);
    }

    #[test]
    fn fr_17_time_left_values_of_ac_9() {
        assert_eq!(time_left(0), "3:00");
        assert_eq!(time_left(20), "2:59");
        assert_eq!(time_left(3599), "0:01");
        assert_eq!(time_left(3600), "0:00");
    }

    #[test]
    fn fr_17_time_left_rounds_up_and_pads_seconds() {
        assert_eq!(time_left(1), "3:00");
        assert_eq!(time_left(19), "3:00");
        assert_eq!(time_left(21), "2:59");
        assert_eq!(time_left(2400), "1:00");
        assert_eq!(time_left(2401), "1:00");
        assert_eq!(time_left(2420), "0:59");
        assert_eq!(time_left(3420), "0:09");
        assert_eq!(time_left(3581), "0:01");
    }

    #[test]
    fn fr_18_living_player_line() {
        assert_eq!(
            robot_line(1, "bots/hunter.lua", Some(80)),
            "#1 hunter.lua HP 80 (you)"
        );
    }

    #[test]
    fn fr_18_destroyed_enemy_line() {
        assert_eq!(
            robot_line(2, "bots/patrol.lua", None),
            "#2 patrol.lua destroyed"
        );
    }

    #[test]
    fn fr_18_other_combinations() {
        assert_eq!(
            robot_line(1, "bots/hunter.lua", None),
            "#1 hunter.lua destroyed (you)"
        );
        assert_eq!(robot_line(3, "idle.lua", Some(100)), "#3 idle.lua HP 100");
        assert_eq!(
            robot_line(8, "/abs/dir/specs/battle/idle.lua", Some(5)),
            "#8 idle.lua HP 5"
        );
    }

    #[test]
    fn fr_19_running_and_player_alive_has_no_banner() {
        assert_eq!(banner(None, true), None);
    }

    #[test]
    fn fr_19_player_destroyed_is_game_over() {
        assert_eq!(banner(None, false), Some("GAME OVER"));
        assert_eq!(banner(Some("win 2"), false), Some("GAME OVER"));
    }

    #[test]
    fn fr_19_win_of_player_is_you_win() {
        assert_eq!(banner(Some("win 1"), true), Some("YOU WIN"));
    }

    #[test]
    fn fr_19_win_of_another_robot_is_game_over() {
        // At the frame limit the player can be alive and still lose on HP.
        assert_eq!(banner(Some("win 2"), true), Some("GAME OVER"));
        assert_eq!(banner(Some("win 8"), true), Some("GAME OVER"));
    }

    #[test]
    fn fr_19_draw_with_player_is_draw() {
        assert_eq!(banner(Some("draw 1 2"), true), Some("DRAW"));
        assert_eq!(banner(Some("draw 1 3 8"), true), Some("DRAW"));
    }

    #[test]
    fn fr_19_draw_without_player_is_game_over() {
        assert_eq!(banner(Some("draw 2 3"), false), Some("GAME OVER"));
        assert_eq!(banner(Some("draw 2 3"), true), Some("GAME OVER"));
        assert_eq!(banner(Some("draw 2 3 8"), true), Some("GAME OVER"));
    }

    #[test]
    fn fr_19_no_survivors_is_game_over() {
        assert_eq!(banner(Some("no survivors"), false), Some("GAME OVER"));
    }
}
