//! Pure layout and text helpers of the game window: no drawing, no I/O, so
//! they are unit-tested without a display (`specs/game-window/requirement.md`).

use crate::arena::{FIELD_HEIGHT, FIELD_WIDTH, ROBOT_RADIUS};
use crate::battle::{BOOST_MAX, BulletKind, MAX_FRAMES, SHIELD_STRENGTH, SHIELD_TIME};

/// Scale and position of the field in a window (FR-9).
///
/// `window_width` and `window_height` are the window size in pixels. Returns
/// `(scale, field_x, field_y)`: the one scale factor used for both axes (the
/// largest at which the side panel and the field, together 2440 × 1440 field
/// units, fit) and the window point of the field's top-left corner when
/// panel and field are centered in the window together. The panel's
/// top-left corner is `PANEL_WIDTH * scale` pixels left of that point.
pub fn fit(window_width: f64, window_height: f64) -> (f64, f64, f64) {
    let width = PANEL_WIDTH + FIELD_WIDTH;
    let scale = (window_width / width).min(window_height / FIELD_HEIGHT);
    (
        scale,
        (window_width - width * scale) / 2.0 + PANEL_WIDTH * scale,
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

/// What one bar row of a status card shows (FR-34, FR-35, FR-62).
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    /// Filled part of the bar, 0 to 1.
    pub fraction: f64,
    /// The value text right of the bar.
    pub text: String,
    /// The bar is orange: the weapon is reloading (FR-34), boost is
    /// unavailable (FR-35) or the shield reloads (FR-62). A reloading weapon's bar has no segments.
    pub orange: bool,
}

/// The `MG`, `CN` or `MSL` row of a status card (FR-34).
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

/// The `SHD` row of a status card (FR-62).
///
/// `time` is the shield's time reserve (0 to 100), `strength` its strength
/// (0 to 40) and `wait` the frames until it is available (`shield_wait` of
/// Battle FR-40). With `wait` 0 the row is the smaller of `time / 100` and
/// `strength / 40`, and `<p>%` with `<p>` that fraction times 100, rounded
/// down. Otherwise the shield reloads: the row is `1 − wait / 200`,
/// `RELOAD <s>s` (`<s>` is `wait / 20` with one decimal) and orange.
pub fn shield_row(time: f64, strength: f64, wait: u32) -> Row {
    if wait > 0 {
        return Row {
            // 200 frames: the shield's reload (Battle FR-71).
            fraction: 1.0 - f64::from(wait) / 200.0,
            text: format!("RELOAD {:.1}s", f64::from(wait) / 20.0),
            orange: true,
        };
    }
    let fraction = (time / SHIELD_TIME).min(strength / SHIELD_STRENGTH);
    // Multiplied before the division: 29.0 / 100.0 * 100.0 is below 29.
    let percent = (time * 100.0 / SHIELD_TIME).min(strength * 100.0 / SHIELD_STRENGTH);
    Row {
        fraction,
        text: format!("{}%", percent.floor()),
        orange: false,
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

/// The top-left corner of the status card of robot `id` (1 to 16), in field
/// units from the side panel's top-left corner (FR-30): two columns of
/// eight, robots 1 to 8 left and 9 to 16 right, each from top to bottom.
pub fn card_position(id: u32) -> (f64, f64) {
    let slot = id.saturating_sub(1);
    (
        8.0 + 256.0 * f64::from(slot / 8),
        54.0 + 168.0 * f64::from(slot % 8),
    )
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

/// The seconds left on the button `OK (<n>)` below the banner (FR-65, FR-67).
///
/// `t` is the time in seconds since the banner of FR-19 first appeared in
/// this match (0 or more). Returns `30 − floor(t)` while `t` is below 30, a
/// number from 30 down to 1, or `None` once `t` has reached 30, which is
/// when the Code editor opens.
pub fn countdown(t: f64) -> Option<u32> {
    // `t` is below 30 here, so the cast neither truncates nor wraps.
    (t < 30.0).then(|| 30 - t.floor().max(0.0) as u32)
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

/// The picture of a hull file used for a walking robot (FR-49).
///
/// `distance` is the distance the robot has walked in this match, in field
/// units (never negative). Returns the index of the picture in the row of
/// eight: `floor(distance / 6) mod 8`.
pub fn walk_picture(distance: f64) -> usize {
    (distance / 6.0) as usize % 8
}

/// Adds the distance each robot walked in one simulated frame (FR-49).
///
/// `walked` holds the distance walked so far by each robot, `before` and
/// `after` the centers of the same robots, in the same order, before and
/// after the frame. Each entry of `walked` grows by the straight distance
/// between its two centers; entries without both centers are left as they
/// are.
pub fn add_walked(walked: &mut [f64], before: &[(f64, f64)], after: &[(f64, f64)]) {
    for (sum, (from, to)) in walked.iter_mut().zip(before.iter().zip(after)) {
        *sum += (to.0 - from.0).hypot(to.1 - from.1);
    }
}

/// The center of a muzzle flash (FR-39).
///
/// (`x`, `y`) is the center of the robot that fired, `turret` its turret
/// angle in radians and `kind` the weapon. Returns the end of the gun that
/// fired: for the cannon and the missile the point 34 ahead of the robot's
/// center along the turret's angle, for the machine gun the point 24 ahead
/// and 15 to the right (the turret's angle plus π/2), on the right arm.
pub fn flash_center(x: f64, y: f64, turret: f64, kind: BulletKind) -> (f64, f64) {
    let (ahead, right) = match kind {
        BulletKind::Cannon | BulletKind::Missile => (34.0, 0.0),
        BulletKind::MachineGun => (24.0, 15.0),
    };
    let (sin, cos) = turret.sin_cos();
    (x + cos * ahead - sin * right, y + sin * ahead + cos * right)
}

/// Whether the muzzle flash of a shot is shown (FR-39).
///
/// `frames` is the number of frames simulated so far and `fired_at` the
/// index of the frame in which the shot was fired. Returns `true` during the
/// 2 match frames after the shot.
pub fn flash_shown(frames: u32, fired_at: u32) -> bool {
    frames.checked_sub(fired_at + 1).is_some_and(|age| age < 2)
}

/// The picture of `blast.png` or `spark.png` used for an impact (FR-40).
///
/// `frames` is the number of frames simulated so far and `stopped_at` the
/// index of the frame in which the bullet stopped. Returns the index of the
/// picture in the row of four (0 in the first of the 4 match frames after the
/// bullet stopped, then 1, 2 and 3), or `None` before and after those frames.
pub fn impact_picture(frames: u32, stopped_at: u32) -> Option<usize> {
    let age = frames.checked_sub(stopped_at + 1)?;
    (age < 4).then_some(age as usize)
}

/// The angle a bullet is drawn at (FR-15).
///
/// (`vx`, `vy`) is the velocity of the bullet. Returns its flight direction
/// in radians, `atan2(vy, vx)`.
pub fn bullet_angle(vx: f64, vy: f64) -> f64 {
    vy.atan2(vx)
}

/// The point a bullet is drawn at (FR-68).
///
/// (`x`, `y`) is the position of the bullet, (`vx`, `vy`) its velocity,
/// `kind` its weapon and `age` the number of frames it has flown. Returns the
/// center of its picture: for the machine gun the position moved by
/// `15 × (1 − age / 10)` to the right of the flight direction, from `age` 10
/// on and for the other weapons the position itself.
pub fn bullet_center(
    x: f64,
    y: f64,
    (vx, vy): (f64, f64),
    kind: BulletKind,
    age: u32,
) -> (f64, f64) {
    let right = match kind {
        BulletKind::Cannon | BulletKind::Missile => 0.0,
        BulletKind::MachineGun => 15.0 * (1.0 - f64::from(age.min(10)) / 10.0),
    };
    let (sin, cos) = bullet_angle(vx, vy).sin_cos();
    (x - sin * right, y + cos * right)
}

/// The sides of the squares a weapon's bullet and impact are drawn as
/// (FR-15, FR-40).
///
/// Returns (bullet side, impact side) in field units: (24, 48) for the
/// cannon and (12, 24) for the machine gun.
pub fn effect_size(kind: BulletKind) -> (f64, f64) {
    match kind {
        BulletKind::Cannon | BulletKind::Missile => (24.0, 48.0),
        BulletKind::MachineGun => (12.0, 24.0),
    }
}

/// The side of the square an explosion of a missile is drawn as (FR-40).
///
/// Returns the side in field units: 120, twice the blast radius of Battle
/// FR-65, so the picture covers the blast.
pub fn missile_explosion_size() -> f64 {
    120.0
}

/// The center of a boost flame (FR-41).
///
/// (`x`, `y`) is the center of the boosting robot and `angle` its heading in
/// radians. Returns the point on the line from the robot's center against
/// its angle, at distance 36: behind the robot.
pub fn flame_center(x: f64, y: f64, angle: f64) -> (f64, f64) {
    (x - angle.cos() * 36.0, y - angle.sin() * 36.0)
}

/// The center of the picture of a strike (FR-51).
///
/// (`x`, `y`) is the center of the striking robot and `angle` its heading in
/// radians. Returns the point on the line from the robot's center along its
/// angle, at distance 40: in front of the robot.
pub fn strike_center(x: f64, y: f64, angle: f64) -> (f64, f64) {
    (x + angle.cos() * 40.0, y + angle.sin() * 40.0)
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

/// Width of the Match screen's side panel left of the field, in field units
/// (FR-9).
pub const PANEL_WIDTH: f64 = 520.0;

/// The picture level a sprite is drawn from (FR-22).
///
/// `picture_width` is the width of the PNG file (level 0) in pixels and
/// `screen_width` the width of the sprite on screen in pixels. Level `n` is
/// `picture_width / 2^n` pixels wide. Returns the highest level, 0 to 3,
/// whose picture is still at least as wide as the sprite on screen, and 0
/// when no level is.
pub fn picture_level(picture_width: f64, screen_width: f64) -> usize {
    (1..=3)
        .rev()
        .find(|&level| picture_width / f64::from(1u32 << level) >= screen_width)
        .unwrap_or(0)
}

/// The next smaller level of a picture (FR-22).
///
/// `rgba` holds the `width` × `height` pixels row by row, four bytes (red,
/// green, blue, opacity) per pixel. Returns the `width / 2` × `height / 2`
/// pixels of the next level in the same form. One pixel is the average of
/// the 2 × 2 pixels it covers: the colours weighted by opacity, the opacity
/// as the plain average, each rounded to the nearest integer. Four pixels of
/// opacity 0 give `(0, 0, 0, 0)`.
pub fn halve(width: usize, height: usize, rgba: &[u8]) -> Vec<u8> {
    let mut half = Vec::with_capacity(width / 2 * (height / 2) * 4);
    for y in 0..height / 2 {
        for x in 0..width / 2 {
            let at = |dx: usize, dy: usize| (y * 2 + dy) * width * 4 + (x * 2 + dx) * 4;
            let pixels = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)].map(|i| &rgba[i..i + 4]);
            half.extend(average(pixels));
        }
    }
    half
}

/// The average of four RGBA `pixels` as in [`halve`].
fn average(pixels: [&[u8]; 4]) -> [u8; 4] {
    let opacity: u32 = pixels.iter().map(|p| u32::from(p[3])).sum();
    // Rounded division; `opacity.max(1)` keeps four clear pixels at 0.
    let channel = |c: usize| {
        let sum: u32 = pixels
            .iter()
            .map(|p| u32::from(p[c]) * u32::from(p[3]))
            .sum();
        ((sum + opacity / 2) / opacity.max(1)) as u8
    };
    [
        channel(0),
        channel(1),
        channel(2),
        ((opacity + 2) / 4) as u8,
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
            (124.0, 315.0),
        );
        close(
            flash_center(100.0, 300.0, PI / 2.0, BulletKind::MachineGun),
            (85.0, 324.0),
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
            (115.0, 276.0),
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
    fn fr_15_bullet_angles_of_ac_39() {
        assert!(bullet_angle(600.0, 0.0).abs() < 1e-6);
        assert!((bullet_angle(0.0, 400.0) - PI / 2.0).abs() < 1e-6);
        assert!((bullet_angle(-600.0, 0.0) - PI).abs() < 1e-6);
        assert!((bullet_angle(0.0, -400.0) + PI / 2.0).abs() < 1e-6);
    }

    #[test]
    fn fr_15_bullet_angle_of_a_diagonal_flight() {
        assert!((bullet_angle(300.0, 300.0) - PI / 4.0).abs() < 1e-6);
        assert!((bullet_angle(-300.0, -300.0) + 0.75 * PI).abs() < 1e-6);
    }

    #[test]
    fn fr_40_missile_explosion_size_of_ac_48() {
        assert_eq!(missile_explosion_size(), 120.0);
    }

    #[test]
    fn fr_15_fr_40_effect_sizes_of_ac_40() {
        assert_eq!(effect_size(BulletKind::Cannon), (24.0, 48.0));
        assert_eq!(effect_size(BulletKind::MachineGun), (12.0, 24.0));
        assert_eq!(effect_size(BulletKind::Missile), (24.0, 48.0));
    }

    #[test]
    fn fr_39_missile_flash_center_of_ac_43() {
        close(
            flash_center(100.0, 300.0, 0.0, BulletKind::Missile),
            (134.0, 300.0),
        );
    }

    #[test]
    fn fr_68_machine_gun_bullet_centers_of_ac_59() {
        let center = |age| bullet_center(500.0, 300.0, (600.0, 0.0), BulletKind::MachineGun, age);
        close(center(1), (500.0, 313.5));
        close(center(5), (500.0, 307.5));
        close(center(10), (500.0, 300.0));
        close(center(25), (500.0, 300.0));
        let down = (0.0, 600.0);
        close(
            bullet_center(500.0, 300.0, down, BulletKind::MachineGun, 1),
            (486.5, 300.0),
        );
    }

    #[test]
    fn fr_68_shell_and_missile_centers_of_ac_59() {
        for kind in [BulletKind::Cannon, BulletKind::Missile] {
            close(
                bullet_center(500.0, 300.0, (600.0, 0.0), kind, 1),
                (500.0, 300.0),
            );
        }
    }

    #[test]
    fn fr_68_bullet_center_of_a_diagonal_flight() {
        // Flight direction (0.6, 0.8), so right of it is (-0.8, 0.6).
        let center = |age| bullet_center(500.0, 300.0, (360.0, 480.0), BulletKind::MachineGun, age);
        close(center(0), (488.0, 309.0));
        close(center(5), (494.0, 304.5));
        close(center(9), (498.8, 300.9));
        close(center(10), (500.0, 300.0));
    }

    #[test]
    fn fr_68_bullet_center_before_the_first_frame_of_flight() {
        let right = (600.0, 0.0);
        close(
            bullet_center(500.0, 300.0, right, BulletKind::MachineGun, 0),
            (500.0, 315.0),
        );
        close(
            bullet_center(500.0, 300.0, right, BulletKind::Cannon, 0),
            (500.0, 300.0),
        );
    }

    #[test]
    fn fr_51_strike_centers_of_ac_42() {
        close(strike_center(100.0, 300.0, 0.0), (140.0, 300.0));
        close(strike_center(100.0, 300.0, PI / 2.0), (100.0, 340.0));
    }

    #[test]
    fn fr_51_strike_center_of_a_robot_facing_left_and_up() {
        close(strike_center(100.0, 300.0, PI), (60.0, 300.0));
        close(strike_center(100.0, 300.0, 1.5 * PI), (100.0, 260.0));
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
    fn fr_9_panel_is_520_field_units_wide() {
        assert_eq!(PANEL_WIDTH, 520.0);
    }

    #[test]
    fn ac_8_native_size_is_unscaled_with_the_field_right_of_the_panel() {
        assert_eq!(fit(2440.0, 1440.0), (1.0, 520.0, 0.0));
    }

    #[test]
    fn ac_8_width_limited_window_centers_vertically() {
        assert_eq!(fit(1220.0, 900.0), (0.5, 260.0, 90.0));
    }

    #[test]
    fn ac_8_height_limited_window_centers_horizontally() {
        assert_eq!(fit(5380.0, 2880.0), (2.0, 1290.0, 0.0));
    }

    #[test]
    fn ac_32_sprite_wider_than_its_picture_uses_level_0() {
        assert_eq!(picture_level(256.0, 300.0), 0);
    }

    #[test]
    fn ac_32_sprite_wider_than_level_1_uses_level_0() {
        assert_eq!(picture_level(256.0, 200.0), 0);
    }

    #[test]
    fn ac_32_sprite_as_wide_as_level_1_uses_level_1() {
        assert_eq!(picture_level(256.0, 128.0), 1);
    }

    #[test]
    fn ac_32_sprite_between_level_3_and_level_2_uses_level_2() {
        assert_eq!(picture_level(256.0, 48.0), 2);
    }

    #[test]
    fn ac_32_sprite_as_wide_as_level_3_uses_level_3() {
        assert_eq!(picture_level(256.0, 32.0), 3);
    }

    #[test]
    fn ac_32_sprite_narrower_than_level_3_uses_level_3() {
        assert_eq!(picture_level(256.0, 10.0), 3);
    }

    #[test]
    fn ac_33_halving_weights_colours_by_opacity() {
        let picture = [255, 0, 0, 255, 0, 0, 0, 0, 0, 0, 255, 255, 0, 0, 0, 0];
        assert_eq!(halve(2, 2, &picture), [128, 0, 128, 128]);
    }

    #[test]
    fn ac_33_halving_a_4_by_2_picture_gives_2_by_1() {
        // Row 1: two red pixels, two blue pixels; row 2 the same.
        let row = [
            255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255,
        ];
        let picture = [row, row].concat();
        assert_eq!(halve(4, 2, &picture), [255, 0, 0, 255, 0, 0, 255, 255]);
    }

    #[test]
    fn ac_33_halving_fully_transparent_pixels_gives_a_transparent_pixel() {
        let picture = [9, 8, 7, 0, 6, 5, 4, 0, 3, 2, 1, 0, 255, 255, 255, 0];
        assert_eq!(halve(2, 2, &picture), [0, 0, 0, 0]);
    }

    #[test]
    fn fr_22_halving_opaque_pixels_gives_the_plain_average() {
        let picture = [
            10, 20, 30, 255, 30, 40, 50, 255, 50, 60, 70, 255, 70, 80, 90, 255,
        ];
        assert_eq!(halve(2, 2, &picture), [40, 50, 60, 255]);
    }

    #[test]
    fn fr_22_halving_an_empty_picture_gives_an_empty_picture() {
        assert_eq!(halve(0, 0, &[]), Vec::<u8>::new());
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
    fn fr_49_add_walked_sums_the_straight_distance_of_each_robot() {
        let mut walked = [1.0, 2.0];
        let before = [(0.0, 0.0), (5.0, 5.0)];
        add_walked(&mut walked, &before, &[(3.0, 4.0), (5.0, 5.0)]);
        assert_eq!(walked, [6.0, 2.0]);
    }

    #[test]
    fn ac_35_walk_picture_of_a_robot_that_has_not_moved_is_0() {
        assert_eq!(walk_picture(0.0), 0);
    }

    #[test]
    fn ac_35_walk_picture_changes_every_6_field_units() {
        assert_eq!(walk_picture(5.9), 0);
        assert_eq!(walk_picture(6.0), 1);
        assert_eq!(walk_picture(47.9), 7);
    }

    #[test]
    fn ac_35_walk_picture_starts_again_after_8_pictures() {
        assert_eq!(walk_picture(48.0), 0);
        assert_eq!(walk_picture(60.0), 2);
    }

    #[test]
    fn fr_49_walk_picture_keeps_cycling_over_a_long_distance() {
        // floor(4805.9 / 6) = 800 = 8 × 100, and 4806 is one picture further.
        assert_eq!(walk_picture(4805.9), 0);
        assert_eq!(walk_picture(4806.0), 1);
        assert_eq!(walk_picture(4847.9), 7);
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
        let row = weapon_row(BulletKind::MachineGun, 24, 0);
        assert_row(&row, 0.6, "24/40", false);
        assert_row(&weapon_row(BulletKind::Cannon, 5, 0), 1.0, "5/5", false);
        assert_row(&weapon_row(BulletKind::Missile, 2, 0), 0.5, "2/4", false);
    }

    #[test]
    fn fr_34_reloading_weapon_rows_of_ac_19() {
        let row = weapon_row(BulletKind::MachineGun, 0, 64);
        assert_row(&row, 0.68, "RELOAD 3.2s", true);
        let row = weapon_row(BulletKind::Cannon, 0, 300);
        assert_row(&row, 0.0, "RELOAD 15.0s", true);
        let row = weapon_row(BulletKind::Missile, 0, 200);
        assert_row(&row, 0.5, "RELOAD 10.0s", true);
    }

    #[test]
    fn fr_34_fire_interval_wait_is_not_a_reload() {
        // Ammunition left: the wait between two shots does not change the row.
        assert_row(&weapon_row(BulletKind::Cannon, 4, 99), 0.8, "4/5", false);
        let row = weapon_row(BulletKind::MachineGun, 1, 4);
        assert_row(&row, 0.025, "1/40", false);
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
    fn fr_62_available_shield_rows_of_ac_54() {
        assert_row(&shield_row(100.0, 40.0, 0), 1.0, "100%", false);
        assert_row(&shield_row(50.0, 40.0, 0), 0.5, "50%", false);
        assert_row(&shield_row(80.0, 10.0, 0), 0.25, "25%", false);
        assert_row(&shield_row(99.5, 40.0, 0), 0.995, "99%", false);
    }

    #[test]
    fn fr_62_reloading_shield_row_of_ac_54() {
        assert_row(&shield_row(0.0, 40.0, 150), 0.25, "RELOAD 7.5s", true);
    }

    #[test]
    fn fr_62_smaller_of_time_and_strength_decides() {
        // Time is the smaller fraction, then strength, then both are equal.
        assert_row(&shield_row(25.0, 30.0, 0), 0.25, "25%", false);
        assert_row(&shield_row(75.0, 20.0, 0), 0.5, "50%", false);
        assert_row(&shield_row(50.0, 20.0, 0), 0.5, "50%", false);
    }

    #[test]
    fn fr_62_shield_percentage_is_rounded_down() {
        assert_row(&shield_row(100.0, 39.9, 0), 0.9975, "99%", false);
        assert_row(&shield_row(0.5, 40.0, 0), 0.005, "0%", false);
    }

    #[test]
    fn fr_62_shield_percentage_of_a_whole_reserve_is_exact() {
        assert_row(&shield_row(29.0, 40.0, 0), 0.29, "29%", false);
        assert_row(&shield_row(57.0, 40.0, 0), 0.57, "57%", false);
        assert_row(&shield_row(58.0, 40.0, 0), 0.58, "58%", false);
    }

    #[test]
    fn fr_62_shield_reload_limits() {
        // Just used up: an empty bar, whatever reserve and strength are.
        assert_row(&shield_row(100.0, 0.0, 200), 0.0, "RELOAD 10.0s", true);
        assert_row(&shield_row(0.0, 40.0, 200), 0.0, "RELOAD 10.0s", true);
        // Seconds have exactly one decimal.
        assert_row(&shield_row(0.0, 40.0, 100), 0.5, "RELOAD 5.0s", true);
        assert_row(&shield_row(0.0, 40.0, 1), 0.995, "RELOAD 0.1s", true);
    }

    #[test]
    fn fr_32_card_titles_of_ac_21() {
        assert_eq!(card_title(1, "player.lua"), "#1 player.lua (you)");
        assert_eq!(card_title(3, "patrol.lua"), "#3 patrol.lua");
    }

    #[test]
    fn ac_37_card_positions_of_the_left_column() {
        assert_eq!(card_position(1), (8.0, 54.0));
        assert_eq!(card_position(2), (8.0, 222.0));
        assert_eq!(card_position(8), (8.0, 1230.0));
    }

    #[test]
    fn ac_37_card_positions_of_the_right_column() {
        assert_eq!(card_position(9), (264.0, 54.0));
        assert_eq!(card_position(16), (264.0, 1230.0));
    }

    #[test]
    fn fr_30_every_card_is_inside_the_side_panel_and_the_window() {
        // A card is 248 wide and 156 high; the field is 1440 high.
        for id in 1..=16 {
            let (x, y) = card_position(id);
            assert!(x >= 0.0 && x + 248.0 <= PANEL_WIDTH, "robot {id}");
            assert!(y >= 0.0 && y + 156.0 <= 1440.0, "robot {id}");
        }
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
    fn ac_57_fr_65_countdown_starts_at_30() {
        assert_eq!(countdown(0.0), Some(30));
        assert_eq!(countdown(0.99), Some(30));
    }

    #[test]
    fn ac_57_fr_65_countdown_is_29_after_one_second() {
        assert_eq!(countdown(1.0), Some(29));
    }

    #[test]
    fn ac_57_fr_65_countdown_is_1_just_before_the_end() {
        assert_eq!(countdown(29.99), Some(1));
    }

    #[test]
    fn ac_57_fr_67_countdown_is_none_from_30_seconds_on() {
        assert_eq!(countdown(30.0), None);
        assert_eq!(countdown(31.5), None);
    }

    #[test]
    fn fr_65_countdown_drops_only_at_whole_seconds() {
        assert_eq!(countdown(1.999), Some(29));
        assert_eq!(countdown(2.0), Some(28));
        assert_eq!(countdown(15.5), Some(15));
        assert_eq!(countdown(29.0), Some(1));
    }

    #[test]
    fn fr_65_fr_67_countdown_never_gives_zero() {
        // `OK (0)` is never shown: the last value before the editor opens is 1.
        assert_eq!(countdown(29.999_999), Some(1));
        assert_eq!(countdown(30.000_001), None);
        assert_eq!(countdown(1.0e9), None);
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
