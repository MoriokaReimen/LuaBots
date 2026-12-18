//! The text of the edit area of the Code editor (Code editor FR-2, FR-8 and
//! FR-11 to FR-13): the code, the cursor, the selection and the history of
//! changes, with one method per editing action.
//!
//! Places are counted in characters from 0, not in bytes. The buffer never
//! touches the real clipboard: the window code passes the clipboard text in
//! and takes the copied text out.

use std::collections::VecDeque;

use crate::formatter::format_with_cursor;

/// The code of the edit area with its cursor, selection and history of
/// changes.
#[derive(Debug)]
pub struct TextBuffer {
    text: String,
    /// Place of the cursor, in characters.
    cursor: usize,
    /// Place where the selection began; the cursor when nothing is selected.
    anchor: usize,
    /// The changes that undo can take back, the last one at the back.
    changes: VecDeque<Change>,
    /// The changes that undo took back, the last one at the back.
    undone: Vec<Change>,
}

/// One change of the code (FR-13).
#[derive(Debug)]
struct Change {
    /// The code before the change while the change is in
    /// `TextBuffer::changes`, the code after it while in `undone`.
    // shortcut: every change holds the whole code (1000 changes of a robot
    // script are a few megabytes); store only the replaced range if the
    // code can get large.
    text: String,
    cursor_before: usize,
    cursor_after: usize,
}

/// How many changes undo can take back (FR-13).
const HISTORY: usize = 1000;

impl TextBuffer {
    /// The number of characters of the code.
    fn len(&self) -> usize {
        self.text.chars().count()
    }

    /// The byte index of the character place `place`.
    fn byte(&self, place: usize) -> usize {
        let mut indices = self.text.char_indices();
        indices.nth(place).map_or(self.text.len(), |(byte, _)| byte)
    }

    /// The place of the start of the line that holds `place`.
    fn line_start(&self, place: usize) -> usize {
        let before = &self.text[..self.byte(place)];
        before
            .rfind('\n')
            .map_or(0, |byte| before[..=byte].chars().count())
    }

    /// The place of the end of the line that holds `place`, before its line
    /// break.
    fn line_end(&self, place: usize) -> usize {
        let after = &self.text[self.byte(place)..];
        place
            + after
                .split('\n')
                .next()
                .map_or(0, |line| line.chars().count())
    }

    /// Makes `text` the code and puts the cursor at `cursor`, as one change
    /// that undo can take back; the changes taken back are forgotten.
    fn change(&mut self, text: String, cursor: usize) {
        self.changes.push_back(Change {
            text: std::mem::replace(&mut self.text, text),
            cursor_before: self.cursor,
            cursor_after: cursor,
        });
        if self.changes.len() > HISTORY {
            self.changes.pop_front();
        }
        self.undone.clear();
        self.set_cursor(cursor, false);
    }

    /// Replaces the characters from `start` to `end` with `text` and puts
    /// the cursor behind it. One change; no change when nothing is removed
    /// and nothing inserted.
    fn replace(&mut self, start: usize, end: usize, text: &str) {
        if start == end && text.is_empty() {
            return;
        }
        let mut code = self.text.clone();
        code.replace_range(self.byte(start)..self.byte(end), text);
        self.change(code, start + text.chars().count());
    }

    /// Replaces the selected code, or nothing at the cursor, with `text`.
    fn type_text(&mut self, text: &str) {
        let (start, end) = self.selection().unwrap_or((self.cursor, self.cursor));
        self.replace(start, end, text);
    }

    /// A buffer that holds `code`, with the cursor at 0, nothing selected and
    /// no change to take back.
    pub fn new(code: &str) -> Self {
        Self {
            text: code.to_string(),
            cursor: 0,
            anchor: 0,
            undone: Vec::new(),
            changes: VecDeque::new(),
        }
    }

    /// The code.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The place of the cursor, in characters from the start of the code.
    pub fn cursor(&self) -> usize {
        self.cursor
    }

    /// The selected range as `(start, end)` in characters with
    /// `start < end`, or `None` when no code is selected (also when the
    /// selection began at the place of the cursor).
    pub fn selection(&self) -> Option<(usize, usize)> {
        let (start, end) = (self.anchor.min(self.cursor), self.anchor.max(self.cursor));
        (start < end).then_some((start, end))
    }

    /// Replaces the code with `code` as `Load` does (FR-8): the cursor goes
    /// to 0, the selection ends and all changes are forgotten, so that undo
    /// and redo do nothing.
    pub fn reset(&mut self, code: &str) {
        *self = Self::new(code);
    }

    /// Puts the cursor at `place`, as a mouse press (`select` false) or a
    /// drag (`select` true) does (FR-11). A `place` behind the end of the
    /// code means the end.
    ///
    /// With `select` the code between the place where the selection began
    /// (the cursor, when nothing was selected) and `place` is selected;
    /// without it the selection ends.
    pub fn set_cursor(&mut self, place: usize, select: bool) {
        self.cursor = place.min(self.len());
        if !select {
            self.anchor = self.cursor;
        }
    }

    /// Left: moves the cursor one character back; nothing at the start
    /// (FR-2). `select` is whether Shift is held (FR-11), as for
    /// [`TextBuffer::set_cursor`].
    pub fn move_left(&mut self, select: bool) {
        self.set_cursor(self.cursor.saturating_sub(1), select);
    }

    /// Right: moves the cursor one character forward; nothing at the end
    /// (FR-2). `select` is whether Shift is held (FR-11).
    pub fn move_right(&mut self, select: bool) {
        self.set_cursor(self.cursor + 1, select);
    }

    /// Up: moves the cursor to the same column of the line above, or to the
    /// end of that line when it is shorter; nothing on the first line
    /// (FR-2). `select` is whether Shift is held (FR-11).
    pub fn move_up(&mut self, select: bool) {
        let start = self.line_start(self.cursor);
        if let Some(above_end) = start.checked_sub(1) {
            let column = self.line_start(above_end) + self.cursor - start;
            self.set_cursor(column.min(above_end), select);
        }
    }

    /// Down: moves the cursor to the same column of the line below, or to
    /// the end of that line when it is shorter; nothing on the last line
    /// (FR-2). `select` is whether Shift is held (FR-11).
    pub fn move_down(&mut self, select: bool) {
        let end = self.line_end(self.cursor);
        if end < self.len() {
            let column = end + 1 + self.cursor - self.line_start(self.cursor);
            self.set_cursor(column.min(self.line_end(end + 1)), select);
        }
    }

    /// Home: moves the cursor to the start of its line (FR-2). `select` is
    /// whether Shift is held (FR-11).
    pub fn move_home(&mut self, select: bool) {
        self.set_cursor(self.line_start(self.cursor), select);
    }

    /// End: moves the cursor to the end of its line, before the line break
    /// (FR-2). `select` is whether Shift is held (FR-11).
    pub fn move_end(&mut self, select: bool) {
        self.set_cursor(self.line_end(self.cursor), select);
    }

    /// Ctrl+A: selects the whole code and puts the cursor at its end
    /// (FR-11).
    pub fn select_all(&mut self) {
        self.anchor = 0;
        self.cursor = self.len();
    }

    /// Typing: removes the selected code, if any, and inserts `c` at the
    /// cursor (FR-2, FR-12). One change (FR-13).
    pub fn insert_char(&mut self, c: char) {
        self.type_text(c.encode_utf8(&mut [0; 4]));
    }

    /// Enter: removes the selected code, if any, and inserts a line break at
    /// the cursor (FR-2, FR-12). One change (FR-13).
    pub fn enter(&mut self) {
        self.type_text("\n");
    }

    /// Tab: removes the selected code, if any, and inserts two spaces at the
    /// cursor (FR-2, FR-12). One change (FR-13).
    pub fn tab(&mut self) {
        self.type_text("  ");
    }

    /// Backspace: removes the selected code, or else the character before
    /// the cursor (FR-2, FR-12). One change (FR-13); when nothing is removed
    /// it is no change.
    pub fn backspace(&mut self) {
        let (start, end) = self
            .selection()
            .unwrap_or((self.cursor.saturating_sub(1), self.cursor));
        self.replace(start, end, "");
    }

    /// Delete: removes the selected code, or else the character after the
    /// cursor (FR-2, FR-12). One change (FR-13); when nothing is removed it
    /// is no change.
    pub fn delete(&mut self) {
        let after = (self.cursor + 1).min(self.len());
        let (start, end) = self.selection().unwrap_or((self.cursor, after));
        self.replace(start, end, "");
    }

    /// Ctrl+C: returns the selected code for the clipboard, or `None` when
    /// nothing is selected (FR-12). The buffer stays as it is.
    pub fn copy(&self) -> Option<String> {
        let (start, end) = self.selection()?;
        Some(self.text[self.byte(start)..self.byte(end)].to_string())
    }

    /// Ctrl+X: removes the selected code and returns it for the clipboard,
    /// or does nothing and returns `None` when nothing is selected (FR-12).
    /// One change (FR-13).
    pub fn cut(&mut self) -> Option<String> {
        let copied = self.copy()?;
        self.type_text("");
        Some(copied)
    }

    /// Ctrl+V: removes the selected code, if any, and inserts `clipboard`
    /// without its carriage returns at the cursor; the cursor goes behind
    /// the inserted text (FR-12). One change (FR-13).
    pub fn paste(&mut self, clipboard: &str) {
        self.type_text(&clipboard.replace('\r', ""));
    }

    /// Ctrl+Z: takes back the last change, puts the cursor where it was
    /// before that change and ends the selection (FR-13). When there is no
    /// change to take back, the code and the cursor stay as they are and
    /// only the selection ends.
    pub fn undo(&mut self) {
        self.anchor = self.cursor;
        if let Some(mut change) = self.changes.pop_back() {
            std::mem::swap(&mut self.text, &mut change.text);
            self.set_cursor(change.cursor_before, false);
            self.undone.push(change);
        }
    }

    /// Ctrl+Y: makes the change that undo took back last again, puts the
    /// cursor where it was after that change and ends the selection (FR-13).
    /// When no change was taken back, or a new change was made since, the
    /// code and the cursor stay as they are and only the selection ends.
    pub fn redo(&mut self) {
        self.anchor = self.cursor;
        if let Some(mut change) = self.undone.pop() {
            std::mem::swap(&mut self.text, &mut change.text);
            self.set_cursor(change.cursor_after, false);
            self.changes.push_back(change);
        }
    }

    /// The automatic format (FR-17 to FR-19): replaces the code with the
    /// result of [`crate::formatter::format_with_cursor`] and moves the
    /// cursor to the place it gives.
    ///
    /// Returns `true` when the code was altered, which is then one change
    /// (FR-13). Returns `false` when the format would not alter the code
    /// (also on a syntax error); that is no change.
    pub fn apply_format(&mut self) -> bool {
        let (formatted, cursor) = format_with_cursor(&self.text, self.cursor);
        let altered = formatted != self.text;
        if altered {
            self.change(formatted, cursor);
        }
        altered
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three lines of 6, 2 and 6 characters; they start at 0, 7 and 10.
    const LINES: &str = "abcdef\nab\nabcdef";

    /// A buffer that holds `code` with the cursor at `cursor`.
    fn at(code: &str, cursor: usize) -> TextBuffer {
        let mut buffer = TextBuffer::new(code);
        buffer.set_cursor(cursor, false);
        buffer
    }

    /// A buffer that holds `code` with the characters from `from` to `to`
    /// selected and the cursor at `to`.
    fn selected(code: &str, from: usize, to: usize) -> TextBuffer {
        let mut buffer = at(code, from);
        buffer.set_cursor(to, true);
        buffer
    }

    /// The code and the cursor of `buffer`.
    fn state(buffer: &TextBuffer) -> (&str, usize) {
        (buffer.text(), buffer.cursor())
    }

    #[test]
    fn fr_2_new_buffer_has_the_cursor_at_the_start_and_no_selection() {
        let buffer = TextBuffer::new("ab\r\ncd");
        assert_eq!(state(&buffer), ("ab\r\ncd", 0));
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_2_keys_on_empty_code_change_nothing() {
        let mut buffer = TextBuffer::new("");
        buffer.move_left(false);
        buffer.move_right(false);
        buffer.move_up(false);
        buffer.move_down(false);
        buffer.move_home(false);
        buffer.move_end(false);
        buffer.backspace();
        buffer.delete();
        assert_eq!(state(&buffer), ("", 0));
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_2_typing_inserts_at_the_cursor() {
        let mut buffer = at("ab", 1);
        buffer.insert_char('c');
        assert_eq!(state(&buffer), ("acb", 2));
    }

    #[test]
    fn fr_2_enter_inserts_a_line_break_and_tab_two_spaces() {
        let mut buffer = at("ab", 1);
        buffer.enter();
        assert_eq!(state(&buffer), ("a\nb", 2));
        buffer.tab();
        assert_eq!(state(&buffer), ("a\n  b", 4));
    }

    #[test]
    fn fr_2_backspace_removes_the_character_before_the_cursor() {
        let mut buffer = at("abc", 2);
        buffer.backspace();
        assert_eq!(state(&buffer), ("ac", 1));
        buffer.backspace();
        assert_eq!(state(&buffer), ("c", 0));
        buffer.backspace();
        assert_eq!(state(&buffer), ("c", 0));
    }

    #[test]
    fn fr_2_delete_removes_the_character_after_the_cursor() {
        let mut buffer = at("abc", 1);
        buffer.delete();
        assert_eq!(state(&buffer), ("ac", 1));
        buffer.delete();
        assert_eq!(state(&buffer), ("a", 1));
        buffer.delete();
        assert_eq!(state(&buffer), ("a", 1));
    }

    #[test]
    fn fr_2_backspace_at_a_line_start_joins_the_lines() {
        let mut buffer = at("a\nb", 2);
        buffer.backspace();
        assert_eq!(state(&buffer), ("ab", 1));
    }

    #[test]
    fn fr_2_left_and_right_stop_at_the_ends() {
        let mut buffer = at("ab", 1);
        buffer.move_left(false);
        assert_eq!(buffer.cursor(), 0);
        buffer.move_left(false);
        assert_eq!(buffer.cursor(), 0);
        buffer.move_right(false);
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), 2);
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), 2);
    }

    #[test]
    fn fr_2_left_and_right_cross_line_breaks() {
        let mut buffer = at("a\nb", 1);
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), 2);
        buffer.move_left(false);
        assert_eq!(buffer.cursor(), 1);
    }

    #[test]
    fn fr_2_places_are_counted_in_characters_not_bytes() {
        let mut buffer = TextBuffer::new("\u{e9}b");
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), 1);
        buffer.insert_char('\u{e8}');
        assert_eq!(state(&buffer), ("\u{e9}\u{e8}b", 2));
        buffer.move_end(false);
        assert_eq!(buffer.cursor(), 3);
        buffer.backspace();
        buffer.backspace();
        assert_eq!(state(&buffer), ("\u{e9}", 1));
    }

    #[test]
    fn fr_2_down_keeps_the_column_or_goes_to_the_end_of_a_shorter_line() {
        let mut buffer = at(LINES, 5);
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 9);
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 12);
    }

    #[test]
    fn fr_2_down_on_the_last_line_does_nothing() {
        let mut buffer = at(LINES, 12);
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 12);
    }

    #[test]
    fn fr_2_down_reaches_the_empty_line_after_a_trailing_line_break() {
        let mut buffer = at("a\n", 1);
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 2);
        buffer.move_down(false);
        assert_eq!(buffer.cursor(), 2);
    }

    #[test]
    fn fr_2_up_keeps_the_column_or_goes_to_the_end_of_a_shorter_line() {
        let mut buffer = at(LINES, 16);
        buffer.move_up(false);
        assert_eq!(buffer.cursor(), 9);
        buffer.move_up(false);
        assert_eq!(buffer.cursor(), 2);
    }

    #[test]
    fn fr_2_up_on_the_first_line_does_nothing() {
        let mut buffer = at(LINES, 2);
        buffer.move_up(false);
        assert_eq!(buffer.cursor(), 2);
    }

    #[test]
    fn fr_2_home_and_end_stay_on_the_line_of_the_cursor() {
        let mut buffer = at(LINES, 8);
        buffer.move_end(false);
        assert_eq!(buffer.cursor(), 9);
        buffer.move_end(false);
        assert_eq!(buffer.cursor(), 9);
        buffer.move_home(false);
        assert_eq!(buffer.cursor(), 7);
        buffer.move_home(false);
        assert_eq!(buffer.cursor(), 7);
    }

    #[test]
    fn fr_2_end_on_the_last_line_without_line_break_is_the_end_of_the_code() {
        let mut buffer = at(LINES, 10);
        buffer.move_end(false);
        assert_eq!(buffer.cursor(), 16);
    }

    #[test]
    fn fr_11_set_cursor_behind_the_end_means_the_end() {
        let buffer = at("abc", 99);
        assert_eq!(buffer.cursor(), 3);
    }

    #[test]
    fn fr_11_shift_with_an_arrow_selects_from_where_the_selection_began() {
        let mut buffer = at("hello", 3);
        buffer.move_left(true);
        assert_eq!(buffer.cursor(), 2);
        assert_eq!(buffer.selection(), Some((2, 3)));
        buffer.move_left(true);
        assert_eq!(buffer.selection(), Some((1, 3)));
        buffer.move_right(true);
        buffer.move_right(true);
        assert_eq!(buffer.cursor(), 3);
        assert_eq!(buffer.selection(), None);
        buffer.move_right(true);
        assert_eq!(buffer.selection(), Some((3, 4)));
    }

    #[test]
    fn fr_11_shift_with_up_down_home_and_end_selects() {
        let mut buffer = at(LINES, 5);
        buffer.move_down(true);
        assert_eq!(buffer.selection(), Some((5, 9)));
        buffer.move_up(true);
        assert_eq!(buffer.selection(), Some((2, 5)));

        let mut buffer = at(LINES, 8);
        buffer.move_end(true);
        assert_eq!(buffer.selection(), Some((8, 9)));
        buffer.move_home(true);
        assert_eq!(buffer.cursor(), 7);
        assert_eq!(buffer.selection(), Some((7, 8)));
    }

    #[test]
    fn fr_11_moving_without_shift_ends_the_selection() {
        let mut buffer = selected("hello", 0, 2);
        buffer.move_right(false);
        assert_eq!(buffer.cursor(), 3);
        assert_eq!(buffer.selection(), None);

        let mut buffer = selected("hello", 1, 3);
        buffer.move_home(false);
        assert_eq!(buffer.cursor(), 0);
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_11_mouse_press_and_drag_select() {
        let mut buffer = TextBuffer::new("hello");
        buffer.set_cursor(2, false);
        buffer.set_cursor(4, true);
        assert_eq!(buffer.cursor(), 4);
        assert_eq!(buffer.selection(), Some((2, 4)));
        buffer.set_cursor(1, true);
        assert_eq!(buffer.cursor(), 1);
        assert_eq!(buffer.selection(), Some((1, 2)));
        buffer.set_cursor(3, false);
        assert_eq!(buffer.cursor(), 3);
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_11_select_all_selects_the_whole_code() {
        let mut buffer = at("a\nb", 1);
        buffer.select_all();
        assert_eq!(buffer.cursor(), 3);
        assert_eq!(buffer.selection(), Some((0, 3)));
    }

    #[test]
    fn fr_11_select_all_on_empty_code_selects_nothing() {
        let mut buffer = TextBuffer::new("");
        buffer.select_all();
        assert_eq!(buffer.cursor(), 0);
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_12_typing_enter_and_tab_replace_the_selection() {
        let mut buffer = selected("hello", 1, 4);
        buffer.insert_char('x');
        assert_eq!(state(&buffer), ("hxo", 2));
        assert_eq!(buffer.selection(), None);

        let mut buffer = selected("hello", 4, 1);
        buffer.enter();
        assert_eq!(state(&buffer), ("h\no", 2));

        let mut buffer = selected("hello", 1, 4);
        buffer.tab();
        assert_eq!(state(&buffer), ("h  o", 3));
    }

    #[test]
    fn fr_12_backspace_and_delete_remove_only_the_selection() {
        let mut buffer = selected("hello", 1, 3);
        buffer.backspace();
        assert_eq!(state(&buffer), ("hlo", 1));
        assert_eq!(buffer.selection(), None);

        let mut buffer = selected("hello", 3, 1);
        buffer.delete();
        assert_eq!(state(&buffer), ("hlo", 1));
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_12_copy_returns_the_selection_and_changes_nothing() {
        let buffer = selected("hello world", 6, 11);
        assert_eq!(buffer.copy(), Some("world".to_string()));
        assert_eq!(state(&buffer), ("hello world", 11));
    }

    #[test]
    fn fr_12_copy_and_cut_without_selection_do_nothing() {
        let mut buffer = at("hello", 2);
        assert_eq!(buffer.copy(), None);
        assert_eq!(buffer.cut(), None);
        assert_eq!(state(&buffer), ("hello", 2));
    }

    #[test]
    fn fr_12_cut_removes_a_selection_made_backwards() {
        let mut buffer = selected("hello world", 5, 3);
        assert_eq!(buffer.cut(), Some("lo".to_string()));
        assert_eq!(state(&buffer), ("hel world", 3));
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_12_paste_inserts_at_the_cursor_and_moves_behind_the_text() {
        let mut buffer = at("ad", 1);
        buffer.paste("b\r\nc");
        assert_eq!(state(&buffer), ("ab\ncd", 4));
    }

    #[test]
    fn fr_12_paste_replaces_the_selection() {
        let mut buffer = selected("hello", 1, 4);
        buffer.paste("ipp");
        assert_eq!(state(&buffer), ("hippo", 4));
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_13_undo_and_redo_restore_the_code_and_the_cursor() {
        let mut buffer = at("ab", 1);
        buffer.insert_char('c');
        buffer.undo();
        assert_eq!(state(&buffer), ("ab", 1));
        buffer.redo();
        assert_eq!(state(&buffer), ("acb", 2));
    }

    #[test]
    fn fr_13_undo_and_redo_without_changes_do_nothing() {
        let mut buffer = at("ab", 1);
        buffer.undo();
        assert_eq!(state(&buffer), ("ab", 1));
        buffer.redo();
        assert_eq!(state(&buffer), ("ab", 1));
    }

    #[test]
    fn fr_13_changes_are_taken_back_in_reverse_order() {
        let mut buffer = TextBuffer::new("");
        buffer.insert_char('a');
        buffer.insert_char('b');
        buffer.insert_char('c');
        buffer.undo();
        buffer.undo();
        assert_eq!(state(&buffer), ("a", 1));
        buffer.redo();
        assert_eq!(state(&buffer), ("ab", 2));
        buffer.redo();
        assert_eq!(state(&buffer), ("abc", 3));
        buffer.redo();
        assert_eq!(state(&buffer), ("abc", 3));
    }

    #[test]
    fn fr_13_a_new_change_forgets_the_changes_taken_back() {
        let mut buffer = at("ab", 1);
        buffer.insert_char('c');
        buffer.undo();
        buffer.insert_char('d');
        buffer.redo();
        assert_eq!(state(&buffer), ("adb", 2));
    }

    #[test]
    fn fr_13_enter_tab_backspace_and_delete_are_one_change_each() {
        let mut buffer = at("abc", 2);
        buffer.enter();
        buffer.tab();
        buffer.backspace();
        buffer.delete();
        assert_eq!(state(&buffer), ("ab\n ", 4));
        buffer.undo();
        assert_eq!(state(&buffer), ("ab\n c", 4));
        buffer.undo();
        assert_eq!(state(&buffer), ("ab\n  c", 5));
        buffer.undo();
        assert_eq!(state(&buffer), ("ab\nc", 3));
        buffer.undo();
        assert_eq!(state(&buffer), ("abc", 2));
    }

    #[test]
    fn fr_13_paste_and_cut_are_one_change_each() {
        let mut buffer = at("ad", 1);
        buffer.paste("bc\nbc");
        buffer.set_cursor(0, false);
        buffer.set_cursor(3, true);
        assert_eq!(buffer.cut(), Some("abc".to_string()));
        assert_eq!(state(&buffer), ("\nbcd", 0));
        buffer.undo();
        assert_eq!(state(&buffer), ("abc\nbcd", 3));
        buffer.undo();
        assert_eq!(state(&buffer), ("ad", 1));
        buffer.redo();
        assert_eq!(state(&buffer), ("abc\nbcd", 6));
    }

    #[test]
    fn fr_13_replacing_a_selection_is_one_change() {
        let mut buffer = TextBuffer::new("hello world");
        buffer.select_all();
        buffer.insert_char('x');
        buffer.undo();
        assert_eq!(state(&buffer), ("hello world", 11));
        assert_eq!(buffer.selection(), None);
        buffer.redo();
        assert_eq!(state(&buffer), ("x", 1));
    }

    #[test]
    fn fr_13_undo_and_redo_end_the_selection() {
        let mut buffer = TextBuffer::new("ab");
        buffer.insert_char('c');
        buffer.select_all();
        buffer.undo();
        assert_eq!(buffer.selection(), None);
        buffer.select_all();
        buffer.redo();
        assert_eq!(buffer.selection(), None);
        assert_eq!(state(&buffer), ("cab", 1));
    }

    #[test]
    fn fr_13_undo_without_a_change_ends_the_selection() {
        let mut buffer = selected("hello", 1, 3);
        buffer.undo();
        assert_eq!(buffer.selection(), None);
        assert_eq!(state(&buffer), ("hello", 3));
    }

    #[test]
    fn fr_13_redo_without_a_change_ends_the_selection() {
        let mut buffer = selected("hello", 3, 1);
        buffer.redo();
        assert_eq!(buffer.selection(), None);
        assert_eq!(state(&buffer), ("hello", 1));
    }

    #[test]
    fn fr_13_a_key_that_removes_nothing_is_no_change() {
        let mut buffer = TextBuffer::new("ab");
        buffer.insert_char('c');
        buffer.set_cursor(0, false);
        buffer.backspace();
        assert_eq!(buffer.cut(), None);
        buffer.set_cursor(3, false);
        buffer.delete();
        buffer.undo();
        assert_eq!(state(&buffer), ("ab", 0));
    }

    #[test]
    fn fr_13_the_last_1000_changes_can_be_taken_back() {
        let mut buffer = TextBuffer::new("");
        for _ in 0..1000 {
            buffer.insert_char('a');
        }
        assert_eq!(buffer.cursor(), 1000);
        for _ in 0..1000 {
            buffer.undo();
        }
        assert_eq!(state(&buffer), ("", 0));
    }

    #[test]
    fn fr_8_reset_replaces_the_code_and_puts_the_cursor_at_the_start() {
        let mut buffer = selected("hello", 1, 4);
        buffer.reset("x = 1\r\ny = 2");
        assert_eq!(state(&buffer), ("x = 1\r\ny = 2", 0));
        assert_eq!(buffer.selection(), None);
    }

    #[test]
    fn fr_8_reset_forgets_the_changes() {
        let mut buffer = TextBuffer::new("ab");
        buffer.insert_char('c');
        buffer.insert_char('d');
        buffer.undo();
        buffer.reset("xyz");
        buffer.undo();
        assert_eq!(state(&buffer), ("xyz", 0));
        buffer.redo();
        assert_eq!(state(&buffer), ("xyz", 0));
    }

    #[test]
    fn fr_17_format_is_one_change_that_undo_takes_back() {
        let mut buffer = at("local   x=1", 9);
        assert!(buffer.apply_format());
        assert_eq!(state(&buffer), ("local x = 1\n", 7));
        buffer.undo();
        assert_eq!(state(&buffer), ("local   x=1", 9));
        buffer.redo();
        assert_eq!(state(&buffer), ("local x = 1\n", 7));
    }

    #[test]
    fn fr_17_format_that_alters_nothing_is_no_change() {
        let mut buffer = at("a = 1\n", 1);
        buffer.insert_char('b');
        assert!(!buffer.apply_format());
        assert_eq!(buffer.text(), "ab = 1\n");
        buffer.undo();
        assert_eq!(state(&buffer), ("a = 1\n", 1));
    }

    #[test]
    fn fr_18_format_of_a_syntax_error_keeps_the_code_and_the_cursor() {
        let mut buffer = at("x   = (", 3);
        assert!(!buffer.apply_format());
        assert_eq!(state(&buffer), ("x   = (", 3));
        buffer.undo();
        assert_eq!(state(&buffer), ("x   = (", 3));
    }
}
