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

/// Dark color of the text shadows and obstacle outlines.
const DARK: Color = Color::new(0.08, 0.08, 0.1, 1.0);

/// The sprites, built into the binary and scaled without smoothing (FR-22).
struct Sprites {
    player: Texture2D,
    enemy: Texture2D,
    floor: Texture2D,
    wall: Texture2D,
    shell: Texture2D,
    round: Texture2D,
    explosion: Texture2D,
}

impl Sprites {
    /// Loads every sprite; needs the window to be open.
    fn load() -> Self {
        Self {
            player: sprite(include_bytes!("../assets/robot-player.png")),
            enemy: sprite(include_bytes!("../assets/robot-enemy.png")),
            floor: sprite(include_bytes!("../assets/floor.png")),
            wall: sprite(include_bytes!("../assets/wall.png")),
            shell: sprite(include_bytes!("../assets/shell.png")),
            round: sprite(include_bytes!("../assets/round.png")),
            explosion: sprite(include_bytes!("../assets/explosion.png")),
        }
    }
}

/// The texture of the PNG file `bytes`, with sharp pixels (FR-22).
fn sprite(bytes: &[u8]) -> Texture2D {
    let texture = Texture2D::from_file_with_format(bytes, None);
    texture.set_filter(FilterMode::Nearest);
    texture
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

    /// Draws `texture` as a square of field side `side` centered on the
    /// field point (`x`, `y`). `part` is the source rectangle in the texture
    /// (all of it when `None`) and the rotation in radians.
    fn sprite(&self, texture: &Texture2D, x: f64, y: f64, side: f64, part: (Option<Rect>, f32)) {
        let (x, y) = self.point(x, y);
        let side = self.len(side);
        let params = DrawTextureParams {
            dest_size: Some(vec2(side, side)),
            source: part.0,
            rotation: part.1,
            ..Default::default()
        };
        draw_texture_ex(texture, x - side / 2.0, y - side / 2.0, WHITE, params);
    }

    /// Covers the field rectangle at (`x`, `y`) of size `width` × `height`
    /// with `texture`, one texture pixel per field unit, repeated from the
    /// top-left corner and cut at the right and bottom edges (FR-12).
    fn tiles(&self, texture: &Texture2D, x: f64, y: f64, width: f64, height: f64) {
        let (tile_w, tile_h) = (f64::from(texture.width()), f64::from(texture.height()));
        let mut dy = 0.0;
        while dy < height {
            let h = tile_h.min(height - dy);
            let mut dx = 0.0;
            while dx < width {
                let w = tile_w.min(width - dx);
                let (left, top) = self.point(x + dx, y + dy);
                let params = DrawTextureParams {
                    dest_size: Some(vec2(self.len(w), self.len(h))),
                    source: Some(Rect::new(0.0, 0.0, w as f32, h as f32)),
                    ..Default::default()
                };
                draw_texture_ex(texture, left, top, WHITE, params);
                dx += tile_w;
            }
            dy += tile_h;
        }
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
    let sprites = Sprites::load();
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
        draw_field(&game, &sprites, &view);
        // Texts go between the field and the units (FR-21).
        draw_texts(&game, seed, &files);
        let frames = game.frames().saturating_add(ticks_after_end);
        draw_units(&game, frames, &sprites, &view);
        next_frame().await;
    }
}

/// Draws the field background with its obstacles (FR-12).
fn draw_field(game: &Match, sprites: &Sprites, view: &View) {
    view.tiles(&sprites.floor, 0.0, 0.0, FIELD_WIDTH, FIELD_HEIGHT);
    for o in game.obstacles() {
        view.tiles(&sprites.wall, o.x, o.y, o.width, o.height);
        let (x, y) = view.point(o.x, o.y);
        draw_rectangle_lines(x, y, view.len(o.width), view.len(o.height), 2.0, DARK);
    }
}

/// Draws the robots, explosions and bullets. `frames` is the number of
/// 0.05 s ticks since the match started, which keeps counting after the
/// match ends so that explosions finish (FR-16).
fn draw_units(game: &Match, frames: u32, sprites: &Sprites, view: &View) {
    for robot in game.robots() {
        match robot.destroyed_at {
            None => draw_robot(robot, sprites, view),
            Some(frame) => {
                let radius = hud::explosion_radius(frames, frame);
                draw_explosion(robot, radius, &sprites.explosion, view);
            }
        }
    }
    for bullet in game.bullets() {
        // FR-15: the sprites are drawn at their own size in field units.
        let texture = match bullet.kind {
            BulletKind::Cannon => &sprites.shell,
            BulletKind::MachineGun => &sprites.round,
        };
        let side = f64::from(texture.width());
        view.sprite(texture, bullet.x, bullet.y, side, (None, 0.0));
    }
}

/// Draws a living robot: rotated sprite, ID and HP bar (FR-13, FR-14).
fn draw_robot(robot: &Robot, sprites: &Sprites, view: &View) {
    let (x, y) = view.point(robot.x, robot.y);
    let radius = view.len(ROBOT_RADIUS);
    let texture = if robot.id == 1 {
        &sprites.player
    } else {
        &sprites.enemy
    };
    let part = (None, robot.angle as f32);
    view.sprite(texture, robot.x, robot.y, ROBOT_RADIUS * 2.0, part);
    let id = robot.id.to_string();
    shadowed_text(&id, x + radius * 1.25, y + radius * 0.5, radius * 1.5);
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
fn draw_explosion(robot: &Robot, radius: Option<f64>, texture: &Texture2D, view: &View) {
    if let Some(radius) = radius {
        // `explosion.png` is a row of square pictures as high as the file.
        let size = texture.height();
        let picture = hud::explosion_picture(radius) as f32;
        let source = Rect::new(picture * size, 0.0, size, size);
        view.sprite(texture, robot.x, robot.y, radius * 2.0, (Some(source), 0.0));
    }
}

/// Draws white `text` of size `size` at window position (`x`, `y`) over a
/// dark shadow one pixel down and right (FR-23).
fn shadowed_text(text: &str, x: f32, y: f32, size: f32) {
    draw_text(text, x + 1.0, y + 1.0, size, DARK);
    draw_text(text, x, y, size, WHITE);
}

/// Draws the seed, the clock, the robot lines and the banner (FR-17 to
/// FR-19). `files` are the Lua paths by robot.
fn draw_texts(game: &Match, seed: u64, files: &[String]) {
    let top = format!("seed {seed}  {}", hud::time_left(game.frames()));
    shadowed_text(&top, 8.0, TEXT_SIZE, TEXT_SIZE);
    let mut y = TEXT_SIZE;
    for (robot, path) in game.robots().iter().zip(files) {
        y += TEXT_SIZE;
        let hp = robot.is_alive().then_some(robot.hp);
        let line = hud::robot_line(robot.id, path, hp);
        shadowed_text(&line, 8.0, y, TEXT_SIZE);
    }
    let player_alive = game.robots().first().is_some_and(Robot::is_alive);
    if let Some(banner) = hud::banner(game.result(), player_alive) {
        let size = measure_text(banner, None, BANNER_SIZE, 1.0);
        let x = (screen_width() - size.width) / 2.0;
        let y = (screen_height() + size.height) / 2.0;
        shadowed_text(banner, x, y, f32::from(BANNER_SIZE));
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
