//! Pure layout and text helpers of the game window: no drawing, no I/O, so
//! they are unit-tested without a display (`specs/game-window/requirement.md`).

use crate::arena::{FIELD_HEIGHT, FIELD_WIDTH, ROBOT_RADIUS};
use crate::battle::{BOOST_MAX, BulletKind, MAX_FRAMES};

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

/// Whether an obstacle is drawn as a hill instead of a rock (FR-12).
///
/// `width` and `height` are the obstacle's extents in field units. Returns
/// `true` (hill) when both are at least 96, `false` (rock) otherwise.
pub fn is_hill(width: f64, height: f64) -> bool {
    width >= 96.0 && height >= 96.0
}

/// Color of the `HP` bar of a status card (FR-33).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HpColor {
    /// HP above 50.
    Green,
    /// HP from 26 to 50.
    Yellow,
    /// HP up to 25.
    Red,
}

/// The color of the `HP` bar for a robot with `hp` hit points (FR-33).
pub fn hp_color(hp: i32) -> HpColor {
    match hp {
        51.. => HpColor::Green,
        26..=50 => HpColor::Yellow,
        _ => HpColor::Red,
    }
}

/// What one bar row of a status card shows (FR-34, FR-35).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Filled part of the bar, 0 to 1.
    pub fraction: f64,
    /// The value text right of the bar.
    pub text: String,
    /// The bar is orange: the weapon is reloading (FR-34) or boost is
    /// unavailable (FR-35). A reloading weapon's bar has no segments.
    pub orange: bool,
}

/// The `MG` or `CN` row of a status card (FR-34).
///
/// `kind` is the weapon, `ammo` the shots left in its magazine and `wait`
/// the frames until it is ready (Battle FR-40). With ammunition left the row
/// is `ammo / magazine` and `<ammo>/<magazine>`, whatever `wait` is. With no
/// ammunition the weapon is reloading: the row is `1 − wait / reload`,
/// `RELOAD <s>s` (`<s>` is `wait / 20` with one decimal) and orange.
pub fn weapon_row(kind: BulletKind, ammo: u32, wait: u32) -> Row {
    let orange = ammo == 0;
    let (fraction, text) = if orange {
        let left = f64::from(wait) / f64::from(kind.reload());
        (1.0 - left, format!("RELOAD {:.1}s", f64::from(wait) / 20.0))
    } else {
        let magazine = kind.magazine();
        let fraction = f64::from(ammo) / f64::from(magazine);
        (fraction, format!("{ammo}/{magazine}"))
    };
    Row {
        fraction,
        text,
        orange,
    }
}

/// The `BST` row of a status card (FR-35).
///
/// `reserve` is the boost reserve (0 to 100) and `unavailable` tells whether
/// boost is unavailable (Battle FR-24). The row is `reserve / 100` and
/// `<p>%`, with `<p>` the reserve rounded down; while boost is unavailable
/// it is orange and the text is `RECHARGE <p>%`.
pub fn boost_row(reserve: f64, unavailable: bool) -> Row {
    let percent = format!("{}%", reserve.floor());
    Row {
        fraction: reserve / BOOST_MAX,
        text: if unavailable {
            format!("RECHARGE {percent}")
        } else {
            percent
        },
        orange: unavailable,
    }
}

/// The title of a robot's status card (FR-32).
///
/// `id` is the robot's ID (1 is the player) and `file_name` its Lua file
/// name. Returns `#<id> <file name>`, with ` (you)` appended for the player.
pub fn card_title(id: u32, file_name: &str) -> String {
    let you = if id == 1 { " (you)" } else { "" };
    format!("#{id} {file_name}{you}")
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

/// The center of a muzzle flash (FR-39).
///
/// (`x`, `y`) is the center of the robot that fired, `turret` its turret
/// angle in radians and `kind` the weapon. Returns the point on the line from
/// the robot's center along the turret's angle, at distance 34 for the cannon
/// and 28 for the machine gun: the end of the barrel.
pub fn flash_center(x: f64, y: f64, turret: f64, kind: BulletKind) -> (f64, f64) {
    let distance = match kind {
        BulletKind::Cannon => 34.0,
        BulletKind::MachineGun => 28.0,
    };
    (x + turret.cos() * distance, y + turret.sin() * distance)
}

/// Whether the muzzle flash of a shot is shown (FR-39).
///
/// `frames` is the number of frames simulated so far and `fired_at` the
/// index of the frame in which the shot was fired. Returns `true` during the
/// 2 match frames after the shot.
pub fn flash_shown(frames: u32, fired_at: u32) -> bool {
    frames.checked_sub(fired_at + 1).is_some_and(|age| age < 2)
}

/// The picture of `impact.png` used for an impact (FR-40).
///
/// `frames` is the number of frames simulated so far and `stopped_at` the
/// index of the frame in which the bullet stopped. Returns the index of the
/// picture in the row of four (0 in the first of the 4 match frames after the
/// bullet stopped, then 1, 2 and 3), or `None` before and after those frames.
pub fn impact_picture(frames: u32, stopped_at: u32) -> Option<usize> {
    let age = frames.checked_sub(stopped_at + 1)?;
    (age < 4).then_some(age as usize)
}

/// The center of a boost flame (FR-41).
///
/// (`x`, `y`) is the center of the boosting robot and `angle` its heading in
/// radians. Returns the point on the line from the robot's center against
/// its angle, at distance 36: behind the robot.
pub fn flame_center(x: f64, y: f64, angle: f64) -> (f64, f64) {
    (x - angle.cos() * 36.0, y - angle.sin() * 36.0)
}

/// The corner points of a panel (FR-44).
///
/// A panel is a rectangle whose top-left and bottom-right corners are cut
/// off. (`x`, `y`) is the top-left corner of the uncut rectangle, `width` and
/// `height` its size and `cut` the length the cut takes from both edges that
/// meet in a cut corner. Returns the six points clockwise, starting at the
/// right end of the top-left cut: top edge, right edge down to the
/// bottom-right cut, bottom edge, left edge up to the top-left cut. With
/// `cut` 0 the points of each cut corner are the same point.
pub fn panel_outline(x: f64, y: f64, width: f64, height: f64, cut: f64) -> [(f64, f64); 6] {
    let (right, bottom) = (x + width, y + height);
    [
        (x + cut, y),
        (right, y),
        (right, bottom - cut),
        (right - cut, bottom),
        (x, bottom),
        (x, y + cut),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    /// Asserts that two points are equal to 6 decimals.
    fn close((x, y): (f64, f64), (ex, ey): (f64, f64)) {
        assert!(
            (x - ex).abs() < 1e-6 && (y - ey).abs() < 1e-6,
            "({x}, {y}) != ({ex}, {ey})"
        );
    }

    #[test]
    fn fr_39_flash_centers_of_ac_25() {
        close(
            flash_center(100.0, 300.0, PI / 2.0, BulletKind::Cannon),
            (100.0, 334.0),
        );
        close(
            flash_center(100.0, 300.0, 0.0, BulletKind::MachineGun),
            (128.0, 300.0),
        );
    }

    #[test]
    fn fr_39_flash_center_follows_the_turret_to_the_left_and_up() {
        close(
            flash_center(100.0, 300.0, PI, BulletKind::Cannon),
            (66.0, 300.0),
        );
        close(
            flash_center(100.0, 300.0, 1.5 * PI, BulletKind::MachineGun),
            (100.0, 272.0),
        );
    }

    #[test]
    fn fr_39_flash_is_shown_for_two_frames_after_the_shot() {
        assert!(!flash_shown(10, 10));
        assert!(flash_shown(11, 10));
        assert!(flash_shown(12, 10));
        assert!(!flash_shown(13, 10));
        assert!(!flash_shown(3, 10));
    }

    #[test]
    fn fr_40_impact_pictures_of_ac_26() {
        assert_eq!(impact_picture(11, 10), Some(0));
        assert_eq!(impact_picture(12, 10), Some(1));
        assert_eq!(impact_picture(14, 10), Some(3));
        assert_eq!(impact_picture(15, 10), None);
        assert_eq!(impact_picture(10, 10), None);
    }

    #[test]
    fn fr_40_impact_picture_edges() {
        assert_eq!(impact_picture(13, 10), Some(2));
        assert_eq!(impact_picture(1, 0), Some(0));
        assert_eq!(impact_picture(0, 0), None);
        assert_eq!(impact_picture(3, 10), None);
    }

    #[test]
    fn fr_41_flame_centers_of_ac_27() {
        close(flame_center(100.0, 300.0, 0.0), (64.0, 300.0));
        close(flame_center(100.0, 300.0, PI / 2.0), (100.0, 264.0));
    }

    #[test]
    fn fr_41_flame_center_of_a_robot_facing_left() {
        close(flame_center(100.0, 300.0, PI), (136.0, 300.0));
    }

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
    fn fr_12_hills_of_ac_17() {
        assert!(is_hill(96.0, 96.0));
        assert!(is_hill(160.0, 120.0));
    }

    #[test]
    fn fr_12_rocks_of_ac_17() {
        assert!(!is_hill(95.0, 160.0));
        assert!(!is_hill(160.0, 95.0));
        assert!(!is_hill(40.0, 40.0));
    }

    #[test]
    fn fr_33_hp_colors_of_ac_18() {
        assert_eq!(hp_color(100), HpColor::Green);
        assert_eq!(hp_color(51), HpColor::Green);
        assert_eq!(hp_color(50), HpColor::Yellow);
        assert_eq!(hp_color(26), HpColor::Yellow);
        assert_eq!(hp_color(25), HpColor::Red);
        assert_eq!(hp_color(0), HpColor::Red);
    }

    /// Checks a row against its fraction, text and color.
    fn assert_row(row: &Row, fraction: f64, text: &str, orange: bool) {
        assert!((row.fraction - fraction).abs() < 1e-9, "{row:?}");
        assert_eq!((row.text.as_str(), row.orange), (text, orange));
    }

    #[test]
    fn fr_34_weapon_rows_with_ammunition_of_ac_19() {
        let row = weapon_row(BulletKind::MachineGun, 12, 0);
        assert_row(&row, 0.6, "12/20", false);
        assert_row(&weapon_row(BulletKind::Cannon, 5, 0), 1.0, "5/5", false);
    }

    #[test]
    fn fr_34_reloading_weapon_rows_of_ac_19() {
        let row = weapon_row(BulletKind::MachineGun, 0, 64);
        assert_row(&row, 0.68, "RELOAD 3.2s", true);
        let row = weapon_row(BulletKind::Cannon, 0, 300);
        assert_row(&row, 0.0, "RELOAD 15.0s", true);
    }

    #[test]
    fn fr_34_fire_interval_wait_is_not_a_reload() {
        // Ammunition left: the wait between two shots does not change the row.
        assert_row(&weapon_row(BulletKind::Cannon, 4, 99), 0.8, "4/5", false);
        let row = weapon_row(BulletKind::MachineGun, 1, 20);
        assert_row(&row, 0.05, "1/20", false);
    }

    #[test]
    fn fr_34_reload_seconds_have_exactly_one_decimal() {
        let row = weapon_row(BulletKind::MachineGun, 0, 200);
        assert_row(&row, 0.0, "RELOAD 10.0s", true);
        let row = weapon_row(BulletKind::Cannon, 0, 1);
        assert_row(&row, 299.0 / 300.0, "RELOAD 0.1s", true);
    }

    #[test]
    fn fr_35_boost_rows_of_ac_20() {
        assert_row(&boost_row(80.5, false), 0.805, "80%", false);
        assert_row(&boost_row(40.0, true), 0.4, "RECHARGE 40%", true);
    }

    #[test]
    fn fr_35_boost_row_limits_and_rounding_down() {
        assert_row(&boost_row(100.0, false), 1.0, "100%", false);
        assert_row(&boost_row(99.5, true), 0.995, "RECHARGE 99%", true);
        assert_row(&boost_row(0.0, true), 0.0, "RECHARGE 0%", true);
    }

    #[test]
    fn fr_32_card_titles_of_ac_21() {
        assert_eq!(card_title(1, "player.lua"), "#1 player.lua (you)");
        assert_eq!(card_title(3, "patrol.lua"), "#3 patrol.lua");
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

    #[test]
    fn fr_44_panel_outline_of_ac_30() {
        assert_eq!(
            panel_outline(0.0, 0.0, 100.0, 40.0, 10.0),
            [
                (10.0, 0.0),
                (100.0, 0.0),
                (100.0, 30.0),
                (90.0, 40.0),
                (0.0, 40.0),
                (0.0, 10.0),
            ]
        );
    }

    #[test]
    fn fr_44_panel_outline_moves_with_its_top_left_corner() {
        // The first status card of FR-30 and FR-31.
        assert_eq!(
            panel_outline(8.0, 54.0, 504.0, 156.0, 12.0),
            [
                (20.0, 54.0),
                (512.0, 54.0),
                (512.0, 198.0),
                (500.0, 210.0),
                (8.0, 210.0),
                (8.0, 66.0),
            ]
        );
    }

    #[test]
    fn fr_44_panel_outline_with_cut_0_is_a_rectangle() {
        assert_eq!(
            panel_outline(5.0, 7.0, 100.0, 40.0, 0.0),
            [
                (5.0, 7.0),
                (105.0, 7.0),
                (105.0, 47.0),
                (105.0, 47.0),
                (5.0, 47.0),
                (5.0, 7.0),
            ]
        );
    }
}
