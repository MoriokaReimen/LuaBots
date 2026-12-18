//! `luabots`: the game window with the Welcome Page, the Code editor screen
//! and live matches (see `specs/game-window/requirement.md` and
//! `specs/code-editor/requirement.md`).
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod cards;

use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Parser;
use luabots::arena::{self, FIELD_HEIGHT, FIELD_WIDTH, ROBOT_RADIUS};
use luabots::battle::{BulletKind, FRAME_SECONDS, Match, Robot, START_HP, VIEW_RADIUS};
use luabots::script::Script;
use luabots::{editor, hud};
use macroquad::prelude::*;
use macroquad::ui::widgets::Editbox;
use macroquad::ui::{Skin, hash, root_ui};

/// Height of the seed and clock line, in field units (FR-17).
const TEXT_SIZE: f64 = 24.0;
/// Text size of the banner.
const BANNER_SIZE: u16 = 96;

/// File name and built-in Lua code of each robot in ID order (FR-29). The
/// first entry is the player's template; a match uses the editor's code
/// instead.
const BOTS: [(&str, &str); 4] = [
    (editor::FILE_NAME, editor::TEMPLATE),
    ("hunter.lua", include_str!("../bots/hunter.lua")),
    ("patrol.lua", include_str!("../bots/patrol.lua")),
    ("sitting-duck.lua", include_str!("../bots/sitting-duck.lua")),
];

/// Opens the game window: write a robot in Lua and fight three built-in robots.
#[derive(Parser)]
struct Args {
    /// Seed of the generated arena and of `math.random` (default: the clock).
    #[arg(long, value_name = "N")]
    seed: Option<u64>,
}

/// Dark color of the text shadows and obstacle outlines.
const DARK: Color = Color::new(0.08, 0.08, 0.1, 1.0);
/// Fill color of a button, and of one under the mouse.
const BUTTON: Color = Color::new(0.2, 0.22, 0.3, 1.0);
const BUTTON_HOT: Color = Color::new(0.3, 0.36, 0.55, 1.0);
/// Background and text color of the edit area (Code editor FR-1).
const EDIT_BACK: Color = Color::new(0.1, 0.11, 0.14, 1.0);
const EDIT_TEXT: Color = Color::new(0.88, 0.9, 0.92, 1.0);
/// Text size of the Code editor screen, in field units.
const EDITOR_TEXT: f32 = 28.0;

/// The color of robot `id` in view circles and status cards: blue for the
/// player (robot 1), red for every enemy (FR-31, FR-37).
fn team_color(id: u32) -> Color {
    if id == 1 {
        Color::new(0.25, 0.55, 1.0, 1.0)
    } else {
        Color::new(1.0, 0.3, 0.25, 1.0)
    }
}

/// The sprites, built into the binary and scaled without smoothing (FR-22).
struct Sprites {
    player: Texture2D,
    enemy: Texture2D,
    floor: Texture2D,
    rock: Texture2D,
    hill: Texture2D,
    welcome: Texture2D,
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
            rock: sprite(include_bytes!("../assets/rock.png")),
            hill: sprite(include_bytes!("../assets/hill.png")),
            welcome: sprite(include_bytes!("../assets/welcome.png")),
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
    let seed = Args::parse().seed.unwrap_or_else(clock_seed);
    println!("seed: {seed}");
    let conf = Conf {
        window_title: "LuaBots".to_string(),
        window_width: FIELD_WIDTH as i32,
        window_height: FIELD_HEIGHT as i32,
        window_resizable: true,
        ..Default::default()
    };
    // What `#[macroquad::main]` expands to; called here so that the window
    // opens only after the arguments are checked and the seed is printed
    // (FR-1, FR-5).
    macroquad::Window::from_config(conf, run(seed));
    ExitCode::SUCCESS
}

/// A seed from the system clock (FR-4): nanoseconds since the Unix epoch.
fn clock_seed() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |time| time.as_nanos() as u64)
}

/// The screen the window shows (FR-24).
enum Screen {
    Welcome,
    Editor,
    Match(Playing),
}

/// A match on screen and its clock.
struct Playing {
    game: Match,
    /// Real time not yet turned into match frames, in seconds (FR-10).
    pending: f64,
    /// 0.05 s ticks since the match ended; they let explosions finish (FR-16).
    ticks_after_end: u32,
}

impl Playing {
    /// Starts a new match (FR-29): `player` is the loaded code of robot 1,
    /// the enemies are the built-in robots, and the arena is the one of
    /// `seed` (FR-6).
    ///
    /// Returns the load message of the first enemy whose code fails to load.
    fn start(player: Script, seed: u64) -> Result<Self, String> {
        let enemies = (2..)
            .zip(&BOTS[1..])
            .map(|(id, (name, code))| Script::from_source(name, code, seed, id));
        let scripts = std::iter::once(Ok(player))
            .chain(enemies)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Self {
            game: Match::new(scripts, arena::generate(seed, BOTS.len())),
            pending: 0.0,
            ticks_after_end: 0,
        })
    }

    /// Advances the match by `seconds` of real time: one frame per 0.05
    /// seconds (FR-10). Runtime errors of the robots go to stderr (FR-7).
    fn advance(&mut self, seconds: f32) {
        self.pending += f64::from(seconds);
        while self.pending >= FRAME_SECONDS {
            self.pending -= FRAME_SECONDS;
            if self.game.result().is_some() {
                self.ticks_after_end = self.ticks_after_end.saturating_add(1);
            }
            for line in self.game.step() {
                eprintln!("{line}");
            }
        }
    }
}

/// Shows the screens until the player leaves the game (FR-24, FR-27).
/// `seed` is the seed of every match of this run.
async fn run(seed: u64) {
    let sprites = Sprites::load();
    // Lives across the screens and matches (Code editor FR-3 to FR-5).
    let mut code = Code {
        text: editor::start_code(Path::new(".")),
        status: String::new(),
    };
    let mut screen = Some(Screen::Welcome);
    while let Some(current) = screen {
        clear_background(BLACK);
        screen = match current {
            Screen::Welcome => welcome(&sprites.welcome),
            Screen::Editor => code.screen(seed),
            Screen::Match(playing) => play(playing, seed, &sprites),
        };
        next_frame().await;
    }
}

/// Draws the Welcome Page with its background `picture` (FR-25) and returns
/// the next screen, `None` to end the command (FR-26, FR-27).
fn welcome(picture: &Texture2D) -> Option<Screen> {
    let scale = (screen_width() / picture.width()).min(screen_height() / picture.height());
    let (width, height) = (picture.width() * scale, picture.height() * scale);
    let (center, top) = (screen_width() / 2.0, (screen_height() - height) / 2.0);
    let params = DrawTextureParams {
        dest_size: Some(vec2(width, height)),
        ..Default::default()
    };
    draw_texture_ex(picture, center - width / 2.0, top, WHITE, params);
    centered_text("LuaBots", center, top + height / 6.0, 40.0 * scale);
    let start = button("Start Game", center, top + height * 0.75, 16.0 * scale);
    if is_key_pressed(KeyCode::Escape) {
        None
    } else if start || is_key_pressed(KeyCode::Enter) {
        Some(Screen::Editor)
    } else {
        Some(Screen::Welcome)
    }
}

/// The player's code and the status line of the Code editor (Code editor
/// FR-3, FR-5).
struct Code {
    text: String,
    status: String,
}

impl Code {
    /// Draws the Code editor screen (Code editor FR-1, FR-2) and returns the
    /// next screen, `None` to end the command (FR-27). `seed` is the seed of
    /// the run.
    fn screen(&mut self, seed: u64) -> Option<Screen> {
        let size = EDITOR_TEXT * View::current().scale;
        let row = size * 3.0;
        let labels = ["Build", "Save", "Load", "Play"];
        let clicked = (0u8..)
            .zip(labels)
            .map(|(n, label)| button(label, size * (4.0 + 7.0 * f32::from(n)), row / 2.0, size))
            .position(|clicked| clicked);
        let area = vec2(screen_width(), screen_height() - row - size * 2.0);
        edit_area(&mut self.text, vec2(0.0, row), area, size);
        draw_text(
            &self.status,
            size / 2.0,
            screen_height() - size / 2.0,
            size,
            WHITE,
        );
        if is_key_pressed(KeyCode::Escape) {
            return None;
        }
        let dir = Path::new(".");
        match clicked {
            Some(0) => self.status = build_status(editor::build(&self.text, seed).map(drop)),
            Some(1) => self.status = editor::save(dir, &self.text),
            Some(2) => self.load(dir),
            Some(3) => return Some(self.play(seed)),
            _ => {}
        }
        Some(Screen::Editor)
    }

    /// `Load` (Code editor FR-8): the code stays when the file cannot be read.
    fn load(&mut self, dir: &Path) {
        self.status = match editor::load(dir) {
            Ok(text) => {
                self.text = text;
                editor::LOADED.to_string()
            }
            Err(message) => message,
        };
    }

    /// `Play` (Code editor FR-9): the match with the built code, or the
    /// Code editor with the failure message in the status line.
    fn play(&mut self, seed: u64) -> Screen {
        let built = editor::build(&self.text, seed);
        match built.and_then(|player| Playing::start(player, seed)) {
            Ok(playing) => {
                self.status = editor::BUILD_OK.to_string();
                Screen::Match(playing)
            }
            Err(message) => {
                self.status = message;
                Screen::Editor
            }
        }
    }
}

/// The status line of a build `result` (Code editor FR-6).
fn build_status(result: Result<(), String>) -> String {
    result.map_or_else(|message| message, |()| editor::BUILD_OK.to_string())
}

/// Draws the edit area at window position `pos` with window size `size`
/// and lets the player edit `text` in it, in a text of size `font_size`
/// (Code editor FR-2).
fn edit_area(text: &mut String, pos: Vec2, size: Vec2, font_size: f32) {
    let mut ui = root_ui();
    let style = ui
        .style_builder()
        .font_size(font_size as u16)
        .text_color(EDIT_TEXT)
        .color(EDIT_BACK)
        .color_hovered(EDIT_BACK)
        .color_clicked(EDIT_BACK)
        .color_inactive(EDIT_BACK)
        .color_selected(BUTTON_HOT)
        .build();
    let skin = Skin {
        editbox_style: style,
        scroll_width: font_size,
        ..ui.default_skin()
    };
    let id = hash!();
    // The edit area is the only thing that takes keys, so it always has the
    // keyboard: a click on a button must not take it away.
    ui.set_input_focus(id);
    ui.push_skin(&skin);
    Editbox::new(id, size).position(pos).ui(&mut ui, text);
    ui.pop_skin();
}

/// Advances and draws the match `playing` (FR-10, FR-11, FR-21) and returns
/// the next screen: the Code editor once Escape is pressed (FR-27).
fn play(mut playing: Playing, seed: u64, sprites: &Sprites) -> Option<Screen> {
    if is_key_pressed(KeyCode::Escape) {
        return Some(Screen::Editor);
    }
    playing.advance(get_frame_time());
    let game = &playing.game;
    let view = View::current();
    draw_field(game, sprites, &view);
    draw_view_circles(game, &view);
    // Texts and cards go between the field and the units (FR-21).
    cards::draw(game, &BOTS.map(|(name, _)| name), &view);
    draw_texts(game, seed, &view);
    let frames = game.frames().saturating_add(playing.ticks_after_end);
    draw_units(game, frames, sprites, &view);
    Some(Screen::Match(playing))
}

/// Draws a button with `label` in a text of size `size`, centered on the
/// window point (`x`, `y`). Returns whether it was clicked in this frame.
fn button(label: &str, x: f32, y: f32, size: f32) -> bool {
    let width = measure_text(label, None, size as u16, 1.0).width + size * 2.0;
    let rect = Rect::new(x - width / 2.0, y - size, width, size * 2.0);
    let hot = rect.contains(mouse_position().into());
    let fill = if hot { BUTTON_HOT } else { BUTTON };
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, fill);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, WHITE);
    centered_text(label, x, y, size);
    hot && is_mouse_button_pressed(MouseButton::Left)
}

/// Draws white shadowed `text` of size `size` centered on the window point
/// (`x`, `y`).
fn centered_text(text: &str, x: f32, y: f32, size: f32) {
    let dims = measure_text(text, None, size as u16, 1.0);
    let baseline = y - dims.height / 2.0 + dims.offset_y;
    shadowed_text(text, x - dims.width / 2.0, baseline, size, WHITE);
}

/// Draws the field background with its obstacles (FR-12).
fn draw_field(game: &Match, sprites: &Sprites, view: &View) {
    view.tiles(&sprites.floor, 0.0, 0.0, FIELD_WIDTH, FIELD_HEIGHT);
    for o in game.obstacles() {
        let texture = if hud::is_hill(o.width, o.height) {
            &sprites.hill
        } else {
            &sprites.rock
        };
        view.tiles(texture, o.x, o.y, o.width, o.height);
        let (x, y) = view.point(o.x, o.y);
        draw_rectangle_lines(x, y, view.len(o.width), view.len(o.height), 2.0, DARK);
    }
}

/// Draws the view circle of every living robot, then black bars over the
/// window outside the field, so that no circle shows there (FR-37).
fn draw_view_circles(game: &Match, view: &View) {
    let radius = view.len(VIEW_RADIUS);
    for robot in game.robots().iter().filter(|robot| robot.is_alive()) {
        let (x, y) = view.point(robot.x, robot.y);
        let color = team_color(robot.id);
        // 96 sides: `draw_circle` has only 20, which shows at this size.
        draw_poly(x, y, 96, radius, 0.0, Color { a: 0.08, ..color });
        draw_poly_lines(x, y, 96, radius, 0.0, 2.0, Color { a: 0.5, ..color });
    }
    let (width, height) = (screen_width(), screen_height());
    draw_rectangle(0.0, 0.0, view.left, height, BLACK);
    draw_rectangle(width - view.left, 0.0, view.left, height, BLACK);
    draw_rectangle(0.0, 0.0, width, view.top, BLACK);
    draw_rectangle(0.0, height - view.top, width, view.top, BLACK);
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
    shadowed_text(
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
fn draw_explosion(robot: &Robot, radius: Option<f64>, texture: &Texture2D, view: &View) {
    if let Some(radius) = radius {
        // `explosion.png` is a row of square pictures as high as the file.
        let size = texture.height();
        let picture = hud::explosion_picture(radius) as f32;
        let source = Rect::new(picture * size, 0.0, size, size);
        view.sprite(texture, robot.x, robot.y, radius * 2.0, (Some(source), 0.0));
    }
}

/// Draws `text` of size `size` in `color` at window position (`x`, `y`)
/// over a dark shadow one pixel down and right (FR-23). The shadow is as
/// opaque as `color`.
fn shadowed_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    draw_text(text, x + 1.0, y + 1.0, size, Color { a: color.a, ..DARK });
    draw_text(text, x, y, size, color);
}

/// Draws the seed and the clock in the field's top-left corner and the
/// banner in the middle of the window (FR-17, FR-19).
fn draw_texts(game: &Match, seed: u64, view: &View) {
    let top = format!("seed {seed}  {}", hud::time_left(game.frames()));
    let (x, y) = view.point(8.0, TEXT_SIZE);
    shadowed_text(&top, x, y, view.len(TEXT_SIZE), WHITE);
    let player_alive = game.robots().first().is_some_and(Robot::is_alive);
    if let Some(banner) = hud::banner(game.result(), player_alive) {
        let size = measure_text(banner, None, BANNER_SIZE, 1.0);
        let x = (screen_width() - size.width) / 2.0;
        let y = (screen_height() + size.height) / 2.0;
        shadowed_text(banner, x, y, f32::from(BANNER_SIZE), WHITE);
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
