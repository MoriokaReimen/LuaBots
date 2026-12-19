//! The status cards of the match screen (Game window FR-30 to FR-36, FR-62); a
//! module of the `luabots` binary. The numbers come from `luabots::hud`.

use luabots::battle::{BulletKind, Match, Robot, START_HP};
use luabots::hud::{self, HpColor, Row};
use macroquad::prelude::*;

use crate::{CYAN, DARK, View, panel, shadowed_text, team_color};

/// Size of a card, in field units (FR-30).
const CARD_WIDTH: f64 = 248.0;
const CARD_HEIGHT: f64 = 156.0;
/// Left edge of the texts of a card.
const TEXT_LEFT: f64 = 14.0;
/// Text size of the rows; `RECHARGE 100%`, the widest value text, is 9.9
/// times as wide as the text size in the font of FR-43, so it ends at 243.
/// The font's capitals and digits do not go below the baseline.
const ROW_SIZE: f64 = 12.0;
/// Left edge and width of the bars inside a card; narrow, so that `BST`
/// before the bar and `RECHARGE 100%` after it fit in the card.
const BAR_LEFT: f64 = 48.0;
const BAR_WIDTH: f64 = 70.0;
const BAR_HEIGHT: f64 = 12.0;

/// One card while it is drawn. Positions and sizes given to its methods are
/// in field units, relative to the card's top-left corner.
struct Card<'a> {
    view: &'a View,
    /// Field position of the top-left corner; x is negative, because the
    /// cards are in the side panel left of the field (FR-30).
    x: f64,
    y: f64,
    /// Factor on every opacity: 0.4 for a destroyed robot (FR-36).
    alpha: f32,
}

impl Card<'_> {
    /// Fills the rectangle at (`x`, `y`) of size `width` × `height`.
    fn rect(&self, x: f64, y: f64, width: f64, height: f64, color: Color) {
        let (left, top) = self.view.point(self.x + x, self.y + y);
        let color = Color {
            a: color.a * self.alpha,
            ..color
        };
        draw_rectangle(
            left,
            top,
            self.view.len(width),
            self.view.len(height),
            color,
        );
    }

    /// Draws white `text` of height `size` with its baseline at (`x`, `y`).
    fn text(&self, text: &str, x: f64, y: f64, size: f64) {
        let (left, baseline) = self.view.point(self.x + x, self.y + y);
        let color = Color {
            a: self.alpha,
            ..WHITE
        };
        shadowed_text(text, left, baseline, self.view.len(size), color);
    }

    /// Draws bar row number `index` (0 is the first below the title): its
    /// `name`, the bar of `row` in `color` (orange when the row says so) and
    /// the value text. A bar that is not orange is cut into `segments`
    /// parts (FR-34).
    fn row(&self, index: u32, name: &str, row: &Row, color: Color, segments: u32) {
        // Six rows: the last bar ends at 146, inside the card (FR-30). Its
        // value text ends at (243, 145), left of the cut corner (FR-31),
        // which is at x = 247 in that height.
        let top = 44.0 + 18.0 * f64::from(index);
        let baseline = top + BAR_HEIGHT - 1.0;
        self.text(name, TEXT_LEFT, baseline, ROW_SIZE);
        self.text(&row.text, BAR_LEFT + BAR_WIDTH + 6.0, baseline, ROW_SIZE);
        let color = if row.orange { ORANGE } else { color };
        self.rect(
            BAR_LEFT,
            top,
            BAR_WIDTH,
            BAR_HEIGHT,
            Color { a: 0.3, ..color },
        );
        let filled = BAR_WIDTH * row.fraction.clamp(0.0, 1.0);
        self.rect(BAR_LEFT, top, filled, BAR_HEIGHT, color);
        let cuts = if row.orange { 0 } else { segments };
        for cut in 1..cuts {
            let x = BAR_LEFT + BAR_WIDTH * f64::from(cut) / f64::from(segments);
            self.rect(x - 0.3, top, 0.6, BAR_HEIGHT, DARK);
        }
    }
}

/// Draws the status card of every robot of `game` in the side panel, in two
/// columns of eight in ID order (FR-30 to FR-36). `names[n]` is the file name of robot n + 1 and `view`
/// places the field in the window.
pub fn draw(game: &Match, names: &[&str], view: &View) {
    for (robot, name) in game.robots().iter().zip(names) {
        let (x, y) = hud::card_position(robot.id);
        let alive = robot.is_alive();
        let card = Card {
            view,
            x: x - hud::PANEL_WIDTH,
            y,
            alpha: if alive { 1.0 } else { 0.4 },
        };
        let (left, top) = view.point(card.x, card.y);
        let rect = Rect::new(left, top, view.len(CARD_WIDTH), view.len(CARD_HEIGHT));
        let fill = Color {
            a: 0.6 * card.alpha,
            ..DARK
        };
        panel(rect, view.len(12.0), fill, card.alpha);
        // The stripe starts below the cut corner.
        card.rect(0.0, 12.0, 6.0, CARD_HEIGHT - 12.0, team_color(robot.id));
        // `#13 sitting-duck.lua`, the widest title, is 10.9 times as wide
        // as the text size, so it ends at 232.
        card.text(&hud::card_title(robot.id, name), TEXT_LEFT, 30.0, 20.0);
        if alive {
            draw_rows(&card, robot, game.frames());
        } else {
            card.text("DESTROYED", TEXT_LEFT, 96.0, 28.0);
        }
    }
}

/// Draws the `HP`, `MG`, `CN`, `MSL`, `SHD` and `BST` rows of the living
/// `robot` (FR-32 to FR-35, FR-62). `frame` is the number of frames simulated so far.
fn draw_rows(card: &Card, robot: &Robot, frame: u32) {
    let hp = Row {
        fraction: f64::from(robot.hp) / f64::from(START_HP),
        text: robot.hp.to_string(),
        orange: false,
    };
    let hp_color = match hud::hp_color(robot.hp) {
        HpColor::Green => GREEN,
        HpColor::Yellow => YELLOW,
        HpColor::Red => RED,
    };
    card.row(0, "HP", &hp, hp_color, 1);
    let weapons = [
        ("MG", BulletKind::MachineGun, robot.machine_gun),
        ("CN", BulletKind::Cannon, robot.cannon),
        ("MSL", BulletKind::Missile, robot.missile),
    ];
    for (index, (name, kind, weapon)) in (1..).zip(weapons) {
        let row = hud::weapon_row(kind, weapon.ammo, weapon.wait(frame));
        card.row(index, name, &row, WHITE, kind.magazine());
    }
    let shield = robot.shield_state;
    let shield = hud::shield_row(shield.time, shield.strength, shield.wait(frame));
    card.row(4, "SHD", &shield, BLUE, 1);
    let boost = hud::boost_row(robot.boost_left, robot.boost_unavailable());
    card.row(5, "BST", &boost, CYAN, 1);
}
