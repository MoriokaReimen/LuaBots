//! Integration tests for `specs/battle/requirement.md`: one test per AC.

use std::process::Command;

const IDLE_REPORT: &str = "seed: 0\n\
frames: 3600\n\
result: draw 1 2\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: hp=100 x=500.00 y=300.00 angle=0.00\n";

/// Absolute path of a fixture in `specs/battle/`.
fn fx(name: &str) -> String {
    format!("{}/specs/battle/{name}", env!("CARGO_MANIFEST_DIR"))
}

/// Runs `luabots-sim` and returns (stdout, stderr, exit code).
fn run(args: &[&str]) -> (String, String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_luabots-sim"))
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()
        .expect("luabots-sim starts");
    (
        String::from_utf8(out.stdout).expect("stdout is UTF-8"),
        String::from_utf8(out.stderr).expect("stderr is UTF-8"),
        out.status.code().expect("exit code"),
    )
}

/// Runs `luabots-sim --layout <layout> <luas>` with fixture names.
fn sim(layout: &str, luas: &[&str]) -> (String, String, i32) {
    let mut args = vec!["--layout".to_string(), fx(layout)];
    args.extend(luas.iter().map(|l| fx(l)));
    run(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Runs `luabots-sim --seed <seed> <luas>` (generated arena) with fixture names.
fn seeded(seed: u64, luas: &[&str]) -> (String, String, i32) {
    let mut args = vec!["--seed".to_string(), seed.to_string()];
    args.extend(luas.iter().map(|l| fx(l)));
    run(&args.iter().map(String::as_str).collect::<Vec<_>>())
}

/// Whole stdout, empty stderr, exit code 0.
fn check_report(layout: &str, luas: &[&str], stdout: &str) {
    assert_eq!(sim(layout, luas), (stdout.to_string(), String::new(), 0));
}

/// One stdout line starting with `prefix`, empty stderr, exit code 0.
fn check_line(layout: &str, luas: &[&str], prefix: &str, line: &str) {
    let (stdout, stderr, code) = sim(layout, luas);
    assert_eq!((stderr.as_str(), code), ("", 0), "stdout: {stdout}");
    let found: Vec<&str> = stdout.lines().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(found, [line], "stdout: {stdout}");
}

/// Whole stderr (`lines` joined, each ending in a line feed) and exit code 0.
fn check_stderr(layout: &str, luas: &[&str], lines: &[&str]) {
    let (stdout, stderr, code) = sim(layout, luas);
    let expected: String = lines.iter().map(|l| format!("{l}\n")).collect();
    assert_eq!((stderr, code), (expected, 0), "stdout: {stdout}");
}

/// Contract C-2 failure: empty stdout, one `error: <message>` line, exit code 1.
fn check_error(layout: &str, luas: &[&str], message: &str) {
    assert_eq!(
        sim(layout, luas),
        (String::new(), format!("error: {message}\n"), 1)
    );
}

/// The numbers after each `=` of a report line such as `obstacle: x=1 y=2 ...`.
fn values(line: &str) -> Vec<&str> {
    line.split_whitespace()
        .filter_map(|word| word.split_once('=').map(|(_, v)| v))
        .collect()
}

/// A generated 8-robot arena read back from the report (AC-19 to AC-21).
struct Generated {
    /// Raw `x y width height` texts of every `obstacle:` line.
    obstacle_texts: Vec<Vec<String>>,
    /// `[x, y, width, height]` of every obstacle.
    obstacles: Vec<[f64; 4]>,
    /// The `robot` lines.
    robot_lines: Vec<String>,
}

fn generated(seed: u64) -> Generated {
    let (stdout, stderr, code) = seeded(seed, &["idle.lua"; 8]);
    assert_eq!((stderr.as_str(), code), ("", 0), "seed {seed}: {stdout}");
    let obstacle_texts: Vec<Vec<String>> = stdout
        .lines()
        .filter(|l| l.starts_with("obstacle: "))
        .map(|l| values(l).into_iter().map(String::from).collect())
        .collect();
    let obstacles = obstacle_texts
        .iter()
        .map(|t| {
            let n: Vec<f64> = t.iter().map(|v| v.parse().expect("number")).collect();
            [n[0], n[1], n[2], n[3]]
        })
        .collect();
    let robot_lines = stdout
        .lines()
        .filter(|l| l.starts_with("robot "))
        .map(String::from)
        .collect();
    Generated {
        obstacle_texts,
        obstacles,
        robot_lines,
    }
}

/// Shortest distance between two rectangles `[x, y, width, height]`.
fn rect_gap(a: &[f64; 4], b: &[f64; 4]) -> f64 {
    let dx = (b[0] - (a[0] + a[2])).max(a[0] - (b[0] + b[2])).max(0.0);
    let dy = (b[1] - (a[1] + a[3])).max(a[1] - (b[1] + b[3])).max(0.0);
    dx.hypot(dy)
}

/// Distance from a point to the nearest point of a rectangle.
fn point_gap(x: f64, y: f64, r: &[f64; 4]) -> f64 {
    let dx = (r[0] - x).max(x - (r[0] + r[2])).max(0.0);
    let dy = (r[1] - y).max(y - (r[1] + r[3])).max(0.0);
    dx.hypot(dy)
}

// --- Command and loading ---

#[test]
fn ac_1_idle_duel_prints_the_idle_report() {
    check_report("duel.layout", &["idle.lua", "idle.lua"], IDLE_REPORT);
}

#[test]
fn ac_2_one_lua_file_is_rejected() {
    assert_eq!(
        run(&[&fx("idle.lua")]),
        (
            String::new(),
            "error: expected 2 to 16 Lua files, got 1\n".to_string(),
            2
        )
    );
}

#[test]
fn ac_3_seventeen_lua_files_are_rejected() {
    let idle = fx("idle.lua");
    assert_eq!(
        run(&[idle.as_str(); 17]),
        (
            String::new(),
            "error: expected 2 to 16 Lua files, got 17\n".to_string(),
            2
        )
    );
}

#[test]
fn ac_74_sixteen_lua_files_run_a_match() {
    let (stdout, stderr, code) = seeded(1, &["idle.lua"; 16]);
    assert_eq!((stderr.as_str(), code), ("", 0), "stdout: {stdout}");
    let robots = stdout.lines().filter(|l| l.starts_with("robot ")).count();
    assert_eq!(robots, 16, "stdout: {stdout}");
}

#[test]
fn ac_4_non_numeric_seed_is_rejected() {
    let idle = fx("idle.lua");
    let (stdout, _stderr, code) = run(&["--seed", "abc", &idle, &idle]);
    assert_eq!((stdout.as_str(), code), ("", 2));
}

#[test]
fn ac_5_missing_lua_file() {
    check_error(
        "duel.layout",
        &["idle.lua", "missing.lua"],
        &format!("{}: cannot read file", fx("missing.lua")),
    );
}

#[test]
fn ac_6_syntax_error_is_one_error_line() {
    let (stdout, stderr, code) = sim("duel.layout", &["idle.lua", "syntax-error.lua"]);
    assert_eq!((stdout.as_str(), code), ("", 1), "stderr: {stderr}");
    let prefix = format!("error: {}: ", fx("syntax-error.lua"));
    assert!(stderr.starts_with(&prefix), "stderr: {stderr}");
    assert!(stderr.len() > prefix.len() + 1, "stderr: {stderr}");
    assert!(stderr.ends_with('\n'), "stderr: {stderr}");
    assert_eq!(stderr.lines().count(), 1, "stderr: {stderr}");
}

#[test]
fn ac_7_top_level_error_message() {
    check_error(
        "duel.layout",
        &["top-level-error.lua", "idle.lua"],
        &format!("{}: bad", fx("top-level-error.lua")),
    );
}

#[test]
fn ac_8_update_not_defined() {
    check_error(
        "duel.layout",
        &["no-update.lua", "idle.lua"],
        &format!("{}: function 'update' is not defined", fx("no-update.lua")),
    );
}

#[test]
fn ac_9_top_level_instruction_limit() {
    check_error(
        "duel.layout",
        &["top-level-loop.lua", "idle.lua"],
        &format!("{}: instruction limit exceeded", fx("top-level-loop.lua")),
    );
}

#[test]
fn ac_10_first_failing_lua_file_is_reported() {
    check_error(
        "duel.layout",
        &["no-update.lua", "missing.lua"],
        &format!("{}: function 'update' is not defined", fx("no-update.lua")),
    );
}

// --- Arena ---

#[test]
fn ac_11_comments_blank_lines_and_crlf_are_ignored() {
    check_report("commented.layout", &["idle.lua", "idle.lua"], IDLE_REPORT);
}

#[test]
fn ac_12_invalid_layout_line() {
    check_error(
        "bad-line.layout",
        &["idle.lua", "idle.lua"],
        &format!("{}:2: invalid layout line", fx("bad-line.layout")),
    );
}

#[test]
fn ac_13_robot_line_count_mismatch() {
    check_error(
        "duel.layout",
        &["idle.lua", "idle.lua", "idle.lua"],
        &format!("{}: expected 3 robot lines, found 2", fx("duel.layout")),
    );
}

#[test]
fn ac_14_missing_layout_file() {
    check_error(
        "missing.layout",
        &["idle.lua", "idle.lua"],
        &format!("{}: cannot read file", fx("missing.layout")),
    );
}

#[test]
fn ac_15_layout_is_checked_before_lua_files() {
    check_error(
        "bad-line.layout",
        &["missing.lua", "idle.lua"],
        &format!("{}:2: invalid layout line", fx("bad-line.layout")),
    );
}

#[test]
fn ac_16_obstacle_line_in_report() {
    let expected = IDLE_REPORT.replacen(
        "seed: 0\n",
        "seed: 0\nobstacle: x=280 y=250 width=40 height=100\n",
        1,
    );
    check_report("blocked-shot.layout", &["idle.lua", "idle.lua"], &expected);
}

#[test]
fn ac_17_same_seed_gives_same_report() {
    let first = seeded(3, &["idle.lua"; 4]);
    let second = seeded(3, &["idle.lua"; 4]);
    assert_eq!((first.1.as_str(), first.2), ("", 0));
    assert_eq!(first, second);
    assert_eq!(first.0.lines().next(), Some("seed: 3"));
}

#[test]
fn ac_18_different_seeds_give_different_obstacles() {
    let obstacles = |seed| {
        let (stdout, stderr, code) = seeded(seed, &["idle.lua"; 2]);
        assert_eq!((stderr.as_str(), code), ("", 0), "seed {seed}");
        stdout
            .lines()
            .filter(|l| l.starts_with("obstacle: "))
            .map(String::from)
            .collect::<Vec<_>>()
    };
    assert_ne!(obstacles(1), obstacles(2));
}

#[test]
fn ac_19_generated_obstacle_count_and_size() {
    for seed in 1..=5 {
        let arena = generated(seed);
        assert!(
            (5..=10).contains(&arena.obstacles.len()),
            "seed {seed}: {} obstacles",
            arena.obstacles.len()
        );
        for (text, o) in arena.obstacle_texts.iter().zip(&arena.obstacles) {
            assert_eq!(text.len(), 4, "seed {seed}: {text:?}");
            for v in text {
                assert!(
                    !v.is_empty() && v.bytes().all(|b| b.is_ascii_digit()),
                    "seed {seed}: {text:?}"
                );
            }
            assert!((40.0..=160.0).contains(&o[2]), "seed {seed}: {o:?}");
            assert!((40.0..=160.0).contains(&o[3]), "seed {seed}: {o:?}");
        }
    }
}

#[test]
fn ac_20_generated_obstacles_keep_their_distance() {
    for seed in 1..=5 {
        let obstacles = generated(seed).obstacles;
        assert!(!obstacles.is_empty(), "seed {seed}");
        for (i, o) in obstacles.iter().enumerate() {
            assert!(o[0] >= 48.0 && o[1] >= 48.0, "seed {seed}: {o:?}");
            assert!(o[0] + o[2] <= 1872.0, "seed {seed}: {o:?}");
            assert!(o[1] + o[3] <= 1392.0, "seed {seed}: {o:?}");
            for other in &obstacles[i + 1..] {
                assert!(rect_gap(o, other) >= 48.0, "seed {seed}: {o:?} {other:?}");
            }
        }
    }
}

#[test]
fn ac_21_generated_robot_starts() {
    for seed in 1..=5 {
        let arena = generated(seed);
        assert_eq!(arena.robot_lines.len(), 8, "seed {seed}");
        let mut robots: Vec<(f64, f64)> = Vec::new();
        for (i, line) in arena.robot_lines.iter().enumerate() {
            let prefix = format!("robot {}: hp=100 x=", i + 1);
            assert!(line.starts_with(&prefix), "seed {seed}: {line}");
            let v = values(line);
            assert!(v[1].ends_with(".00"), "seed {seed}: {line}");
            assert!(v[2].ends_with(".00"), "seed {seed}: {line}");
            let (x, y): (f64, f64) = (v[1].parse().unwrap(), v[2].parse().unwrap());
            assert!((24.0..=1896.0).contains(&x), "seed {seed}: {line}");
            assert!((24.0..=1416.0).contains(&y), "seed {seed}: {line}");
            for o in &arena.obstacles {
                assert!(point_gap(x, y, o) >= 24.0, "seed {seed}: {line} {o:?}");
            }
            for &(ox, oy) in &robots {
                let d: f64 = (x - ox).hypot(y - oy);
                assert!(d >= 200.0, "seed {seed}: {line} vs ({ox}, {oy})");
            }
            robots.push((x, y));
        }
    }
}

// AC-22 gives the upper bound as the literal 6.2832.
#[allow(clippy::approx_constant)]
#[test]
fn ac_22_generated_start_angle_is_in_range() {
    let (stdout, stderr, code) = seeded(1, &["angle-probe.lua", "idle.lua"]);
    assert_eq!(code, 0, "stdout: {stdout} stderr: {stderr}");
    let angle = stderr
        .strip_prefix("robot 1: frame 0: ")
        .and_then(|rest| rest.strip_suffix('\n'))
        .unwrap_or_else(|| panic!("unexpected stderr: {stderr:?}"));
    assert!(
        !angle.is_empty() && angle.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
        "stderr: {stderr:?}"
    );
    let a: f64 = angle.parse().expect("decimal number");
    assert!((0.0..=6.2832).contains(&a), "angle {a}");
}

// --- Movement ---

#[test]
fn ac_23_half_speed_for_20_frames() {
    check_line(
        "duel.layout",
        &["half-speed-20.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=150.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_24_turn_then_step() {
    check_line(
        "duel.layout",
        &["turn-then-step.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=100.00 y=305.00 angle=1.57",
    );
}

#[test]
fn ac_25_robot_stops_at_field_edge() {
    check_line(
        "wall.layout",
        &["drive.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=1896.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_26_robot_stops_at_other_robot() {
    let (stdout, stderr, code) = sim("bump-robot.layout", &["drive.lua", "idle.lua"]);
    assert_eq!((stderr.as_str(), code), ("", 0), "stdout: {stdout}");
    let robots: Vec<&str> = stdout.lines().filter(|l| l.starts_with("robot ")).collect();
    assert_eq!(
        robots,
        [
            "robot 1: hp=100 x=150.00 y=300.00 angle=0.00",
            "robot 2: hp=100 x=200.00 y=300.00 angle=0.00"
        ]
    );
}

#[test]
fn ac_27_robot_stops_at_obstacle() {
    check_line(
        "bump-obstacle.layout",
        &["drive.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=175.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_28_robot_slides_along_obstacle() {
    check_line(
        "slide.layout",
        &["drive-10.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=173.54 y=335.36 angle=0.79",
    );
}

#[test]
fn ac_29_boost_triples_speed_until_reserve_is_empty() {
    check_line(
        "duel.layout",
        &["boost.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=260.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_30_boost_reserve_drains_and_refills() {
    check_stderr(
        "duel.layout",
        &["boost-probe.lua", "idle.lua"],
        &["robot 1: frame 20: 95.0"],
    );
}

// --- Weapons and bullets ---

#[test]
fn ac_31_one_cannon_shot_hits() {
    check_report(
        "duel.layout",
        &["cannon-once.lua", "idle.lua"],
        "seed: 0\n\
frames: 3600\n\
result: win 1\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: hp=80 x=500.00 y=300.00 angle=0.00\n",
    );
}

#[test]
fn ac_32_both_weapons_fire_in_one_frame() {
    check_line(
        "duel.layout",
        &["both-once.lua", "idle.lua"],
        "robot 2:",
        "robot 2: hp=78 x=500.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_33_cannon_fire_interval() {
    check_line(
        "duel.layout",
        &["cannon-150.lua", "idle.lua"],
        "robot 2:",
        "robot 2: hp=60 x=500.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_34_machine_gun_fire_interval() {
    check_line(
        "duel.layout",
        &["mg-50.lua", "idle.lua"],
        "robot 2:",
        "robot 2: hp=80 x=500.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_35_cannon_reload_and_last_robot_wins() {
    check_report(
        "three-in-line.layout",
        &["cannon-always.lua", "idle.lua", "idle.lua"],
        "seed: 0\n\
frames: 1121\n\
result: win 1\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: destroyed at frame 418\n\
robot 3: destroyed at frame 1120\n",
    );
}

#[test]
fn ac_36_machine_gun_reload_and_win() {
    check_report(
        "duel.layout",
        &["mg-always.lua", "idle.lua"],
        "seed: 0\n\
frames: 453\n\
result: win 1\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: destroyed at frame 452\n",
    );
}

#[test]
fn ac_37_cannon_ammo_and_wait_after_a_shot() {
    check_stderr(
        "duel.layout",
        &["cannon-probe.lua", "idle.lua"],
        &["robot 1: frame 1: 4 99"],
    );
}

#[test]
fn ac_38_machine_gun_reload_state() {
    check_stderr(
        "far.layout",
        &["mg-reload-probe.lua", "idle.lua"],
        &["robot 1: frame 395: 0 199 40 0"],
    );
}

#[test]
fn ac_39_obstacle_blocks_the_shot() {
    check_line(
        "blocked-shot.layout",
        &["cannon-once.lua", "idle.lua"],
        "result:",
        "result: draw 1 2",
    );
}

#[test]
fn ac_40_no_survivors() {
    check_report(
        "face-off.layout",
        &["cannon-always.lua", "cannon-always.lua"],
        "seed: 0\n\
frames: 419\n\
result: no survivors\n\
robot 1: destroyed at frame 418\n\
robot 2: destroyed at frame 418\n",
    );
}

#[test]
fn ac_41_bullet_leaving_the_field_is_removed() {
    check_stderr(
        "near-wall.layout",
        &["bullet-count-5.lua", "idle.lua"],
        &["robot 1: frame 5: 0 1 1 1 1 0"],
    );
}

// --- Lua script ---

#[test]
fn ac_42_sandbox_globals_have_the_fr_33_types() {
    check_stderr(
        "duel.layout",
        &["sandbox-probe.lua", "idle.lua"],
        &[
            "robot 1: frame 0: nil nil nil nil nil table table nil nil nil function nil nil nil nil nil table table table",
        ],
    );
}

#[test]
fn ac_43_globals_persist_per_robot() {
    check_stderr(
        "duel.layout",
        &["counter.lua", "counter.lua"],
        &["robot 1: frame 2: 3", "robot 2: frame 2: 3"],
    );
}

#[test]
fn ac_44_math_random_is_seeded() {
    let first = seeded(7, &["random-walk.lua"; 3]);
    let second = seeded(7, &["random-walk.lua"; 3]);
    assert_eq!((first.1.as_str(), first.2), ("", 0));
    assert!(!first.0.is_empty());
    assert_eq!(first, second);
}

#[test]
fn ac_45_update_error_is_reported_once() {
    assert_eq!(
        sim("duel.layout", &["error-always.lua", "idle.lua"]),
        (
            IDLE_REPORT.to_string(),
            "robot 1: frame 0: boom\n".to_string(),
            0
        )
    );
}

#[test]
fn ac_46_update_instruction_limit() {
    assert_eq!(
        sim("duel.layout", &["loop-once.lua", "idle.lua"]),
        (
            IDLE_REPORT.to_string(),
            "robot 1: frame 0: instruction limit exceeded\n".to_string(),
            0
        )
    );
}

#[test]
fn ac_47_update_memory_limit() {
    assert_eq!(
        sim("duel.layout", &["memory-once.lua", "idle.lua"]),
        (
            IDLE_REPORT.to_string(),
            "robot 1: frame 0: memory limit exceeded\n".to_string(),
            0
        )
    );
}

#[test]
fn ac_48_throttle_and_turn_are_clamped() {
    check_line(
        "duel.layout",
        &["clamp.lua", "idle.lua"],
        "robot 1:",
        "robot 1: hp=100 x=104.94 y=299.22 angle=6.13",
    );
}

#[test]
fn ac_49_wrong_value_types_count_as_defaults() {
    check_report("duel.layout", &["wrong-types.lua", "idle.lua"], IDLE_REPORT);
}

#[test]
fn ac_50_non_table_return_counts_as_empty() {
    check_report("duel.layout", &["not-a-table.lua", "idle.lua"], IDLE_REPORT);
}

#[test]
fn ac_51_changing_input_has_no_effect() {
    check_report("duel.layout", &["mutate.lua", "idle.lua"], IDLE_REPORT);
}

#[test]
fn ac_52_input_self() {
    check_stderr(
        "duel.layout",
        &["self-probe.lua", "idle.lua"],
        &["robot 1: frame 0: 1 100.00 300.00 0.00 0.00 0.00 100 100.0 5 0 40 0"],
    );
}

#[test]
fn ac_53_input_frame_field_and_view_radius() {
    check_stderr(
        "duel.layout",
        &["top-probe.lua", "idle.lua"],
        &["robot 1: frame 3: 3 1920 1440 400"],
    );
}

#[test]
fn ac_54_enemy_in_view() {
    check_stderr(
        "duel.layout",
        &["enemy-probe.lua", "idle.lua"],
        &["robot 1: frame 1: 2 500.00 300.00 0.00 0.00 0.00 100"],
    );
}

#[test]
fn ac_55_enemy_out_of_view() {
    check_stderr(
        "far.layout",
        &["enemy-probe.lua", "idle.lua"],
        &["robot 1: frame 1: none"],
    );
}

#[test]
fn ac_56_enemy_velocity() {
    check_stderr(
        "approach.layout",
        &["enemy-probe.lua", "drive.lua"],
        &["robot 1: frame 1: 2 305.00 300.00 100.00 0.00 0.00 100"],
    );
}

#[test]
fn ac_57_obstacle_in_view() {
    check_stderr(
        "obstacle-view.layout",
        &["obstacle-probe.lua", "idle.lua"],
        &["robot 1: frame 0: 1 500 250 40 100"],
    );
}

#[test]
fn ac_58_input_bullets() {
    check_stderr(
        "duel.layout",
        &["bullet-probe.lua", "idle.lua"],
        &["robot 1: frame 1: 1 120.00 300.00 400.00 0.00 cannon 1"],
    );
}

#[test]
fn ac_59_bullet_enters_view() {
    check_stderr(
        "bullet-view.layout",
        &["cannon-once.lua", "bullet-count-2.lua"],
        &["robot 2: frame 2: 0 0 1"],
    );
}

#[test]
fn ac_62_print_writes_robot_lines_to_stderr() {
    assert_eq!(
        sim("duel.layout", &["print.lua", "idle.lua"]),
        (
            IDLE_REPORT.to_string(),
            "robot 1: loaded\nrobot 1: hello\nrobot 1: 1\tnil\ttrue\nrobot 1: first\n".to_string(),
            0
        )
    );
}

/// Idle report, the single stderr line `robot 1: frame 0: <message>`, exit code 0.
fn check_limit(lua: &str, message: &str) {
    assert_eq!(
        sim("duel.layout", &[lua, "idle.lua"]),
        (
            IDLE_REPORT.to_string(),
            format!("robot 1: frame 0: {message}\n"),
            0
        )
    );
}

#[test]
fn ac_63_instruction_limit_counts_inside_a_coroutine() {
    check_limit("coroutine-loop.lua", "instruction limit exceeded");
}

#[test]
fn ac_64_script_is_stopped_after_resume_returned_the_limit_error() {
    check_limit("coroutine-catch.lua", "instruction limit exceeded");
}

#[test]
fn ac_65_memory_limit_counts_inside_a_coroutine() {
    check_limit("coroutine-memory.lua", "memory limit exceeded");
}

#[test]
fn ac_66_coroutine_and_utf8_libraries_work() {
    check_stderr(
        "duel.layout",
        &["stdlib-probe.lua", "idle.lua"],
        &["robot 1: frame 0: 3 2"],
    );
}

// --- Sample bots ---

#[test]
fn ac_60_sample_bots_run_without_error() {
    // `run` starts the binary in the repository root, so the paths are as in the AC.
    let (stdout, stderr, code) = run(&[
        "--seed",
        "1",
        "bots/hunter.lua",
        "bots/patrol.lua",
        "bots/sitting-duck.lua",
    ]);
    assert_eq!((stderr.as_str(), code), ("", 0), "stdout: {stdout}");
    assert_eq!(stdout.lines().next(), Some("seed: 1"));
}

// --- Beyond the ACs ---

/// Runs a duel of a temporary bot with body `code` (in a directory named
/// after `test`) against `idle.lua`.
fn sim_temp_bot(test: &str, code: &str) -> (String, String, i32) {
    let dir = std::env::temp_dir().join(format!("luabots-{test}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary directory");
    let bot = dir.join("bot.lua");
    std::fs::write(&bot, code).expect("temporary bot");
    let result = run(&[
        "--layout",
        &fx("duel.layout"),
        bot.to_str().expect("UTF-8 path"),
        &fx("idle.lua"),
    ]);
    std::fs::remove_dir_all(&dir).expect("clean up");
    result
}

/// The match ends with the idle report and exactly one FR-36 line of robot 1.
fn check_one_error_line(result: (String, String, i32)) {
    let (stdout, stderr, code) = result;
    assert_eq!(
        (stdout.as_str(), code),
        (IDLE_REPORT, 0),
        "stderr: {stderr}"
    );
    assert!(stderr.starts_with("robot 1: frame 0: "), "stderr: {stderr}");
    assert_eq!(stderr.lines().count(), 1, "stderr: {stderr}");
}

#[test]
fn fr_33_close_handler_cannot_be_installed() {
    check_one_error_line(sim_temp_bot(
        "close-table",
        "function update(input)
  if input.frame == 0 then
    while true do
      local x <close> = setmetatable({}, {__close = function() error('swallowed') end})
      while true do end
    end
  end
  return {}
end
",
    ));
}

#[test]
fn fr_33_string_metatable_cannot_get_a_close_handler() {
    check_one_error_line(sim_temp_bot(
        "close-string",
        "function update(input)
  if input.frame == 0 then
    string.__close = error
    local x <close> = 's'
    while true do end
  end
  return {}
end
",
    ));
}

#[test]
fn fr_33_gc_handler_cannot_be_installed() {
    check_one_error_line(sim_temp_bot(
        "gc",
        "function update(input)
  if input.frame == 0 then
    setmetatable({}, {__gc = function() while true do end end})
  end
  return {}
end
",
    ));
}

#[test]
fn fr_33_errors_cannot_be_caught_with_pcall() {
    check_one_error_line(sim_temp_bot(
        "pcall-loop",
        "function update(input)
  if input.frame == 0 then
    while true do
      pcall(function() while true do end end)
    end
  end
  return {}
end
",
    ));
}

#[test]
fn fr_33_pcall_with_many_results_does_not_abort() {
    check_one_error_line(sim_temp_bot(
        "pcall-many",
        "function update(input)
  if input.frame == 0 then
    local t = {}
    for i = 1, 60 do t[i] = i end
    local r = { pcall(table.unpack, t) }
    error('results=' .. #r, 0)
  end
  return {}
end
",
    ));
}

#[test]
fn fr_37_state_stays_usable_after_the_instruction_limit() {
    // Hits the limit in frames 0 and 5 and drives in the other frames below 10.
    let (stdout, stderr, code) = sim_temp_bot(
        "limit-twice",
        "function update(input)
  if input.frame == 0 or input.frame == 5 then while true do end end
  return { throttle = input.frame < 10 and 100 or 0 }
end
",
    );
    assert_eq!(
        (stderr.as_str(), code),
        ("robot 1: frame 0: instruction limit exceeded\n", 0)
    );
    let robot_1: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("robot 1:"))
        .collect();
    assert_eq!(robot_1, ["robot 1: hp=100 x=140.00 y=300.00 angle=0.00"]);
}

#[test]
fn ac_67_turret_turns_18_degrees_per_frame_to_the_aim() {
    assert_eq!(
        sim("duel.layout", &["turret-probe.lua", "idle.lua"]),
        (
            IDLE_REPORT.to_string(),
            "robot 1: frame 6: 18.00 36.00 54.00 72.00 90.00 90.00\n".to_string(),
            0
        )
    );
}

#[test]
fn ac_68_negative_aim_turns_the_shorter_way() {
    check_stderr(
        "duel.layout",
        &["aim-left-probe.lua", "idle.lua"],
        &["robot 1: frame 5: 342.00 270.00"],
    );
}

#[test]
fn ac_69_opposite_aim_turns_toward_plus_y() {
    check_stderr(
        "duel.layout",
        &["aim-180-probe.lua", "idle.lua"],
        &["robot 1: frame 1: 18.00"],
    );
}

#[test]
fn ac_70_turret_without_aim_follows_the_body() {
    check_stderr(
        "duel.layout",
        &["turret-follow-probe.lua", "idle.lua"],
        &["robot 1: frame 10: 1.57 90.00"],
    );
}

#[test]
fn ac_70_turret_with_nan_aim_follows_the_body() {
    check_stderr(
        "duel.layout",
        &["aim-nan-probe.lua", "idle.lua"],
        &["robot 1: frame 10: 1.57 90.00"],
    );
}

#[test]
fn ac_71_aimed_turret_does_not_turn_with_the_body() {
    check_stderr(
        "duel.layout",
        &["aim-hold-probe.lua", "idle.lua"],
        &["robot 1: frame 10: 1.57 0.00"],
    );
}

#[test]
fn ac_72_bullet_flies_along_the_turret() {
    check_report(
        "below.layout",
        &["aim-shot.lua", "idle.lua"],
        "seed: 0\n\
frames: 3600\n\
result: win 1\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: hp=80 x=100.00 y=700.00 angle=0.00\n",
    );
}

#[test]
fn ac_73_enemy_turret_in_input() {
    check_stderr(
        "duel.layout",
        &["enemy-turret-probe.lua", "aim-90.lua"],
        &["robot 1: frame 6: 90.00"],
    );
}

// --- Shield ---

/// One stdout line starting with `prefix`, the whole stderr and exit code 0.
fn check_line_and_stderr(layout: &str, luas: &[&str], prefix: &str, line: &str, stderr: &str) {
    let (stdout, err, code) = sim(layout, luas);
    assert_eq!((err, code), (format!("{stderr}\n"), 0), "stdout: {stdout}");
    let found: Vec<&str> = stdout.lines().filter(|l| l.starts_with(prefix)).collect();
    assert_eq!(found, [line], "stdout: {stdout}");
}

#[test]
fn ac_75_shield_stops_a_shell_on_the_front() {
    let luas = ["cannon-once.lua", "shield-always.lua"];
    check_line("face-off.layout", &luas, "result: ", "result: draw 1 2");
    check_line(
        "face-off.layout",
        &luas,
        "robot 2",
        "robot 2: hp=100 x=500.00 y=300.00 angle=3.14",
    );
}

#[test]
fn ac_76_shield_does_not_stop_a_shell_from_behind() {
    check_line(
        "duel.layout",
        &["cannon-once.lua", "shield-always.lua"],
        "robot 2",
        "robot 2: hp=80 x=500.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_77_robot_with_its_shield_up_does_not_attack() {
    check_line_and_stderr(
        "bump-robot.layout",
        &["shield-attack.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=100 x=200.00 y=300.00 angle=0.00",
        "robot 1: frame 5: 5 0 40 0 4 0 0",
    );
}

#[test]
fn ac_78_robot_with_its_shield_up_does_not_boost() {
    check_stderr(
        "duel.layout",
        &["shield-boost-probe.lua", "idle.lua"],
        &["robot 1: frame 20: 200.00 100.0"],
    );
}

#[test]
fn ac_79_input_shows_the_shields_of_the_previous_frame() {
    check_stderr(
        "duel.layout",
        &["shield-probe.lua", "shield-always.lua"],
        &["robot 1: frame 2: false false true true"],
    );
}

// --- Missile ---

#[test]
fn ac_81_missile_deals_25_damage() {
    let luas = ["missile-once.lua", "idle.lua"];
    check_line("duel.layout", &luas, "result: ", "result: win 1");
    check_line(
        "duel.layout",
        &luas,
        "robot 2",
        "robot 2: hp=75 x=500.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_82_four_missiles_60_frames_apart_destroy_a_robot() {
    check_report(
        "duel.layout",
        &["missile-always.lua", "idle.lua"],
        "seed: 0\n\
frames: 212\n\
result: win 1\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: destroyed at frame 211\n",
    );
}

#[test]
fn ac_83_input_has_the_missile_weapon_and_bullet() {
    check_stderr(
        "duel.layout",
        &["missile-probe.lua", "idle.lua"],
        &["robot 1: frame 1: 3 59 1 112.00 300.00 240.00 0.00 missile 1"],
    );
}

#[test]
fn ac_84_missile_turns_to_a_robot_off_its_line() {
    check_line(
        "homing.layout",
        &["missile-once.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=75 x=300.00 y=500.00 angle=0.00",
    );
}

#[test]
fn ac_84_shell_on_the_same_line_misses() {
    check_line(
        "homing.layout",
        &["cannon-once.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=100 x=300.00 y=500.00 angle=0.00",
    );
}

#[test]
fn ac_85_shield_stops_a_missile_on_the_front() {
    check_line(
        "face-off.layout",
        &["missile-once.lua", "shield-always.lua"],
        "robot 2",
        "robot 2: hp=100 x=500.00 y=300.00 angle=3.14",
    );
}

#[test]
fn ac_86_missile_explodes_after_its_60th_frame_on_its_owner() {
    let luas = ["missile-life-probe.lua", "idle.lua"];
    let stderr = "robot 1: frame 60: 1 0";
    check_line_and_stderr(
        "orbit.layout",
        &luas,
        "robot 1",
        "robot 1: hp=90 x=400.00 y=300.00 angle=0.00",
        stderr,
    );
    check_line_and_stderr(
        "orbit.layout",
        &luas,
        "robot 2",
        "robot 2: hp=100 x=400.00 y=400.00 angle=0.00",
        stderr,
    );
}

// --- Melee ---

#[test]
fn ac_88_strike_deals_30_damage() {
    check_line(
        "melee.layout",
        &["melee-once.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=70 x=170.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_89_strikes_40_frames_apart_destroy_a_robot() {
    check_report(
        "melee.layout",
        &["melee-always.lua", "idle.lua"],
        "seed: 0\n\
frames: 121\n\
result: win 1\n\
robot 1: hp=100 x=100.00 y=300.00 angle=0.00\n\
robot 2: destroyed at frame 120\n",
    );
}

#[test]
fn ac_90_strike_misses_a_robot_out_of_reach() {
    check_report(
        "duel.layout",
        &["melee-always.lua", "idle.lua"],
        IDLE_REPORT,
    );
}

#[test]
fn ac_90_strike_misses_a_robot_behind() {
    check_line(
        "melee.layout",
        &["idle.lua", "melee-always.lua"],
        "robot 1",
        "robot 1: hp=100 x=100.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_91_input_has_the_wait_of_the_strike() {
    check_stderr(
        "duel.layout",
        &["melee-probe.lua", "idle.lua"],
        &["robot 1: frame 1: 0 39"],
    );
}

#[test]
fn ac_92_shield_does_not_stop_a_strike() {
    check_line(
        "melee-face.layout",
        &["melee-once.lua", "shield-always.lua"],
        "robot 2",
        "robot 2: hp=70 x=170.00 y=300.00 angle=3.14",
    );
}

#[test]
fn ac_93_values_other_than_true_do_not_count() {
    check_line(
        "melee.layout",
        &["truthy-keys.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=100 x=170.00 y=300.00 angle=0.00",
    );
}

// --- Missile explosions ---

#[test]
fn ac_94_missile_exploding_on_an_obstacle_deals_blast_damage() {
    check_line(
        "blast.layout",
        &["missile-once.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=90 x=250.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_94_shell_on_an_obstacle_deals_no_blast_damage() {
    check_line(
        "blast.layout",
        &["cannon-once.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=100 x=250.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_95_shield_does_not_reduce_blast_damage() {
    check_line(
        "blast.layout",
        &["missile-once.lua", "shield-always.lua"],
        "robot 2",
        "robot 2: hp=90 x=250.00 y=300.00 angle=0.00",
    );
}

/// The `result`, `robot 1` and `robot 2` lines of a face-off in which no
/// bullet reaches a robot (AC-96, AC-97).
fn check_untouched_face_off(luas: &[&str]) {
    for (prefix, line) in [
        ("result: ", "result: draw 1 2"),
        ("robot 1", "robot 1: hp=100 x=100.00 y=300.00 angle=0.00"),
        ("robot 2", "robot 2: hp=100 x=500.00 y=300.00 angle=3.14"),
    ] {
        check_line("face-off.layout", luas, prefix, line);
    }
}

#[test]
fn ac_96_shell_shoots_down_a_missile() {
    check_untouched_face_off(&["missile-once.lua", "cannon-once.lua"]);
}

#[test]
fn ac_97_missiles_shoot_each_other_down() {
    check_untouched_face_off(&["missile-once.lua", "missile-once.lua"]);
}

#[test]
fn ac_98_own_bullet_passes_through_own_missile() {
    check_line(
        "duel.layout",
        &["missile-then-mg.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=73 x=500.00 y=300.00 angle=0.00",
    );
}

// --- Shield limits ---

#[test]
fn ac_100_shield_reloads_for_200_frames_when_its_time_is_used_up() {
    check_stderr(
        "duel.layout",
        &["shield-time-probe.lua", "idle.lua"],
        &[
            "robot 1: 100 true 0.0 40.0 199",
            "robot 1: 101 false 0.0 40.0 198",
            "robot 1: 299 false 100.0 40.0 0",
            "robot 1: 300 true 99.0 40.0 0",
        ],
    );
}

#[test]
fn ac_101_robot_fires_while_its_shield_reloads() {
    check_line(
        "duel.layout",
        &["shield-then-fire.lua", "idle.lua"],
        "robot 2",
        "robot 2: hp=60 x=500.00 y=300.00 angle=0.00",
    );
}

#[test]
fn ac_102_shield_without_strength_reloads_and_stops_nothing() {
    check_line(
        "face-off.layout",
        &["shield-breaker.lua", "shield-always.lua"],
        "robot 2",
        "robot 2: hp=98 x=500.00 y=300.00 angle=3.14",
    );
}

#[test]
fn ac_103_time_reserve_recovers_while_the_shield_is_down() {
    check_stderr(
        "duel.layout",
        &["shield-recover-probe.lua", "idle.lua"],
        &["robot 1: 50.0", "robot 1: 70.0"],
    );
}

#[test]
fn ac_104_strength_drops_by_the_stopped_damage_and_recovers() {
    let (stdout, stderr, code) = sim(
        "face-off.layout",
        &["cannon-once.lua", "shield-strength-probe.lua"],
    );
    assert_eq!(
        (stderr.as_str(), code),
        ("robot 2: 20.0\nrobot 2: 30.0\n", 0),
        "stdout: {stdout}"
    );
    let found: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("robot 2"))
        .collect();
    assert_eq!(
        found,
        ["robot 2: hp=100 x=500.00 y=300.00 angle=3.14"],
        "stdout: {stdout}"
    );
}

#[test]
fn ac_105_input_self_has_the_shield_reserves() {
    check_stderr(
        "duel.layout",
        &["shield-self-probe.lua", "idle.lua"],
        &["robot 1: frame 0: 100.0 40.0 0"],
    );
}

#[test]
fn ac_106_robot_drives_to_a_pack_and_is_healed() {
    let (stdout, stderr, code) = sim("pack.layout", &["pack-runner.lua", "cannon-150.lua"]);
    assert_eq!(
        (stderr.as_str(), code),
        ("robot 1: 90\n", 0),
        "stdout: {stdout}"
    );
    let found: Vec<&str> = stdout
        .lines()
        .filter(|l| l.starts_with("robot 1"))
        .collect();
    assert_eq!(
        found,
        ["robot 1: hp=100 x=165.00 y=300.00 angle=0.00"],
        "stdout: {stdout}"
    );
}

#[test]
fn ac_107_packs_appear_every_200_frames_up_to_three() {
    check_stderr(
        "packs.layout",
        &["pack-probe.lua", "idle.lua"],
        &[
            "robot 1: 199 0",
            "robot 1: 200 1 300 100",
            "robot 1: 400 2 300 200",
            "robot 1: 600 3 300 400",
            "robot 1: 800 3 300 400",
        ],
    );
}

#[test]
fn ac_108_invalid_pack_line() {
    check_error(
        "bad-pack.layout",
        &["idle.lua", "idle.lua"],
        &format!("{}:3: invalid layout line", fx("bad-pack.layout")),
    );
}
