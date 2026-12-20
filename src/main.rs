//! `luabots`: the game window with the Welcome Page, the Code editor screen
//! and live matches (see `specs/game-window/requirement.md` and
//! `specs/code-editor/requirement.md`).
#![warn(missing_docs)]
#![forbid(unsafe_code)]

mod cards;
mod edit_area;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::Parser;
use luabots::arena::{self, FIELD_HEIGHT, FIELD_WIDTH, ROBOT_RADIUS};
use luabots::battle::{
    BulletKind, FRAME_SECONDS, Impact, Match, Robot, START_HP, Shot, VIEW_RADIUS,
};
use luabots::script::Script;
use luabots::{editor, hud};
use macroquad::miniquad::date;
use macroquad::prelude::*;

use crate::edit_area::EditArea;

/// Height of the clock, in field units (FR-17).
const TEXT_SIZE: f64 = 36.0;
/// Height of the seed line, in field units (FR-17).
const SEED_SIZE: f64 = 20.0;
/// Text size of the banner, in field units.
const BANNER_SIZE: f64 = 96.0;

/// File name and built-in Lua code of each robot in ID order (FR-29). The
/// first entry is the player's template; a match uses the editor's code
/// instead.
const BOTS: [(&str, &str); 16] = {
    let [a, b, c, d, e, f, g, h, i, j, k, l, m] = ENEMIES;
    let player = (editor::FILE_NAME, editor::TEMPLATE);
    [player, a, b, c, d, e, f, g, h, i, j, k, l, m, a, b]
};

/// The thirteen enemy files: IDs 2 to 14 use one each, and IDs 15 and 16 the
/// first two again (FR-29).
const ENEMIES: [(&str, &str); 13] = [
    ("hunter.lua", include_str!("../bots/hunter.lua")),
    ("patrol.lua", include_str!("../bots/patrol.lua")),
    ("sitting-duck.lua", include_str!("../bots/sitting-duck.lua")),
    ("ace.lua", include_str!("../bots/ace.lua")),
    ("combat.lua", include_str!("../bots/combat.lua")),
    ("brawler.lua", include_str!("../bots/brawler.lua")),
    ("sniper.lua", include_str!("../bots/sniper.lua")),
    ("rocketeer.lua", include_str!("../bots/rocketeer.lua")),
    ("turtle.lua", include_str!("../bots/turtle.lua")),
    ("skirmisher.lua", include_str!("../bots/skirmisher.lua")),
    ("phantom.lua", include_str!("../bots/phantom.lua")),
    ("berserker.lua", include_str!("../bots/berserker.lua")),
    ("vulture.lua", include_str!("../bots/vulture.lua")),
];

/// Opens the game window: write a robot in Lua and fight fifteen built-in robots.
#[derive(Parser)]
struct Args {
    /// Seed of the arena and of `math.random` in every match (default: a new
    /// one from the clock for each match).
    #[arg(long, value_name = "N")]
    seed: Option<u64>,
}

/// Dark color of the text shadows and obstacle outlines.
const DARK: Color = Color::new(0.08, 0.08, 0.1, 1.0);
/// Fill color of a button, and of one under the mouse.
const BUTTON: Color = Color::new(0.06, 0.12, 0.3, 1.0);
const BUTTON_HOT: Color = Color::new(0.3, 0.36, 0.55, 1.0);
/// Color of the panel outlines and of the lines around the edit area
/// (FR-44, FR-47).
const CYAN: Color = Color::new(0.2, 0.9, 0.95, 1.0);
/// Text size of the Code editor screen, in field units (FR-46).
const EDITOR_TEXT: f32 = 42.0;

thread_local! {
    /// Orbitron Bold, the font of every text outside the edit area (FR-43).
    /// Loaded at its first use, which needs the window to be open.
    static FONT: Font = load_ttf_font_from_bytes(include_bytes!("../assets/Orbitron-Bold.ttf"))
        // The file is built into the binary and is a valid TrueType font.
        .expect("built-in font");
}

/// The color of robot `id` in view circles and status cards: blue for the
/// player (robot 1), red for every enemy (FR-31, FR-37).
fn team_color(id: u32) -> Color {
    if id == 1 {
        Color::new(0.25, 0.55, 1.0, 1.0)
    } else {
        Color::new(1.0, 0.3, 0.25, 1.0)
    }
}

/// The sprites, built into the binary and each with its smaller levels (FR-22).
struct Sprites {
    player: Picture,
    enemy: Picture,
    turret_player: Picture,
    turret_enemy: Picture,
    flash: Picture,
    blast: Picture,
    spark: Picture,
    flame: Picture,
    floor: Picture,
    rock: Picture,
    hill: Picture,
    welcome: Picture,
    shell: Picture,
    round: Picture,
    missile: Picture,
    shield: Picture,
    slash: Picture,
    explosion: Picture,
    pack: Picture,
}

impl Sprites {
    /// Loads every sprite; needs the window to be open.
    fn load() -> Self {
        Self {
            player: sprite(include_bytes!("../assets/robot-player.png")),
            enemy: sprite(include_bytes!("../assets/robot-enemy.png")),
            turret_player: sprite(include_bytes!("../assets/turret-player.png")),
            turret_enemy: sprite(include_bytes!("../assets/turret-enemy.png")),
            flash: sprite(include_bytes!("../assets/flash.png")),
            blast: sprite(include_bytes!("../assets/blast.png")),
            spark: sprite(include_bytes!("../assets/spark.png")),
            flame: sprite(include_bytes!("../assets/flame.png")),
            floor: sprite(include_bytes!("../assets/floor.png")),
            rock: sprite(include_bytes!("../assets/rock.png")),
            hill: sprite(include_bytes!("../assets/hill.png")),
            welcome: sprite(include_bytes!("../assets/welcome.png")),
            shell: sprite(include_bytes!("../assets/shell.png")),
            round: sprite(include_bytes!("../assets/round.png")),
            missile: sprite(include_bytes!("../assets/missile.png")),
            shield: sprite(include_bytes!("../assets/shield.png")),
            slash: sprite(include_bytes!("../assets/slash.png")),
            explosion: sprite(include_bytes!("../assets/explosion.png")),
            pack: sprite(include_bytes!("../assets/pack.png")),
        }
    }
}

/// One picture in its levels 0 to 3 (FR-22): level 0 is the PNG file and
/// each next level has half the width and height of the one before.
struct Picture([Texture2D; 4]);

impl Picture {
    /// The level to draw a part of this picture from: the part is `pixels`
    /// wide at level 0 and `on_screen` pixels wide in the window.
    fn level(&self, pixels: f32, on_screen: f32) -> &Texture2D {
        &self.0[hud::picture_level(pixels.into(), on_screen.into())]
    }
}

/// The levels of the PNG file `bytes`, scaled with smoothing (FR-22).
fn sprite(bytes: &[u8]) -> Picture {
    // The file is built into the binary and is a valid PNG picture.
    let image = Image::from_file_with_format(bytes, None).expect("built-in picture");
    let (mut width, mut height, mut rgba) = (image.width, image.height, image.bytes);
    Picture(std::array::from_fn(|level| {
        if level > 0 {
            rgba = hud::halve(width.into(), height.into(), &rgba);
            (width, height) = (width / 2, height / 2);
        }
        let texture = Texture2D::from_rgba8(width, height, &rgba);
        texture.set_filter(FilterMode::Linear);
        texture
    }))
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

    /// Draws `picture` as a square of field side `side` centered on the
    /// field point (`x`, `y`). `part` is the index of the drawn picture when
    /// the file is a row of square pictures as high as the file (all of the
    /// file when `None`) and the rotation in radians.
    fn sprite(&self, picture: &Picture, x: f64, y: f64, side: f64, part: (Option<usize>, f32)) {
        let (x, y) = self.point(x, y);
        let side = self.len(side);
        let whole = &picture.0[0];
        let pixels = part.0.map_or(whole.width(), |_| whole.height());
        let texture = picture.level(pixels, side);
        let params = DrawTextureParams {
            dest_size: Some(vec2(side, side)),
            source: part.0.map(|index| row_picture(texture, index)),
            rotation: part.1,
            ..Default::default()
        };
        draw_texture_ex(texture, x - side / 2.0, y - side / 2.0, WHITE, params);
    }

    /// Covers the field rectangle at (`x`, `y`) of size `width` × `height`
    /// with `picture`, drawn as a square of field side `tile` whatever its
    /// pixel size is, repeated from the top-left corner and cut at the right
    /// and bottom edges (FR-12).
    fn tiles(&self, picture: &Picture, tile: f64, (x, y): (f64, f64), (width, height): (f64, f64)) {
        let texture = picture.level(picture.0[0].width(), self.len(tile));
        // Texture pixels per field unit, so a cut tile shows the matching part.
        let (px_w, px_h) = (
            f64::from(texture.width()) / tile,
            f64::from(texture.height()) / tile,
        );
        let mut dy = 0.0;
        while dy < height {
            let h = tile.min(height - dy);
            let mut dx = 0.0;
            while dx < width {
                let w = tile.min(width - dx);
                let (left, top) = self.point(x + dx, y + dy);
                let params = DrawTextureParams {
                    dest_size: Some(vec2(self.len(w), self.len(h))),
                    source: Some(Rect::new(0.0, 0.0, (w * px_w) as f32, (h * px_h) as f32)),
                    ..Default::default()
                };
                draw_texture_ex(texture, left, top, WHITE, params);
                dx += tile;
            }
            dy += tile;
        }
    }
}

fn main() -> ExitCode {
    let fixed = Args::parse().seed;
    let seed = next_seed(fixed, date::now());
    println!("seed: {seed}");
    let conf = Conf {
        window_title: "LuaBots".to_string(),
        window_width: (hud::PANEL_WIDTH + FIELD_WIDTH) as i32,
        window_height: FIELD_HEIGHT as i32,
        window_resizable: true,
        ..Default::default()
    };
    // What `#[macroquad::main]` expands to; called here so that the window
    // opens only after the arguments are checked and the seed is printed
    // (FR-1, FR-5).
    macroquad::Window::from_config(conf, run(fixed, seed));
    ExitCode::SUCCESS
}

/// The seed of the next match (FR-4, FR-6, FR-73): `fixed`, the value of
/// `--seed`, or the one made from the time `seconds` after the Unix epoch.
fn next_seed(fixed: Option<u64>, seconds: f64) -> u64 {
    fixed.unwrap_or_else(|| seed_at(seconds))
}

/// The seed made from the time `seconds` after the Unix epoch (FR-4, Web
/// version FR-4): the time in nanoseconds, 0 for a time before the epoch.
fn seed_at(seconds: f64) -> u64 {
    (seconds * 1e9) as u64
}

/// Whether Escape ends the command in this frame (FR-27); a web page has
/// nothing to end (Web version FR-8).
fn escape_ends() -> bool {
    !cfg!(target_arch = "wasm32") && is_key_pressed(KeyCode::Escape)
}

/// The screen the window shows (FR-24).
enum Screen {
    Welcome,
    Editor,
    Match(Box<Playing>),
}

/// A match on screen and its clock.
struct Playing {
    game: Match,
    /// Real time not yet turned into match frames, in seconds (FR-10).
    pending: f64,
    /// 0.05 s ticks since the match ended; they let explosions finish (FR-16).
    ticks_after_end: u32,
    /// The shots still showing a muzzle flash, each with the index of the
    /// frame in which it was fired (FR-39).
    shots: Vec<(u32, Shot)>,
    /// The impacts still shown, each with the index of the frame in which
    /// the bullet stopped (FR-40).
    impacts: Vec<(u32, Impact)>,
    /// The strikes still shown: the index of the frame of the strike and the
    /// ID of the robot that struck (FR-51).
    strikes: Vec<(u32, u32)>,
    /// The distance each robot has walked in this match, in the order of
    /// the match's robots (FR-49).
    walked: Vec<f64>,
    /// Real time since the banner of FR-19 first appeared in this match, in
    /// seconds (FR-65).
    banner_seconds: f64,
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
            shots: Vec::new(),
            impacts: Vec::new(),
            strikes: Vec::new(),
            walked: vec![0.0; BOTS.len()],
            banner_seconds: 0.0,
        })
    }

    /// Advances the match by `seconds` of real time: one frame per 0.05
    /// seconds (FR-10). Runtime errors of the robots go to stderr (FR-7).
    fn advance(&mut self, seconds: f32) {
        self.pending += f64::from(seconds);
        while self.pending >= FRAME_SECONDS {
            self.pending -= FRAME_SECONDS;
            let ended = self.game.result().is_some();
            if ended {
                self.ticks_after_end = self.ticks_after_end.saturating_add(1);
            }
            let before = self.centers();
            for line in self.game.step() {
                eprintln!("{line}");
            }
            let after = self.centers();
            hud::add_walked(&mut self.walked, &before, &after);
            if !ended {
                self.collect_events();
            }
        }
    }

    /// The centers of the robots, in the order of the match's robots.
    fn centers(&self) -> Vec<(f64, f64)> {
        let robots = self.game.robots().iter();
        robots.map(|robot| (robot.x, robot.y)).collect()
    }

    /// Remembers the shots, impacts and strikes of the frame just simulated
    /// and drops those whose effect is over (FR-38 to FR-40, FR-51).
    fn collect_events(&mut self) {
        let frames = self.game.frames();
        let frame = frames.saturating_sub(1);
        let events = self.game.events();
        self.shots
            .extend(events.shots.iter().map(|shot| (frame, shot.clone())));
        self.impacts
            .extend(events.impacts.iter().map(|hit| (frame, hit.clone())));
        self.strikes
            .extend(events.strikes.iter().map(|id| (frame, *id)));
        self.shots.retain(|(at, _)| hud::flash_shown(frames, *at));
        self.strikes
            .retain(|(at, _)| hud::impact_picture(frames, *at).is_some());
        self.impacts
            .retain(|(at, _)| hud::impact_picture(frames, *at).is_some());
    }

    /// Number of 0.05 s ticks since the match started; it keeps counting
    /// after the match ends so that explosions, flashes and impacts finish
    /// (FR-16, FR-42).
    fn ticks(&self) -> u32 {
        self.game.frames().saturating_add(self.ticks_after_end)
    }
}

/// Shows the screens until the player leaves the game (FR-24, FR-27).
/// `fixed` is the value of `--seed` and `seed` the seed of the first match.
async fn run(fixed: Option<u64>, mut seed: u64) {
    let sprites = Sprites::load();
    // Lives across the screens and matches (Code editor FR-3 to FR-5).
    let mut code = Code {
        area: EditArea::new(&editor::start_code(Path::new("."))),
        file: PathBuf::from(editor::FILE_NAME),
        status: String::new(),
        guide: EditArea::new(editor::GUIDE),
        show_guide: false,
    };
    let mut screen = Some(Screen::Welcome);
    while let Some(current) = screen {
        clear_background(BLACK);
        // In every frame: keys of the other screens must not reach the code.
        code.area.poll();
        // The guide takes no keys, but macroquad keeps them until polled.
        code.guide.poll();
        screen = match current {
            Screen::Welcome => welcome(&sprites.welcome),
            Screen::Editor => code.screen(seed),
            Screen::Match(playing) => {
                let next = play(playing, seed, &sprites);
                if matches!(next, Some(Screen::Editor)) {
                    seed = next_seed(fixed, date::now());
                }
                next
            }
        };
        next_frame().await;
    }
}

/// Draws the Welcome Page with its background `picture` (FR-25) and returns
/// the next screen, `None` to end the command (FR-26, FR-27).
fn welcome(picture: &Picture) -> Option<Screen> {
    // The logical size 320 × 240 gives the scale, whatever the pixel size is.
    let scale = (screen_width() / 320.0).min(screen_height() / 240.0);
    let (width, height) = (320.0 * scale, 240.0 * scale);
    let (center, top) = (screen_width() / 2.0, (screen_height() - height) / 2.0);
    let params = DrawTextureParams {
        dest_size: Some(vec2(width, height)),
        ..Default::default()
    };
    let texture = picture.level(picture.0[0].width(), width);
    draw_texture_ex(texture, center - width / 2.0, top, WHITE, params);
    centered_text("LuaBots", center, top + height / 6.0, 40.0 * scale);
    let start = button("Start Game", center, top + height * 0.75, 16.0 * scale);
    if escape_ends() {
        None
    } else if start || is_key_pressed(KeyCode::Enter) {
        Some(Screen::Editor)
    } else {
        Some(Screen::Welcome)
    }
}

/// The player's code, its file and the status line of the Code editor (Code
/// editor FR-3, FR-5).
struct Code {
    area: EditArea,
    /// The file `Save` writes to: the one `Load` read last (FR-7, FR-8). In a
    /// browser only its name, which `Save` suggests (Web version FR-5).
    file: PathBuf,
    status: String,
    /// The guide and whether it is shown (Code editor FR-22, FR-28).
    guide: EditArea,
    show_guide: bool,
}

impl Code {
    /// Draws the Code editor screen (Code editor FR-1, FR-2) and returns the
    /// next screen, `None` to end the command (FR-27). `seed` is the seed of
    /// the next match.
    fn screen(&mut self, seed: u64) -> Option<Screen> {
        let size = EDITOR_TEXT * View::current().scale;
        let row = size * 3.0;
        let labels = ["Build", "Save", "Load", "Play", "Docs"];
        let clicked = (0u8..)
            .zip(labels)
            .map(|(n, label)| button(label, size * (4.0 + 7.0 * f32::from(n)), row / 2.0, size))
            .position(|clicked| clicked);
        let height = screen_height() - row - size * 2.0;
        self.panes(Rect::new(0.0, row, screen_width(), height), size);
        // FR-47: one line directly above the edit area and one directly below.
        draw_rectangle(0.0, row - 2.0, screen_width(), 2.0, CYAN);
        draw_rectangle(0.0, row + height, screen_width(), 2.0, CYAN);
        let baseline = screen_height() - size / 2.0;
        shadowed_text(&self.status, size / 2.0, baseline, size, WHITE);
        if escape_ends() {
            return None;
        }
        #[cfg(target_arch = "wasm32")]
        self.answer();
        match clicked {
            Some(0) => {
                self.status = build_status(editor::build(self.area.buffer.text(), seed).map(drop))
            }
            Some(1) => self.save(),
            Some(2) => self.load(pick_file()),
            Some(3) => return Some(self.play(seed)),
            Some(4) => self.show_guide = !self.show_guide,
            _ => {}
        }
        Some(Screen::Editor)
    }

    /// Draws the edit area in the window rectangle `place`, in a text of size
    /// `size`; while the guide is shown, the edit area has the left half and
    /// the guide the right half (Code editor FR-23).
    fn panes(&mut self, place: Rect, size: f32) {
        if !self.show_guide {
            return self.area.frame(place, size);
        }
        let half = place.w / 2.0;
        self.area.frame(Rect { w: half, ..place }, size);
        // After the code: covers a selection that is wider than its half.
        let right = Rect::new(place.x + half, place.y, half, place.h);
        self.guide.read_only_frame(right, size);
        draw_rectangle(right.x - 1.0, place.y, 2.0, place.h, CYAN);
    }

    /// `Save` (Code editor FR-7).
    #[cfg(not(target_arch = "wasm32"))]
    fn save(&mut self) {
        self.status = editor::save(&self.file, self.area.buffer.text());
    }

    /// `Save` (Web version FR-5): only opens the dialog, see [`Code::answer`].
    #[cfg(target_arch = "wasm32")]
    fn save(&mut self) {
        luabots_web::save(&self.file, self.area.buffer.text());
    }

    /// Ends the `Save` or `Load` whose dialog the player has answered since
    /// the last frame (Web version FR-5, FR-6 and FR-13).
    #[cfg(target_arch = "wasm32")]
    fn answer(&mut self) {
        match luabots_web::answer() {
            Some((path, luabots_web::Answer::Saved(result))) => {
                let written = result.is_ok();
                self.status = editor::saved(&path, result);
                if written {
                    self.file = path;
                }
            }
            Some((path, luabots_web::Answer::Opened)) => self.load(Some(path)),
            None => {}
        }
    }

    /// `Load` (Code editor FR-8, FR-20, FR-21): reads the file `path` chosen
    /// in the dialog; nothing changes on cancel (`None`), and the code and the
    /// file stay when the chosen file cannot be read.
    fn load(&mut self, path: Option<PathBuf>) {
        let Some(path) = path else {
            return;
        };
        self.status = match editor::load(&path) {
            Ok(text) => {
                self.area.load(&text);
                self.file = path;
                editor::loaded(&self.file)
            }
            Err(message) => message,
        };
    }

    /// `Play` (Code editor FR-9): the match with the built code, or the
    /// Code editor with the failure message in the status line.
    fn play(&mut self, seed: u64) -> Screen {
        let built = editor::build(self.area.buffer.text(), seed);
        match built.and_then(|player| Playing::start(player, seed)) {
            Ok(playing) => {
                let playing = Box::new(playing);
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

/// The file chosen in the dialog of `Load` (Code editor FR-20), `None` on
/// cancel.
#[cfg(not(target_arch = "wasm32"))]
fn pick_file() -> Option<PathBuf> {
    // Absolute, because the dialog may not resolve `.` from this process.
    let start = std::env::current_dir().unwrap_or_default();
    let dialog = rfd::FileDialog::new()
        .add_filter("Lua", &["lua"])
        .set_directory(start);
    dialog.pick_file()
}

/// Opens the dialog of `Load` (Web version FR-6); always `None`, because the
/// chosen file comes in a later frame, see [`Code::answer`].
#[cfg(target_arch = "wasm32")]
fn pick_file() -> Option<PathBuf> {
    luabots_web::open();
    None
}

/// The status line of a build `result` (Code editor FR-6).
fn build_status(result: Result<(), String>) -> String {
    result.map_or_else(|message| message, |()| editor::BUILD_OK.to_string())
}

/// Advances and draws the match `playing` (FR-10, FR-11, FR-21) and returns
/// the next screen: the Code editor once Escape is pressed (FR-27) or the
/// question below the banner is answered or has run out (FR-66, FR-67).
fn play(mut playing: Box<Playing>, seed: u64, sprites: &Sprites) -> Option<Screen> {
    if is_key_pressed(KeyCode::Escape) {
        return Some(Screen::Editor);
    }
    playing.advance(get_frame_time());
    let game = &playing.game;
    let view = View::current();
    draw_field(game, sprites, &view);
    draw_view_circles(game, &view);
    draw_side_panel(&view);
    // The banner goes between the field and the units (FR-21).
    cards::draw(game, &BOTS.map(|(name, _)| name), &view);
    draw_texts(game, seed, &view);
    draw_units(&playing, sprites, &view);
    if banner(&playing.game).is_some() && back_to_editor(&mut playing, &view) {
        return Some(Screen::Editor);
    }
    Some(Screen::Match(playing))
}

/// The banner of the match `game` (FR-19), `None` when none is shown.
fn banner(game: &Match) -> Option<&'static str> {
    let player_alive = game.robots().first().is_some_and(Robot::is_alive);
    hud::banner(game.result(), player_alive)
}

/// Draws the question and the button below the banner (FR-65) and counts
/// the real time of this frame. Returns whether the Code editor opens now:
/// the button was clicked, Enter was pressed (FR-66) or the 30 seconds are
/// over (FR-67).
fn back_to_editor(playing: &mut Playing, view: &View) -> bool {
    let Some(left) = hud::countdown(playing.banner_seconds) else {
        return true;
    };
    playing.banner_seconds += f64::from(get_frame_time());
    let (x, y) = view.point(FIELD_WIDTH / 2.0, FIELD_HEIGHT / 2.0);
    centered_text("Back to Code Edit?", x, y + view.len(120.0), view.len(48.0));
    let ok = button(
        &format!("OK ({left})"),
        x,
        y + view.len(230.0),
        view.len(42.0),
    );
    ok || is_key_pressed(KeyCode::Enter)
}

/// Draws a button (FR-45) with `label` in a text of size `size`, centered on
/// the window point (`x`, `y`). Returns whether it was clicked in this frame.
fn button(label: &str, x: f32, y: f32, size: f32) -> bool {
    let width = text_size(label, size).width + size * 2.0;
    let rect = Rect::new(x - width / 2.0, y - size, width, size * 2.0);
    let hot = rect.contains(mouse_position().into());
    let fill = if hot { BUTTON_HOT } else { BUTTON };
    panel(rect, size / 2.0, fill, 1.0);
    centered_text(label, x, y, size);
    hot && is_mouse_button_pressed(MouseButton::Left)
}

/// Draws a panel (FR-44) over the window rectangle `rect`: its top-left and
/// bottom-right corners are cut by `cut` pixels, it is filled with `fill`
/// and its cyan outline has the opacity `alpha`.
fn panel(rect: Rect, cut: f32, fill: Color, alpha: f32) {
    let (x, y, w, h) = (rect.x.into(), rect.y.into(), rect.w.into(), rect.h.into());
    let points = hud::panel_outline(x, y, w, h, cut.into()).map(|(x, y)| vec2(x as f32, y as f32));
    // The shape is convex, so a fan from the first point fills it.
    for pair in points[1..].windows(2) {
        draw_triangle(points[0], pair[0], pair[1], fill);
    }
    let line = Color { a: alpha, ..CYAN };
    for (from, to) in points.iter().zip(points.iter().cycle().skip(1)) {
        draw_line(from.x, from.y, to.x, to.y, 2.0, line);
    }
}

/// The size of `text` in the font of FR-43 at text size `size`.
fn text_size(text: &str, size: f32) -> TextDimensions {
    FONT.with(|font| measure_text(text, Some(font), size as u16, 1.0))
}

/// Draws white shadowed `text` of size `size` centered on the window point
/// (`x`, `y`).
fn centered_text(text: &str, x: f32, y: f32, size: f32) {
    let dims = text_size(text, size);
    let baseline = y - dims.height / 2.0 + dims.offset_y;
    shadowed_text(text, x - dims.width / 2.0, baseline, size, WHITE);
}

/// Draws the field background with its obstacles (FR-12).
fn draw_field(game: &Match, sprites: &Sprites, view: &View) {
    view.tiles(
        &sprites.floor,
        64.0,
        (0.0, 0.0),
        (FIELD_WIDTH, FIELD_HEIGHT),
    );
    for o in game.obstacles() {
        let texture = if hud::is_hill(o.width, o.height) {
            &sprites.hill
        } else {
            &sprites.rock
        };
        view.tiles(texture, 32.0, (o.x, o.y), (o.width, o.height));
        let (x, y) = view.point(o.x, o.y);
        draw_rectangle_lines(x, y, view.len(o.width), view.len(o.height), 2.0, DARK);
    }
}

/// Draws the view circle of every living robot (FR-37); `draw_side_panel`
/// then hides what shows outside the field.
fn draw_view_circles(game: &Match, view: &View) {
    let radius = view.len(VIEW_RADIUS);
    for robot in game.robots().iter().filter(|robot| robot.is_alive()) {
        let (x, y) = view.point(robot.x, robot.y);
        let color = team_color(robot.id);
        // 96 sides: `draw_circle` has only 20, which shows at this size.
        draw_poly(x, y, 96, radius, 0.0, Color { a: 0.08, ..color });
        draw_poly_lines(x, y, 96, radius, 0.0, 2.0, Color { a: 0.5, ..color });
    }
}

/// Draws the side panel's background with the cyan line along its right
/// edge (FR-48) and black bars over the rest of the window outside the
/// field, so that no view circle shows there (FR-37).
fn draw_side_panel(view: &View) {
    let (width, height) = (screen_width(), screen_height());
    let (panel, _) = view.point(-hud::PANEL_WIDTH, 0.0);
    let (right, bottom) = view.point(FIELD_WIDTH, FIELD_HEIGHT);
    draw_rectangle(0.0, 0.0, panel, height, BLACK);
    draw_rectangle(right, 0.0, width - right, height, BLACK);
    draw_rectangle(0.0, 0.0, width, view.top, BLACK);
    draw_rectangle(0.0, bottom, width, height - bottom, BLACK);
    draw_rectangle(panel, view.top, view.left - panel, bottom - view.top, DARK);
    draw_rectangle(view.left - 2.0, view.top, 2.0, bottom - view.top, CYAN);
}

/// Draws the units and effects of `playing` in the layer order of FR-21:
/// health packs (FR-63), boost flames, robots, shields, muzzle flashes,
/// strikes, explosions, bullets, impacts.
fn draw_units(playing: &Playing, sprites: &Sprites, view: &View) {
    let game = &playing.game;
    let frames = playing.ticks();
    for pack in game.packs() {
        view.sprite(&sprites.pack, pack.x, pack.y, 64.0, (None, 0.0));
    }
    draw_flames(game, &sprites.flame, view);
    for (robot, walked) in game.robots().iter().zip(&playing.walked) {
        if robot.is_alive() {
            draw_robot(robot, *walked, sprites, view);
        }
    }
    draw_shields(game, &sprites.shield, view);
    draw_flashes(playing, &sprites.flash, view);
    draw_strikes(playing, &sprites.slash, view);
    for robot in game.robots() {
        if let Some(frame) = robot.destroyed_at {
            let radius = hud::explosion_radius(frames, frame);
            draw_explosion(robot, radius, &sprites.explosion, view);
        }
    }
    draw_bullets(game, sprites, view);
    draw_impacts(playing, sprites, view);
}

/// Draws every bullet, rotated to its flight direction (FR-15, FR-68).
fn draw_bullets(game: &Match, sprites: &Sprites, view: &View) {
    for bullet in game.bullets() {
        let texture = match bullet.kind {
            BulletKind::Cannon => &sprites.shell,
            BulletKind::MachineGun => &sprites.round,
            BulletKind::Missile => &sprites.missile,
        };
        let side = hud::effect_size(bullet.kind).0;
        let angle = hud::bullet_angle(bullet.vx, bullet.vy) as f32;
        let velocity = (bullet.vx, bullet.vy);
        let (x, y) = hud::bullet_center(bullet.x, bullet.y, velocity, bullet.kind, bullet.age);
        view.sprite(texture, x, y, side, (None, angle));
    }
}

/// Draws the impacts still shown, with the picture file of their weapon
/// (FR-40).
fn draw_impacts(playing: &Playing, sprites: &Sprites, view: &View) {
    let frames = playing.ticks();
    for (at, impact) in &playing.impacts {
        if let Some(picture) = hud::impact_picture(frames, *at) {
            let texture = match impact.kind {
                BulletKind::Cannon | BulletKind::Missile => &sprites.blast,
                BulletKind::MachineGun => &sprites.spark,
            };
            let side = if impact.explosion {
                hud::missile_explosion_size()
            } else {
                hud::effect_size(impact.kind).1
            };
            view.sprite(texture, impact.x, impact.y, side, (Some(picture), 0.0));
        }
    }
}

/// Field side of an effect of weapon `kind`: `cannon` for the cannon and
/// half of it for the machine gun (FR-39).
fn effect_side(kind: BulletKind, cannon: f64) -> f64 {
    match kind {
        BulletKind::Cannon | BulletKind::Missile => cannon,
        BulletKind::MachineGun => cannon / 2.0,
    }
}

/// The source rectangle of picture `index` in `texture`, a row of square
/// pictures as high as the file.
fn row_picture(texture: &Texture2D, index: usize) -> Rect {
    let size = texture.height();
    Rect::new(index as f32 * size, 0.0, size, size)
}

/// Draws a boost flame behind each living robot that moved with boost in
/// the last simulated frame; none once the match has ended (FR-41, FR-42).
fn draw_flames(game: &Match, texture: &Picture, view: &View) {
    if game.result().is_some() {
        return;
    }
    let boosted = &game.events().boosted;
    let source = (game.frames() % 2) as usize;
    let moving = |robot: &&Robot| robot.is_alive() && boosted.contains(&robot.id);
    for robot in game.robots().iter().filter(moving) {
        let (x, y) = hud::flame_center(robot.x, robot.y, robot.angle);
        view.sprite(texture, x, y, 24.0, (Some(source), robot.angle as f32));
    }
}

/// Draws the muzzle flash of every remembered shot that is still shown, at
/// the end of the gun of its living robot (FR-39, FR-42).
fn draw_flashes(playing: &Playing, texture: &Picture, view: &View) {
    let frames = playing.ticks();
    let robots = playing.game.robots();
    for (at, shot) in &playing.shots {
        let robot = robots.iter().find(|robot| robot.id == shot.robot);
        let Some(robot) = robot.filter(|robot| robot.is_alive()) else {
            continue;
        };
        if hud::flash_shown(frames, *at) {
            let (x, y) = hud::flash_center(robot.x, robot.y, robot.turret, shot.kind);
            let side = effect_side(shot.kind, 24.0);
            view.sprite(texture, x, y, side, (None, robot.turret as f32));
        }
    }
}

/// Draws the shield of every living robot whose shield is up, turned with
/// the robot (FR-50).
fn draw_shields(game: &Match, texture: &Picture, view: &View) {
    let up = |robot: &&Robot| robot.is_alive() && robot.shield;
    for robot in game.robots().iter().filter(up) {
        view.sprite(texture, robot.x, robot.y, 72.0, (None, robot.angle as f32));
    }
}

/// Draws every remembered strike that is still shown, in front of its
/// living robot (FR-51, FR-42).
fn draw_strikes(playing: &Playing, texture: &Picture, view: &View) {
    let frames = playing.ticks();
    let robots = playing.game.robots();
    for (at, id) in &playing.strikes {
        let robot = robots.iter().find(|robot| robot.id == *id);
        let Some(robot) = robot.filter(|robot| robot.is_alive()) else {
            continue;
        };
        if let Some(picture) = hud::impact_picture(frames, *at) {
            let (x, y) = hud::strike_center(robot.x, robot.y, robot.angle);
            view.sprite(texture, x, y, 96.0, (Some(picture), robot.angle as f32));
        }
    }
}

/// Draws a living robot: hull and turret sprites, ID and HP bar (FR-13,
/// FR-14). `walked` is the distance it has walked in this match; it picks
/// the hull's walking picture (FR-49).
fn draw_robot(robot: &Robot, walked: f64, sprites: &Sprites, view: &View) {
    let (x, y) = view.point(robot.x, robot.y);
    let radius = view.len(ROBOT_RADIUS);
    let (hull, turret) = if robot.id == 1 {
        (&sprites.player, &sprites.turret_player)
    } else {
        (&sprites.enemy, &sprites.turret_enemy)
    };
    let side = ROBOT_RADIUS * 2.0;
    let step = Some(hud::walk_picture(walked));
    view.sprite(hull, robot.x, robot.y, side, (step, robot.angle as f32));
    view.sprite(turret, robot.x, robot.y, side, (None, robot.turret as f32));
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
fn draw_explosion(robot: &Robot, radius: Option<f64>, texture: &Picture, view: &View) {
    if let Some(radius) = radius {
        let source = hud::explosion_picture(radius);
        view.sprite(texture, robot.x, robot.y, radius * 2.0, (Some(source), 0.0));
    }
}

/// Draws `text` of size `size` in `color` at window position (`x`, `y`)
/// over a dark shadow one pixel down and right (FR-23), in the font of
/// FR-43. The shadow is as opaque as `color`.
fn shadowed_text(text: &str, x: f32, y: f32, size: f32, color: Color) {
    FONT.with(|font| {
        let params = TextParams {
            font: Some(font),
            font_size: size as u16,
            color: Color { a: color.a, ..DARK },
            ..Default::default()
        };
        draw_text_ex(text, x + 1.0, y + 1.0, params.clone());
        draw_text_ex(text, x, y, TextParams { color, ..params });
    });
}

/// Draws the clock in the side panel's top-left corner, the seed in its
/// bottom-left corner and the banner in the middle of the field (FR-17,
/// FR-19).
fn draw_texts(game: &Match, seed: u64, view: &View) {
    let (x, y) = view.point(8.0 - hud::PANEL_WIDTH, TEXT_SIZE);
    let clock = hud::time_left(game.frames());
    shadowed_text(&clock, x, y, view.len(TEXT_SIZE), WHITE);
    let (x, y) = view.point(8.0 - hud::PANEL_WIDTH, FIELD_HEIGHT - 12.0);
    shadowed_text(&format!("seed {seed}"), x, y, view.len(SEED_SIZE), WHITE);
    if let Some(banner) = banner(game) {
        let text = view.len(BANNER_SIZE);
        let size = text_size(banner, text);
        let (x, y) = view.point(FIELD_WIDTH / 2.0, FIELD_HEIGHT / 2.0);
        let (x, y) = (x - size.width / 2.0, y + size.height / 2.0);
        shadowed_text(banner, x, y, text, WHITE);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// File name and code of the thirteen enemy files of FR-29, in ID order.
    const FILES: [(&str, &str); 13] = [
        ("hunter.lua", include_str!("../bots/hunter.lua")),
        ("patrol.lua", include_str!("../bots/patrol.lua")),
        ("sitting-duck.lua", include_str!("../bots/sitting-duck.lua")),
        ("ace.lua", include_str!("../bots/ace.lua")),
        ("combat.lua", include_str!("../bots/combat.lua")),
        ("brawler.lua", include_str!("../bots/brawler.lua")),
        ("sniper.lua", include_str!("../bots/sniper.lua")),
        ("rocketeer.lua", include_str!("../bots/rocketeer.lua")),
        ("turtle.lua", include_str!("../bots/turtle.lua")),
        ("skirmisher.lua", include_str!("../bots/skirmisher.lua")),
        ("phantom.lua", include_str!("../bots/phantom.lua")),
        ("berserker.lua", include_str!("../bots/berserker.lua")),
        ("vulture.lua", include_str!("../bots/vulture.lua")),
    ];

    #[test]
    fn ac_38_built_in_robots_are_16() {
        assert_eq!(BOTS.len(), 16);
    }

    #[test]
    fn ac_38_built_in_file_names_in_id_order() {
        let names: Vec<&str> = BOTS.iter().map(|(name, _)| *name).collect();
        let expected = [
            "player.lua",
            "hunter.lua",
            "patrol.lua",
            "sitting-duck.lua",
            "ace.lua",
            "combat.lua",
            "brawler.lua",
            "sniper.lua",
            "rocketeer.lua",
            "turtle.lua",
            "skirmisher.lua",
            "phantom.lua",
            "berserker.lua",
            "vulture.lua",
            "hunter.lua",
            "patrol.lua",
        ];
        assert_eq!(names, expected);
    }

    #[test]
    fn fr_29_each_enemy_has_the_code_of_its_file() {
        assert_eq!(BOTS.len(), 16);
        // IDs 2 to 14 use the thirteen files, IDs 15 and 16 the first two again.
        for (index, bot) in BOTS.iter().enumerate().skip(1) {
            assert_eq!(*bot, FILES[(index - 1) % 13], "robot {}", index + 1);
        }
    }

    #[test]
    fn ac_62_fixed_seed_is_the_seed_of_every_match() {
        assert_eq!(next_seed(Some(1), 1.5), 1);
        assert_eq!(next_seed(Some(1), 2.5), 1);
    }

    #[test]
    fn ac_63_seed_from_the_clock_changes_the_robot_starts() {
        let (first, second) = (next_seed(None, 1.5), next_seed(None, 2.5));
        assert_eq!((first, second), (1_500_000_000, 2_500_000_000));
        assert_ne!(
            arena::generate(first, 16).robots,
            arena::generate(second, 16).robots
        );
    }

    #[test]
    fn web_version_ac_9_seed_is_the_time_in_nanoseconds() {
        assert_eq!(seed_at(1.5), 1_500_000_000);
    }

    #[test]
    fn web_version_fr_4_seed_is_0_at_and_before_the_epoch() {
        assert_eq!(seed_at(0.0), 0);
        assert_eq!(seed_at(-1.5), 0);
    }

    #[test]
    fn web_version_fr_4_seeds_of_today_differ_after_one_millisecond() {
        // 2026-12-19; the number of nanoseconds must still fit a `u64`.
        let (early, late) = (seed_at(1_797_638_400.001), seed_at(1_797_638_400.002));
        assert!(1_797_638_400_000_000_000 < early, "{early}");
        assert!(early < late, "{early} {late}");
    }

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
