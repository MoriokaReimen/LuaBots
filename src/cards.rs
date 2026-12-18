//! The status cards of the match screen (Game window FR-30 to FR-36); a
//! module of the `luabots` binary. The numbers come from `luabots::hud`.

use luabots::battle::{BulletKind, Match, Robot, START_HP};
use luabots::hud::{self, HpColor, Row};
use macroquad::prelude::*;

use crate::{DARK, View, shadowed_text, team_color};

/// Bar color of the `BST` row.
const CYAN: Color = Color::new(0.2, 0.9, 0.95, 1.0);
/// Left edge and width of the bars inside a card, in field units.
const BAR_LEFT: f64 = 48.0;
const BAR_WIDTH: f64 = 110.0;

/// One card while it is drawn. Positions and sizes given to its methods are
/// in field units, relative to the card's top-left corner.
struct Card<'a> {
    view: &'a View,
    /// Field position of the top-left corner.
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
        let top = 32.0 + 18.0 * f64::from(index);
        self.text(name, 12.0, top + 10.0, 16.0);
        self.text(&row.text, BAR_LEFT + BAR_WIDTH + 8.0, top + 10.0, 16.0);
        let color = if row.orange { ORANGE } else { color };
        self.rect(BAR_LEFT, top, BAR_WIDTH, 10.0, Color { a: 0.3, ..color });
        let filled = BAR_WIDTH * row.fraction.clamp(0.0, 1.0);
        self.rect(BAR_LEFT, top, filled, 10.0, color);
        let cuts = if row.orange { 0 } else { segments };
        for cut in 1..cuts {
            let x = BAR_LEFT + BAR_WIDTH * f64::from(cut) / f64::from(segments);
            self.rect(x - 0.5, top, 1.0, 10.0, DARK);
        }
    }
}

/// Draws the status card of every robot of `game` in a column in ID order
/// (FR-30 to FR-36). `names[n]` is the file name of robot n + 1 and `view`
/// places the field in the window.
pub fn draw(game: &Match, names: &[&str], view: &View) {
    for ((robot, name), slot) in game.robots().iter().zip(names).zip(0u32..) {
        let alive = robot.is_alive();
        let card = Card {
            view,
            x: 8.0,
            y: 36.0 + 112.0 * f64::from(slot),
            alpha: if alive { 1.0 } else { 0.4 },
        };
        card.rect(0.0, 0.0, 280.0, 104.0, Color { a: 0.6, ..DARK });
        card.rect(0.0, 0.0, 4.0, 104.0, team_color(robot.id));
        card.text(&hud::card_title(robot.id, name), 12.0, 22.0, 20.0);
        if alive {
            draw_rows(&card, robot, game.frames());
        } else {
            card.text("DESTROYED", 12.0, 64.0, 24.0);
        }
    }
}

/// Draws the `HP`, `MG`, `CN` and `BST` rows of the living `robot` (FR-32
/// to FR-35). `frame` is the number of frames simulated so far.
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
    ];
    for (index, (name, kind, weapon)) in (1..).zip(weapons) {
        let row = hud::weapon_row(kind, weapon.ammo, weapon.wait(frame));
        card.row(index, name, &row, WHITE, kind.magazine());
    }
    let boost = hud::boost_row(robot.boost_left, robot.boost_unavailable());
    card.row(3, "BST", &boost, CYAN, 1);
}
