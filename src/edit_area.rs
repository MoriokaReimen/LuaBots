//! The edit area of the Code editor screen (Code editor FR-2 and FR-11 to
//! FR-17); a module of the `luabots` binary. It turns keys and the mouse
//! into calls of `luabots::buffer::TextBuffer` and draws the code in the
//! colours of `luabots::highlight`.

use luabots::buffer::TextBuffer;
use luabots::formatter::format_due;
use luabots::highlight::{Class, classify};
use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::window::{clipboard_get, clipboard_set};
use macroquad::miniquad::{EventHandler, KeyMods};
use macroquad::prelude::*;

use crate::BUTTON_HOT;

/// Background color of the edit area (Code editor FR-1).
const EDIT_BACK: Color = Color::new(0.1, 0.11, 0.14, 1.0);
/// Lines that one notch of the mouse wheel scrolls (FR-14).
const WHEEL_LINES: usize = 3;

/// One key event of the window, in the order in which they came.
enum Key {
    /// A typed character.
    Char(char),
    /// A key that went down or repeats while it is held (FR-2).
    Down(KeyCode, KeyMods),
}

/// Collects the key events that macroquad repeats to it.
#[derive(Default)]
struct Keys(Vec<Key>);

impl EventHandler for Keys {
    fn update(&mut self) {}

    fn draw(&mut self) {}

    fn char_event(&mut self, c: char, mods: KeyMods, _repeat: bool) {
        // Enter, Tab, Backspace and Delete come as key events, and some
        // platforms send arrow keys as private-use characters.
        let private = ('\u{e000}'..='\u{f8ff}').contains(&c);
        if !(c.is_control() || private || mods.ctrl) {
            self.0.push(Key::Char(c));
        }
    }

    fn key_down_event(&mut self, key: KeyCode, mods: KeyMods, _repeat: bool) {
        self.0.push(Key::Down(key, mods));
    }
}

/// Where the characters are drawn in the window: the code is a grid of
/// cells of one character each.
struct Cells {
    /// The whole edit area.
    area: Rect,
    /// Window position of the top-left cell.
    left: f32,
    top: f32,
    /// Size of one cell.
    width: f32,
    height: f32,
    /// Number of lines and columns that fit.
    rows: usize,
    cols: usize,
    /// Text size.
    font: f32,
}

impl Cells {
    /// The grid of the edit area `area` for a text of size `font`.
    fn new(area: Rect, font: f32) -> Self {
        // The width of one character of the default font, measured as the
        // difference of two texts so that the side bearings cancel out.
        let measure = |text: &str| measure_text(text, None, font as u16, 1.0).width;
        let width = ((measure("MMMMMMMMMMM") - measure("M")) / 10.0).max(1.0);
        let height = font.max(1.0);
        let pad = font / 2.0;
        Self {
            area,
            left: area.x + pad,
            top: area.y + pad / 2.0,
            width,
            height,
            rows: (cell(area.h - pad / 2.0, height)).max(1),
            cols: (cell(area.w - pad * 2.0, width)).max(1),
            font,
        }
    }
}

/// The edit area: the code with what the window adds to it.
pub struct EditArea {
    /// The code, the cursor, the selection and the history.
    pub buffer: TextBuffer,
    /// Number under which macroquad keeps the key events for this area.
    subscriber: usize,
    /// The key events of the current frame.
    keys: Vec<Key>,
    /// First visible line and column (FR-14).
    first_line: usize,
    first_col: usize,
    /// Whether the mouse button went down in the area and is still held.
    dragging: bool,
    /// Time of the last change after which a format is due (FR-17).
    changed_at: Option<f64>,
}

impl EditArea {
    /// An edit area that holds `code`. The window must be open.
    pub fn new(code: &str) -> Self {
        Self {
            buffer: TextBuffer::new(code),
            subscriber: register_input_subscriber(),
            keys: Vec::new(),
            first_line: 0,
            first_col: 0,
            dragging: false,
            changed_at: None,
        }
    }

    /// Takes the key events of this frame from macroquad; the ones of the
    /// frame before are dropped. Must be called in every frame, also while
    /// another screen is shown, so that its keys do not reach the code.
    pub fn poll(&mut self) {
        let mut keys = Keys::default();
        repeat_all_miniquad_input(&mut keys, self.subscriber);
        self.keys = keys.0;
    }

    /// `Load` (FR-8): replaces the code with `code` and shows its start; no
    /// format is due (FR-17).
    pub fn load(&mut self, code: &str) {
        self.buffer.reset(code);
        (self.first_line, self.first_col) = (0, 0);
        self.changed_at = None;
    }

    /// Handles the keys and the mouse of this frame and draws the edit area
    /// in the window rectangle `area`, in a text of size `font`.
    pub fn frame(&mut self, area: Rect, font: f32) {
        let cells = Cells::new(area, font);
        let before = self.buffer.cursor();
        let mut changed = false;
        for key in std::mem::take(&mut self.keys) {
            changed |= self.key(key);
        }
        self.mouse(&cells);
        self.wheel(&cells);
        let selected = self.buffer.selection().is_some();
        if let Some(at) = self.changed_at
            && format_due(get_time() - at, selected)
        {
            self.changed_at = None;
            self.buffer.apply_format();
        }
        if follows_cursor(self.buffer.cursor() != before, changed, self.dragging) {
            let (line, col) = line_col(self.buffer.text(), self.buffer.cursor());
            self.first_line = scroll_to(self.first_line, line, cells.rows);
            self.first_col = scroll_to(self.first_col, col, cells.cols);
        }
        self.draw(&cells);
        self.draw_cursor(&cells);
    }

    /// Draws the text in the window rectangle `area`, in a text of size
    /// `font`, for reading only (FR-24 to FR-26): the mouse wheel scrolls it,
    /// and keys and mouse presses do nothing.
    pub fn read_only_frame(&mut self, area: Rect, font: f32) {
        let cells = Cells::new(area, font);
        self.wheel(&cells);
        self.draw(&cells);
    }

    /// Applies one key event to the code and starts the wait for the
    /// automatic format when it changed the code by typing (FR-17). Returns
    /// whether the key changed the code.
    fn key(&mut self, key: Key) -> bool {
        let before = self.buffer.text().to_string();
        let typing = match key {
            Key::Char(c) => {
                self.buffer.insert_char(c);
                true
            }
            Key::Down(key, mods) if mods.ctrl => ctrl_key(&mut self.buffer, key),
            Key::Down(key, mods) => {
                !move_key(&mut self.buffer, key, mods.shift) && edit_key(&mut self.buffer, key)
            }
        };
        let changed = self.buffer.text() != before;
        if typing && changed {
            self.changed_at = Some(get_time());
        }
        changed
    }

    /// Mouse press and drag (FR-11).
    fn mouse(&mut self, cells: &Cells) {
        let (x, y) = mouse_position();
        let pressed = is_mouse_button_pressed(MouseButton::Left);
        if pressed {
            self.dragging = cells.area.contains(vec2(x, y));
        } else if !is_mouse_button_down(MouseButton::Left) {
            self.dragging = false;
        }
        if self.dragging {
            let line = self.first_line + cell(y - cells.top, cells.height);
            // Half a cell more: the place nearest to the pointer.
            let col = self.first_col + cell(x - cells.left + cells.width / 2.0, cells.width);
            let place = place_at(self.buffer.text(), line, col);
            self.buffer.set_cursor(place, !pressed);
        }
    }

    /// Mouse wheel (FR-14, FR-26).
    fn wheel(&mut self, cells: &Cells) {
        if under_pointer(cells.area, mouse_position().0) {
            let lines = self.buffer.text().split('\n').count();
            self.first_line = wheel_scroll(self.first_line, mouse_wheel().1, lines);
        }
    }

    /// Draws the background, the selection and the code.
    fn draw(&self, cells: &Cells) {
        let area = cells.area;
        draw_rectangle(area.x, area.y, area.w, area.h, EDIT_BACK);
        let code = self.buffer.text();
        let classes = classify(code);
        let selection = self.buffer.selection();
        let mut start = 0;
        for (line, text) in code.split('\n').enumerate() {
            let len = text.chars().count();
            if (self.first_line..self.first_line + cells.rows).contains(&line) {
                let top = cells.top + (line - self.first_line) as f32 * cells.height;
                if let Some((from, to)) = selected_columns(selection, start, len) {
                    let from = from.saturating_sub(self.first_col);
                    let width = (to.saturating_sub(self.first_col) - from) as f32 * cells.width;
                    let left = cells.left + from as f32 * cells.width;
                    draw_rectangle(left, top, width, cells.height, BUTTON_HOT);
                }
                self.draw_line(cells, top, text, &classes[start..start + len]);
            }
            start += len + 1;
        }
    }

    /// Draws the visible part of the line `text`, whose top is at window y
    /// `top`, each character in the colour of its class in `classes`
    /// (FR-16).
    fn draw_line(&self, cells: &Cells, top: f32, text: &str, classes: &[Class]) {
        let visible: Vec<(char, Class)> = text
            .chars()
            .map(drawable)
            .zip(classes.iter().copied())
            .skip(self.first_col)
            .take(cells.cols)
            .collect();
        let baseline = top + cells.height * 0.75;
        let mut col = 0;
        for run in visible.chunk_by(|a, b| a.1 == b.1) {
            let text: String = run.iter().map(|(c, _)| *c).collect();
            let (r, g, b) = run[0].1.rgb();
            let left = cells.left + col as f32 * cells.width;
            draw_text(
                &text,
                left,
                baseline,
                cells.font,
                Color::from_rgba(r, g, b, 255),
            );
            col += run.len();
        }
    }

    /// Draws the cursor as a thin bar before its character, when it is in
    /// the visible part of the code.
    fn draw_cursor(&self, cells: &Cells) {
        let (line, col) = line_col(self.buffer.text(), self.buffer.cursor());
        let lines = self.first_line..self.first_line + cells.rows;
        let cols = self.first_col..=self.first_col + cells.cols;
        if lines.contains(&line) && cols.contains(&col) {
            let left = cells.left + (col - self.first_col) as f32 * cells.width;
            let top = cells.top + (line - self.first_line) as f32 * cells.height;
            let width = (cells.font / 14.0).max(2.0);
            draw_rectangle(left, top, width, cells.height, WHITE);
        }
    }
}

/// The character drawn for `c`: the default font has only ASCII, and a
/// character without a picture would break the grid.
fn drawable(c: char) -> char {
    match c {
        ' '..='~' => c,
        c if c.is_whitespace() || c.is_control() => ' ',
        _ => '?',
    }
}

/// A key pressed with Ctrl (FR-11 to FR-13). Returns whether the key is one
/// after which a format is due (FR-17): Ctrl+X and Ctrl+V.
fn ctrl_key(buffer: &mut TextBuffer, key: KeyCode) -> bool {
    match key {
        KeyCode::A => buffer.select_all(),
        KeyCode::C => buffer.copy().iter().for_each(|text| clipboard_set(text)),
        KeyCode::X => buffer.cut().iter().for_each(|text| clipboard_set(text)),
        KeyCode::V => buffer.paste(&clipboard_get().unwrap_or_default()),
        KeyCode::Z => buffer.undo(),
        KeyCode::Y => buffer.redo(),
        _ => {}
    }
    matches!(key, KeyCode::X | KeyCode::V)
}

/// A key that moves the cursor; `select` is whether Shift is held (FR-2,
/// FR-11). Returns whether `key` is such a key.
fn move_key(buffer: &mut TextBuffer, key: KeyCode, select: bool) -> bool {
    match key {
        KeyCode::Left => buffer.move_left(select),
        KeyCode::Right => buffer.move_right(select),
        KeyCode::Up => buffer.move_up(select),
        KeyCode::Down => buffer.move_down(select),
        KeyCode::Home => buffer.move_home(select),
        KeyCode::End => buffer.move_end(select),
        _ => return false,
    }
    true
}

/// Enter, Tab, Backspace and Delete (FR-2). Returns whether `key` is one of
/// them.
fn edit_key(buffer: &mut TextBuffer, key: KeyCode) -> bool {
    match key {
        KeyCode::Enter | KeyCode::KpEnter => buffer.enter(),
        KeyCode::Tab => buffer.tab(),
        KeyCode::Backspace => buffer.backspace(),
        KeyCode::Delete => buffer.delete(),
        _ => return false,
    }
    true
}

/// The index of the cell of size `size` that holds the point `offset` from
/// the start of the first cell; 0 for a point before it.
fn cell(offset: f32, size: f32) -> usize {
    (offset / size).max(0.0) as usize
}

/// The line and the column of the character place `place` in `code`, both
/// from 0.
fn line_col(code: &str, place: usize) -> (usize, usize) {
    let before: Vec<char> = code.chars().take(place).collect();
    let line = before.iter().filter(|c| **c == '\n').count();
    let col = before.iter().rev().take_while(|c| **c != '\n').count();
    (line, col)
}

/// The character place of column `col` on line `line` of `code`: the end of
/// the line when it is shorter, and the last line when `line` is behind it.
fn place_at(code: &str, line: usize, col: usize) -> usize {
    let lines: Vec<usize> = code.split('\n').map(|l| l.chars().count()).collect();
    let line = line.min(lines.len() - 1);
    let start: usize = lines[..line].iter().map(|len| len + 1).sum();
    start + col.min(lines[line])
}

/// Whether the edit area scrolls to the cursor in this frame (FR-14):
/// `changed` is whether a key changed the code (Delete does so without
/// moving the cursor), `moved` whether the cursor is at another place, and
/// `dragging` whether the mouse put it there, under the pointer.
fn follows_cursor(moved: bool, changed: bool, dragging: bool) -> bool {
    changed || (moved && !dragging)
}

/// The first visible index after scrolling just far enough that index `at`
/// is among the `visible` ones; `first` is the first visible index now.
fn scroll_to(first: usize, at: usize, visible: usize) -> usize {
    if at < first {
        at
    } else if at >= first + visible {
        at + 1 - visible.max(1)
    } else {
        first
    }
}

/// The first visible line after the mouse wheel moved by `wheel` (positive:
/// towards the start of the code), from the first visible line `first` of
/// code with `lines` lines. The last line always stays visible.
fn wheel_scroll(first: usize, wheel: f32, lines: usize) -> usize {
    if wheel > 0.0 {
        first.saturating_sub(WHEEL_LINES)
    } else if wheel < 0.0 {
        (first + WHEEL_LINES).min(lines.saturating_sub(1))
    } else {
        first
    }
}

/// Whether the mouse wheel belongs to the pane `area` when the pointer is at
/// window x `x` (FR-26). The left edge belongs to the pane, the right edge to
/// the next one. Only x counts, so a pane as wide as the window has the wheel
/// wherever the pointer is.
fn under_pointer(area: Rect, x: f32) -> bool {
    (area.x..area.x + area.w).contains(&x)
}

/// The columns of a line that are selected, as `(from, to)` with
/// `from < to`. `selection` is the selected range of the code, `start` the
/// place of the first character of the line and `len` its length; the line
/// break counts as one more column.
fn selected_columns(
    selection: Option<(usize, usize)>,
    start: usize,
    len: usize,
) -> Option<(usize, usize)> {
    let (from, to) = selection?;
    let (from, to) = (from.max(start), to.min(start + len + 1));
    (from < to).then(|| (from - start, to - start))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three lines of 6, 2 and 6 characters; they start at 0, 7 and 10.
    const LINES: &str = "abcdef\nab\nabcdef";

    #[test]
    fn fr_11_cell_of_a_point() {
        assert_eq!(cell(0.0, 10.0), 0);
        assert_eq!(cell(9.9, 10.0), 0);
        assert_eq!(cell(25.0, 10.0), 2);
        assert_eq!(cell(-5.0, 10.0), 0);
    }

    #[test]
    fn fr_14_line_and_column_of_a_place() {
        assert_eq!(line_col("", 0), (0, 0));
        assert_eq!(line_col(LINES, 5), (0, 5));
        assert_eq!(line_col(LINES, 7), (1, 0));
        assert_eq!(line_col(LINES, 16), (2, 6));
        assert_eq!(line_col("a\r\n", 3), (1, 0));
    }

    #[test]
    fn fr_11_place_of_a_line_and_column() {
        assert_eq!(place_at("", 3, 3), 0);
        assert_eq!(place_at(LINES, 0, 5), 5);
        assert_eq!(place_at(LINES, 1, 5), 9);
        assert_eq!(place_at(LINES, 2, 1), 11);
        assert_eq!(place_at(LINES, 9, 99), 16);
        assert_eq!(place_at("a\n", 1, 4), 2);
    }

    #[test]
    fn fr_14_scrolls_after_a_move_or_a_change_of_the_code() {
        assert!(!follows_cursor(false, false, false));
        assert!(follows_cursor(true, false, false));
        // Delete: the code changed, the cursor stayed.
        assert!(follows_cursor(false, true, false));
        assert!(follows_cursor(false, true, true));
        // A drag moves the cursor under the pointer: no scroll.
        assert!(!follows_cursor(true, false, true));
    }

    #[test]
    fn fr_14_scroll_follows_the_cursor() {
        assert_eq!(scroll_to(5, 2, 10), 2);
        assert_eq!(scroll_to(5, 5, 10), 5);
        assert_eq!(scroll_to(5, 14, 10), 5);
        assert_eq!(scroll_to(5, 15, 10), 6);
        assert_eq!(scroll_to(0, 3, 0), 3);
    }

    #[test]
    fn fr_14_wheel_scrolls_three_lines_and_stops_at_the_ends() {
        assert_eq!(wheel_scroll(5, 0.0, 20), 5);
        assert_eq!(wheel_scroll(5, 1.0, 20), 2);
        assert_eq!(wheel_scroll(2, 120.0, 20), 0);
        assert_eq!(wheel_scroll(5, -1.0, 20), 8);
        assert_eq!(wheel_scroll(18, -1.0, 20), 19);
        assert_eq!(wheel_scroll(0, -1.0, 0), 0);
    }

    #[test]
    fn fr_26_wheel_belongs_to_the_half_under_the_pointer() {
        let left = Rect::new(0.0, 50.0, 400.0, 500.0);
        let right = Rect::new(400.0, 50.0, 400.0, 500.0);
        for (x, on_left, on_right) in [
            (0.0, true, false),
            (399.0, true, false),
            (400.0, false, true),
            (799.0, false, true),
            (800.0, false, false),
        ] {
            assert_eq!(under_pointer(left, x), on_left, "left half, x {x}");
            assert_eq!(under_pointer(right, x), on_right, "right half, x {x}");
        }
    }

    #[test]
    fn fr_11_selected_columns_of_a_line() {
        assert_eq!(selected_columns(None, 0, 6), None);
        assert_eq!(selected_columns(Some((2, 4)), 0, 6), Some((2, 4)));
        // The line break of the first line is selected too.
        assert_eq!(selected_columns(Some((5, 8)), 0, 6), Some((5, 7)));
        assert_eq!(selected_columns(Some((5, 8)), 7, 2), Some((0, 1)));
        assert_eq!(selected_columns(Some((5, 8)), 10, 6), None);
        assert_eq!(selected_columns(Some((7, 9)), 0, 6), None);
    }

    #[test]
    fn fr_16_characters_without_a_picture_keep_their_cell() {
        assert_eq!(drawable('a'), 'a');
        assert_eq!(drawable('\t'), ' ');
        assert_eq!(drawable('\r'), ' ');
        assert_eq!(drawable('\u{e9}'), '?');
    }
}
