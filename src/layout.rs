//! Parsing of layout files (`--layout <FILE>`, FR-12 and FR-13).

use crate::arena::{Arena, Obstacle, RobotStart};

/// Parses the text of a layout file into an [`Arena`].
///
/// Each line is `robot <x> <y> <angle>` or `obstacle <x> <y> <width> <height>`,
/// with numbers separated by spaces or tabs. Blank lines and lines starting
/// with `#` are ignored, as are leading and trailing whitespace and a carriage
/// return at the end of a line. Robots and obstacles keep the file order.
///
/// # Errors
/// Returns the 1-based number of the first line that is not valid.
pub fn parse_layout(text: &str) -> Result<Arena, usize> {
    let mut arena = Arena::default();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        parse_line(line, &mut arena).ok_or(index + 1)?;
    }
    Ok(arena)
}

/// Adds the robot or obstacle of one trimmed line to `arena`; `None` when the
/// line is not valid.
fn parse_line(line: &str, arena: &mut Arena) -> Option<()> {
    let mut words = line.split_whitespace();
    let kind = words.next()?;
    let numbers: Vec<f64> = words
        .map(|w| w.parse().ok().filter(|n: &f64| n.is_finite()))
        .collect::<Option<_>>()?;
    match (kind, numbers.as_slice()) {
        ("robot", &[x, y, angle]) => arena.robots.push(RobotStart { x, y, angle }),
        ("obstacle", &[x, y, width, height]) => arena.obstacles.push(Obstacle {
            x,
            y,
            width,
            height,
        }),
        _ => return None,
    }
    Some(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::{Obstacle, RobotStart};

    fn robot(x: f64, y: f64, angle: f64) -> RobotStart {
        RobotStart { x, y, angle }
    }

    #[test]
    fn fr_12_empty_input_is_an_empty_arena() {
        assert_eq!(parse_layout(""), Ok(Arena::default()));
    }

    #[test]
    fn fr_12_only_whitespace_is_an_empty_arena() {
        assert_eq!(parse_layout("  \n\t\n \r\n"), Ok(Arena::default()));
    }

    #[test]
    fn fr_12_robot_and_obstacle_lines_keep_file_order() {
        let arena =
            parse_layout("robot 100 300 0\nobstacle 280 250 40 100\nrobot 500 300 1.5\n").unwrap();
        assert_eq!(
            arena.robots,
            vec![robot(100.0, 300.0, 0.0), robot(500.0, 300.0, 1.5)]
        );
        assert_eq!(
            arena.obstacles,
            vec![Obstacle {
                x: 280.0,
                y: 250.0,
                width: 40.0,
                height: 100.0
            }]
        );
    }

    #[test]
    fn fr_12_no_trailing_newline() {
        let arena = parse_layout("robot 100 300 0\nrobot 500 300 0").unwrap();
        assert_eq!(arena.robots.len(), 2);
    }

    #[test]
    fn fr_12_crlf_comments_blank_lines_tabs_and_padding() {
        let text = "# two robots\r\n\r\n  robot\t100 300 0  \r\n\n# second\nrobot 500   300 0";
        let arena = parse_layout(text).unwrap();
        assert_eq!(
            arena.robots,
            vec![robot(100.0, 300.0, 0.0), robot(500.0, 300.0, 0.0)]
        );
        assert!(arena.obstacles.is_empty());
    }

    #[test]
    fn fr_12_decimal_numbers() {
        let arena = parse_layout("obstacle 40.5 10 20.25 30\n").unwrap();
        assert_eq!(arena.obstacles[0].x, 40.5);
        assert_eq!(arena.obstacles[0].width, 20.25);
    }

    #[test]
    fn fr_13_first_bad_line_is_reported() {
        assert_eq!(
            parse_layout("robot 100 300 0\nrobot 500 abc 0\ntree 1 2\n"),
            Err(2)
        );
    }

    #[test]
    fn fr_13_line_numbers_count_ignored_lines() {
        assert_eq!(parse_layout("# c\r\n\r\ntree 1 2\r\n"), Err(3));
    }

    #[test]
    fn fr_13_wrong_number_count_is_invalid() {
        assert_eq!(parse_layout("robot 1 2\n"), Err(1));
        assert_eq!(parse_layout("robot 1 2 3 4\n"), Err(1));
        assert_eq!(parse_layout("obstacle 1 2 3\n"), Err(1));
        assert_eq!(parse_layout("obstacle 1 2 3 4 5\n"), Err(1));
        assert_eq!(parse_layout("robot\n"), Err(1));
    }
}
