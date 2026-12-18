//! `luabots-sim`: runs one match without a window and prints the report.
#![warn(missing_docs)]
#![forbid(unsafe_code)]

use std::process::ExitCode;

use clap::Parser;
use luabots::arena::{self, Arena};
use luabots::battle::Match;
use luabots::layout::parse_layout;
use luabots::script::Script;

/// Runs one match between 2 to 8 Lua-controlled robots and prints the result.
#[derive(Parser)]
struct Args {
    /// Seed of the generated arena and of `math.random`.
    #[arg(long, value_name = "N", default_value_t = 0)]
    seed: u64,
    /// Layout file with the robot starts and the obstacles.
    #[arg(long, value_name = "FILE")]
    layout: Option<String>,
    /// One Lua file per robot (2 to 8).
    #[arg(value_name = "LUA_FILE")]
    files: Vec<String>,
}

fn main() -> ExitCode {
    let args = Args::parse();
    let count = args.files.len();
    if !(2..=8).contains(&count) {
        eprintln!("error: expected 2 to 8 Lua files, got {count}");
        return ExitCode::from(2);
    }
    match run(&args) {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            ExitCode::FAILURE
        }
    }
}

/// Runs the match and returns the report of FR-3, or the message of a file
/// error (FR-6 to FR-9, FR-13). FR-36 lines go to stderr while it runs.
fn run(args: &Args) -> Result<String, String> {
    let arena = match &args.layout {
        Some(path) => read_layout(path, args.files.len())?,
        None => arena::generate(args.seed, args.files.len()),
    };
    let scripts = (1..)
        .zip(&args.files)
        .map(|(id, path)| Script::load(path, args.seed, id))
        .collect::<Result<Vec<_>, _>>()?;
    let mut game = Match::new(scripts, arena);
    while game.result().is_none() {
        for line in game.step() {
            eprintln!("{line}");
        }
    }
    Ok(report(args.seed, &game))
}

/// Reads the layout file at `path` and checks its robot count (FR-13).
fn read_layout(path: &str, robot_count: usize) -> Result<Arena, String> {
    let text = std::fs::read_to_string(path).map_err(|_| format!("{path}: cannot read file"))?;
    let arena =
        parse_layout(&text).map_err(|line| format!("{path}:{line}: invalid layout line"))?;
    let found = arena.robots.len();
    if found != robot_count {
        return Err(format!(
            "{path}: expected {robot_count} robot lines, found {found}"
        ));
    }
    Ok(arena)
}

/// The report of FR-3 for an ended match.
fn report(seed: u64, game: &Match) -> String {
    let mut lines = vec![format!("seed: {seed}")];
    for o in game.obstacles() {
        lines.push(format!(
            "obstacle: x={} y={} width={} height={}",
            o.x, o.y, o.width, o.height
        ));
    }
    lines.push(format!("frames: {}", game.frames()));
    lines.push(format!("result: {}", game.result().unwrap_or_default()));
    for r in game.robots() {
        lines.push(match r.destroyed_at {
            Some(frame) => format!("robot {}: destroyed at frame {frame}", r.id),
            None => format!(
                "robot {}: hp={} x={:.2} y={:.2} angle={:.2}",
                r.id, r.hp, r.x, r.y, r.angle
            ),
        });
    }
    lines.join("\n") + "\n"
}
