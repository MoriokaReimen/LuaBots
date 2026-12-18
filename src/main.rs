//! `luabots`: shows one match live in a window (see
//! `specs/game-window/requirement.md`).
#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Parser;
use luabots::arena::{self, FIELD_HEIGHT, FIELD_WIDTH, ROBOT_RADIUS};
use luabots::battle::{BulletKind, FRAME_SECONDS, Match, Robot, START_HP};
use luabots::{hud, script};
use macroquad::prelude::*;

/// Text size of the lines in the top-left corner.
const TEXT_SIZE: f32 = 24.0;
/// Text size of the banner.
const BANNER_SIZE: u16 = 96;

/// Shows one match between the player's robot and 1 to 7 enemies in a window.
#[derive(Parser)]
struct Args {
    /// Seed of the generated arena and of `math.random` (default: the clock).
    #[arg(long, value_name = "N")]
    seed: Option<u64>,
    /// The player's Lua file, then one Lua file per enemy (2 to 8 in total).
    #[arg(value_name = "LUA_FILE")]
    files: Vec<String>,
}

/// Where the field is drawn in the window (FR-9).
struct View {
    scale: f32,
    left: f32,
    top: f32,
}

impl View {
    /// The view that fits the field into the current window.
    fn current() -> Self {
        let (scale, left, top) = hud::fit(screen_width().into(), screen_height().into());
        Self {
            scale: scale as f32,
            left: left as f32,
            top: top as f32,
        }
    }

    /// Window position of the field point (`x`, `y`).
    fn point(&self, x: f64, y: f64) -> (f32, f32) {
        (self.left + self.len(x), self.top + self.len(y))
    }

    /// Window length of the field length `length`.
    fn len(&self, length: f64) -> f32 {
        length as f32 * self.scale
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    if let Err(message) = script::check_file_count(args.files.len()) {
        eprintln!("error: {message}");
        return ExitCode::from(2);
    }
    let seed = args.seed.unwrap_or_else(clock_seed);
    let scripts = match script::load_all(&args.files, seed) {
        Ok(scripts) => scripts,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::FAILURE;
        }
    };
    let game = Match::new(scripts, arena::generate(seed, args.files.len()));
    println!("seed: {seed}");
    let conf = Conf {
        window_title: "LuaBots".to_string(),
        window_width: FIELD_WIDTH as i32,
        window_height: FIELD_HEIGHT as i32,
        window_resizable: true,
        ..Default::default()
    };
    // What `#[macroquad::main]` expands to; called here so that the window
    // opens only after the arguments and Lua files are checked (FR-2, FR-3).
    macroquad::Window::from_config(conf, show(game, seed, args.files));
    ExitCode::SUCCESS
}

/// A seed from the system clock (FR-4): nanoseconds since the Unix epoch.
fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64)
}

/// Runs `game` at 20 frames per second of real time and draws it until
/// Escape is pressed (FR-10, FR-11). `files` are the Lua paths by robot.
async fn show(mut game: Match, seed: u64, files: Vec<String>) {
    let mut pending = 0.0;
    // 0.05 s ticks since the match ended; they let explosions finish (FR-16).
    let mut ticks_after_end = 0u32;
    while !is_key_pressed(KeyCode::Escape) {
        pending += f64::from(get_frame_time());
        while pending >= FRAME_SECONDS {
            pending -= FRAME_SECONDS;
            if game.result().is_some() {
                ticks_after_end = ticks_after_end.saturating_add(1);
            }
            for line in game.step() {
                eprintln!("{line}");
            }
        }
        clear_background(BLACK);
        let view = View::current();
        draw_field(&game, &view);
        // Texts go between the field and the units (FR-21).
        draw_texts(&game, seed, &files);
        let frames = game.frames().saturating_add(ticks_after_end);
        draw_units(&game, frames, &view);
        next_frame().await;
    }
}

/// Draws the field background with its obstacles (FR-12).
fn draw_field(game: &Match, view: &View) {
    let (left, top) = view.point(0.0, 0.0);
    let (width, height) = (view.len(FIELD_WIDTH), view.len(FIELD_HEIGHT));
    draw_rectangle(left, top, width, height, DARKGRAY);
    for o in game.obstacles() {
        let (x, y) = view.point(o.x, o.y);
        draw_rectangle(x, y, view.len(o.width), view.len(o.height), LIGHTGRAY);
    }
}

/// Draws the robots, explosions and bullets. `frames` is the number of
/// 0.05 s ticks since the match started, which keeps counting after the
/// match ends so that explosions finish (FR-16).
fn draw_units(game: &Match, frames: u32, view: &View) {
    for robot in game.robots() {
        match robot.destroyed_at {
            None => draw_robot(robot, view),
            Some(frame) => draw_explosion(robot, hud::explosion_radius(frames, frame), view),
        }
    }
    for bullet in game.bullets() {
        let (x, y) = view.point(bullet.x, bullet.y);
        let radius = match bullet.kind {
            BulletKind::Cannon => 4.0,
            BulletKind::MachineGun => 2.0,
        };
        draw_circle(x, y, view.len(radius), YELLOW);
    }
}

/// Draws a living robot: body, angle line, ID and HP bar (FR-13, FR-14).
fn draw_robot(robot: &Robot, view: &View) {
    let (x, y) = view.point(robot.x, robot.y);
    let radius = view.len(ROBOT_RADIUS);
    let color = if robot.id == 1 { SKYBLUE } else { RED };
    draw_circle(x, y, radius, color);
    let (sin, cos) = (robot.angle as f32).sin_cos();
    let thickness = view.len(3.0);
    draw_line(x, y, x + radius * cos, y + radius * sin, thickness, WHITE);
    let id = robot.id.to_string();
    draw_text(
        &id,
        x + radius * 1.25,
        y + radius * 0.5,
        radius * 1.5,
        WHITE,
    );
    let bar_height = radius * 0.375;
    let bar_top = bar_top(y, radius, view.top);
    let filled = f64::from(robot.hp.max(0)) / f64::from(START_HP);
    draw_rectangle(x - radius, bar_top, radius * 2.0, bar_height, MAROON);
    let bar_width = radius * 2.0 * filled as f32;
    draw_rectangle(x - radius, bar_top, bar_width, bar_height, GREEN);
}

/// Window y of the top of the HP bar of a robot drawn at window y `y` with
/// window radius `radius`: above the robot, or below it when the bar would
/// be above the field's top edge `field_top` (FR-14).
fn bar_top(y: f32, radius: f32, field_top: f32) -> f32 {
    let above = y - radius * 1.75;
    if above < field_top {
        y + radius * 1.375
    } else {
        above
    }
}

/// Draws the explosion of the destroyed `robot` while it has a `radius`
/// (FR-16).
fn draw_explosion(robot: &Robot, radius: Option<f64>, view: &View) {
    if let Some(radius) = radius {
        let (x, y) = view.point(robot.x, robot.y);
        draw_circle(x, y, view.len(radius), ORANGE);
    }
}

/// Draws the seed, the clock, the robot lines and the banner (FR-17 to
/// FR-19). `files` are the Lua paths by robot.
fn draw_texts(game: &Match, seed: u64, files: &[String]) {
    let top = format!("seed {seed}  {}", hud::time_left(game.frames()));
    draw_text(&top, 8.0, TEXT_SIZE, TEXT_SIZE, WHITE);
    let mut y = TEXT_SIZE;
    for (robot, path) in game.robots().iter().zip(files) {
        y += TEXT_SIZE;
        let hp = robot.is_alive().then_some(robot.hp);
        let line = hud::robot_line(robot.id, path, hp);
        draw_text(&line, 8.0, y, TEXT_SIZE, WHITE);
    }
    let player_alive = game.robots().first().is_some_and(Robot::is_alive);
    if let Some(banner) = hud::banner(game.result(), player_alive) {
        let size = measure_text(banner, None, BANNER_SIZE, 1.0);
        let x = (screen_width() - size.width) / 2.0;
        let y = (screen_height() + size.height) / 2.0;
        draw_text(banner, x, y, f32::from(BANNER_SIZE), WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_14_bar_is_above_the_robot_inside_the_field() {
        assert_eq!(bar_top(100.0, 16.0, 0.0), 72.0);
        assert_eq!(bar_top(28.0, 16.0, 0.0), 0.0);
    }

    #[test]
    fn fr_14_bar_is_below_the_robot_at_the_top_edge() {
        assert_eq!(bar_top(16.0, 16.0, 0.0), 38.0);
        assert_eq!(bar_top(80.0, 8.0, 70.0), 91.0);
    }
}
