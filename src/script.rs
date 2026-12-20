//! The Lua side of a robot: the sandboxed state, the `input` table and the
//! reading of what `update` returns (FR-33 to FR-40).

use std::cell::Cell;
use std::rc::Rc;

use mlua::chunk::ChunkMode;
use mlua::{
    Error, Function, HookTriggers, Lua, LuaOptions, StdLib, Table, Value, Variadic, VmState,
};

use crate::arena::{FIELD_HEIGHT, FIELD_WIDTH, Obstacle, Pack, point_rect_distance};
use crate::battle::{Bullet, Match, Robot, VIEW_RADIUS, Weapon};

/// The instruction hook runs every this many VM instructions (FR-37).
const HOOK_INTERVAL: u32 = 1000;
/// Hook runs allowed per call: 1,000,000 instructions (FR-37).
const HOOK_LIMIT: u32 = 1000;
/// Memory a Lua state may use (FR-38).
const MEMORY_LIMIT: usize = 16 * 1024 * 1024;
/// Basic functions a script must not see (FR-33). Without the metatable
/// functions a script cannot install `__close` or `__gc` handlers, and
/// without `pcall` and `xpcall` it cannot catch the instruction-limit error,
/// so nothing runs outside the limit.
/// `coroutine.resume` does return a limit error, but the count is not reset, so
/// the script is stopped again within the next hook interval (FR-49).
const FORBIDDEN: [&str; 8] = [
    "load",
    "loadfile",
    "dofile",
    "collectgarbage",
    "setmetatable",
    "getmetatable",
    "pcall",
    "xpcall",
];

/// What a robot wants to do in a frame: the checked result of `update` (FR-39).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Command {
    /// Fire the cannon.
    pub cannon: bool,
    /// Fire the machine gun.
    pub machine_gun: bool,
    /// Fire a missile (FR-57).
    pub missile: bool,
    /// Strike (FR-62).
    pub melee: bool,
    /// Hold the shield up (FR-53): `true` only when the script asked for it
    /// and the shield is available (FR-71). When it is `true`, `cannon`,
    /// `machine_gun`, `missile`, `melee` and `boost` are `false` (FR-54, FR-55).
    pub shield: bool,
    /// Use boost.
    pub boost: bool,
    /// Forward speed, 0 to 100.
    pub throttle: f64,
    /// Turn rate, −100 to 100.
    pub turn: f64,
    /// Target angle of the turret in degrees, 0 ≤ aim < 360; `None` means
    /// the robot's own angle after its turn of the frame (FR-51).
    pub aim: Option<f64>,
}

/// The loaded Lua script of one robot, in its own sandboxed Lua state.
pub struct Script {
    lua: Lua,
    /// Hook runs since the current call started.
    ticks: Rc<Cell<u32>>,
}

impl Script {
    /// Reads the Lua file at `path` and runs its top-level code (FR-5).
    ///
    /// `seed` and `id` (the match seed and the robot's ID) fix the sequence
    /// of `math.random` (FR-35).
    ///
    /// # Errors
    /// Returns the message of FR-6 to FR-9, starting with `<path>: `, when
    /// the file cannot be read, does not compile, fails or exceeds a limit
    /// while running, or does not define a global function `update`.
    pub fn load(path: &str, seed: u64, id: u32) -> Result<Self, String> {
        let source = std::fs::read(path).map_err(|_| format!("{path}: cannot read file"))?;
        Self::from_bytes(path, &source, seed, id)
    }

    /// Like [`Self::load`], but takes the Lua code as text instead of reading
    /// a file (the built-in robots of the game window, Game window FR-29).
    ///
    /// `name` stands for the path in messages (e.g. `player.lua`) and
    /// `source` is the Lua code; `seed` and `id` are as in [`Self::load`].
    ///
    /// # Errors
    /// Returns the same messages as [`Self::load`], starting with `<name>: `,
    /// except that there is no file to read.
    pub fn from_source(name: &str, source: &str, seed: u64, id: u32) -> Result<Self, String> {
        Self::from_bytes(name, source.as_bytes(), seed, id)
    }

    /// Creates the Lua state and runs the chunk `source`, named `path` in
    /// messages; the shared part of [`Self::load`] and [`Self::from_source`].
    fn from_bytes(path: &str, source: &[u8], seed: u64, id: u32) -> Result<Self, String> {
        let libraries =
            StdLib::MATH | StdLib::STRING | StdLib::TABLE | StdLib::COROUTINE | StdLib::UTF8;
        let lua = Lua::new_with(libraries, LuaOptions::default())
            .map_err(|error| format!("{path}: {error}"))?;
        let script = Self {
            lua,
            ticks: Rc::default(),
        };
        script
            .run(|| script.start(path, source, seed, id))
            .map_err(|message| format!("{path}: {message}"))?;
        Ok(script)
    }

    /// Prepares the state (see [`Self::sandbox`]) and runs the chunk.
    fn start(&self, path: &str, source: &[u8], seed: u64, id: u32) -> mlua::Result<()> {
        self.sandbox(seed, id)?;
        self.lua
            .load(source)
            .set_name(format!("={path}"))
            // Text only: crafted bytecode could crash the Lua VM.
            .set_mode(ChunkMode::Text)
            .exec()?;
        match self.lua.globals().raw_get("update")? {
            Value::Function(_) => Ok(()),
            _ => Err(Error::runtime("function 'update' is not defined")),
        }
    }

    /// Removes the forbidden globals (FR-33), installs `print` (FR-48),
    /// seeds `math.random` (FR-35) and sets the memory and instruction
    /// limits (FR-37, FR-38, FR-49).
    fn sandbox(&self, seed: u64, id: u32) -> mlua::Result<()> {
        let globals = self.lua.globals();
        for name in FORBIDDEN {
            globals.raw_set(name, Value::Nil)?;
        }
        self.install_print(id)?;
        let math: Table = globals.get("math")?;
        // Wrapping the seed into Lua's signed integer keeps all 64 bits.
        math.get::<Function>("randomseed")?
            .call::<()>((seed.cast_signed(), id))?;
        self.limit()
    }

    /// Sets the global `print` to the function of FR-48 for robot `id`.
    fn install_print(&self, id: u32) -> mlua::Result<()> {
        let globals = self.lua.globals();
        // Captured here, so a script that replaces `tostring` cannot change `print`.
        let tostring: Function = globals.get("tostring")?;
        let print = self.lua.create_function(move |_, args: Variadic<Value>| {
            let text = |arg| Ok(tostring.call::<mlua::LuaString>(arg)?.to_string_lossy());
            let parts: Vec<String> = args.into_iter().map(text).collect::<mlua::Result<_>>()?;
            eprintln!("{}", print_line(id, &parts));
            Ok(())
        })?;
        globals.raw_set("print", print)
    }

    /// Sets the memory and instruction limits (FR-37, FR-38, FR-49).
    fn limit(&self) -> mlua::Result<()> {
        self.charge_coroutines()?;
        self.lua.set_memory_limit(MEMORY_LIMIT)?;
        let ticks = Rc::clone(&self.ticks);
        // The global hook, not `set_hook`: mlua drops a per-thread hook in a
        // coroutine the script creates, which would then run uncounted (FR-49).
        self.lua.set_global_hook(
            HookTriggers::new().every_nth_instruction(HOOK_INTERVAL),
            move |_, _| tick(&ticks).map(|()| VmState::Continue),
        )
    }

    /// Makes `coroutine.create` and `coroutine.wrap` cost one hook run each
    /// (FR-49). Lua counts the instructions to the next hook run per
    /// coroutine, so without this a script could run almost `HOOK_INTERVAL`
    /// uncounted instructions in each of many short coroutines.
    fn charge_coroutines(&self) -> mlua::Result<()> {
        let coroutine: Table = self.lua.globals().get("coroutine")?;
        for name in ["create", "wrap"] {
            let original: Function = coroutine.get(name)?;
            let ticks = Rc::clone(&self.ticks);
            let charged = self.lua.create_function(move |_, body: Value| {
                tick(&ticks)?;
                original.call::<Value>(body)
            })?;
            coroutine.raw_set(name, charged)?;
        }
        Ok(())
    }

    /// Calls `update(input)` for the robot at `index` of `game` (FR-39, FR-40).
    ///
    /// # Errors
    /// Returns the message of FR-36 to FR-38 when the call raises an error
    /// or exceeds a limit.
    pub fn update(&self, game: &Match, index: usize) -> Result<Command, String> {
        self.run(|| {
            let input = input_table(&self.lua, game, index)?;
            let update: Function = self.lua.globals().raw_get("update")?;
            let robot = &game.robots()[index];
            let available = robot.shield_state.available(game.frames());
            Ok(apply_shield(read_command(&update.call(input)?), available))
        })
    }

    /// Runs `call` under the instruction limit and turns a failure into the
    /// message the spec asks for.
    fn run<T>(&self, call: impl FnOnce() -> mlua::Result<T>) -> Result<T, String> {
        self.ticks.set(0);
        let result = call();
        // The count decides, whatever came back: an over-long call never
        // counts as a success or as a different error.
        if self.ticks.get() > HOOK_LIMIT {
            return Err("instruction limit exceeded".to_string());
        }
        result.map_err(|error| error_message(&error))
    }
}

/// Counts one hook run; fails once the call is over the limit of FR-37.
fn tick(ticks: &Cell<u32>) -> mlua::Result<()> {
    ticks.set(ticks.get() + 1);
    if ticks.get() > HOOK_LIMIT {
        return Err(Error::runtime("instruction limit exceeded"));
    }
    Ok(())
}

/// The message of FR-7, FR-36 and FR-38 for a Lua error.
fn error_message(error: &Error) -> String {
    match error {
        Error::CallbackError { cause, .. } | Error::WithContext { cause, .. } => {
            error_message(cause)
        }
        Error::MemoryError(_) => "memory limit exceeded".to_string(),
        Error::RuntimeError(message) | Error::SyntaxError { message, .. } => {
            first_line(message).to_string()
        }
        other => first_line(&other.to_string()).to_string(),
    }
}

/// Settles the shield request of `command`: a request while the shield is
/// not `available` does nothing (FR-53); a raised shield switches the
/// weapons, the strike and boost off (FR-54, FR-55).
fn apply_shield(command: Command, available: bool) -> Command {
    if !command.shield {
        return command;
    }
    if !available {
        return Command {
            shield: false,
            ..command
        };
    }
    Command {
        cannon: false,
        machine_gun: false,
        missile: false,
        melee: false,
        boost: false,
        ..command
    }
}

/// Reads what `update` returned (FR-39) as the script asked for it, before
/// `apply_shield`; anything but a table is an empty table.
fn read_command(value: &Value) -> Command {
    let Value::Table(table) = value else {
        return Command::default();
    };
    // Raw access: a metatable must not run script code outside the limits.
    let flag = |key| matches!(table.raw_get(key), Ok(Value::Boolean(true)));
    let number = |key| match table.raw_get(key) {
        Ok(Value::Integer(i)) => Some(i as f64),
        Ok(Value::Number(n)) => Some(n),
        _ => None,
    };
    Command {
        cannon: flag("cannon"),
        machine_gun: flag("machine_gun"),
        missile: flag("missile"),
        melee: flag("melee"),
        shield: flag("shield"),
        boost: flag("boost"),
        throttle: clamp_number(number("throttle"), 0.0, 100.0),
        turn: clamp_number(number("turn"), -100.0, 100.0),
        aim: aim_target(number("aim")),
    }
}

/// Builds the `input` table of FR-40 for the robot at `index` of `game`.
fn input_table(lua: &Lua, game: &Match, index: usize) -> mlua::Result<Value> {
    let me = &game.robots()[index];
    let frame = game.frames();
    let field = [
        ("width", Value::Number(FIELD_WIDTH)),
        ("height", Value::Number(FIELD_HEIGHT)),
    ];
    let fields = [
        ("frame", Value::Integer(frame.into())),
        ("field", record(lua, field)?),
        ("view_radius", Value::Number(VIEW_RADIUS)),
        ("self", own_table(lua, me, frame)?),
        ("enemies", enemies_in_view(lua, game, me)?),
        ("obstacles", obstacles_in_view(lua, game, me)?),
        ("packs", packs_in_view(lua, game, me)?),
        ("bullets", bullets_in_view(lua, game, me)?),
    ];
    record(lua, fields)
}

/// Whether the point (`x`, `y`) is in view of `me` (FR-44, FR-46).
fn in_view(me: &Robot, x: f64, y: f64) -> bool {
    (x - me.x).hypot(y - me.y) <= VIEW_RADIUS
}

/// `input.enemies`: the other living robots in view (FR-44).
fn enemies_in_view(lua: &Lua, game: &Match, me: &Robot) -> mlua::Result<Value> {
    let seen = |r: &&Robot| r.id != me.id && r.is_alive() && in_view(me, r.x, r.y);
    let enemies = game.robots().iter().filter(seen);
    sequence(lua, enemies.map(|r| record(lua, robot_fields(r))))
}

/// `input.obstacles`: the obstacles in view (FR-45).
fn obstacles_in_view(lua: &Lua, game: &Match, me: &Robot) -> mlua::Result<Value> {
    let seen = |o: &&Obstacle| point_rect_distance(me.x, me.y, o) <= VIEW_RADIUS;
    let obstacles = game.obstacles().iter().filter(seen);
    sequence(lua, obstacles.map(|o| obstacle_table(lua, o)))
}

/// `input.packs`: the health packs in view (FR-40).
fn packs_in_view(lua: &Lua, game: &Match, me: &Robot) -> mlua::Result<Value> {
    let packs = game.packs().iter().filter(|p| in_view(me, p.x, p.y));
    let fields = |p: &Pack| [("x", Value::Number(p.x)), ("y", Value::Number(p.y))];
    sequence(lua, packs.map(|p| record(lua, fields(p))))
}

/// `input.bullets`: the bullets in view (FR-46).
fn bullets_in_view(lua: &Lua, game: &Match, me: &Robot) -> mlua::Result<Value> {
    let bullets = game.bullets().iter().filter(|b| in_view(me, b.x, b.y));
    sequence(lua, bullets.map(|b| bullet_table(lua, b)))
}

/// A Lua table with the given keys.
fn record<'a>(
    lua: &Lua,
    fields: impl IntoIterator<Item = (&'a str, Value)>,
) -> mlua::Result<Value> {
    lua.create_table_from(fields).map(Value::Table)
}

/// A Lua array of the given tables.
fn sequence(lua: &Lua, items: impl Iterator<Item = mlua::Result<Value>>) -> mlua::Result<Value> {
    let items: Vec<Value> = items.collect::<mlua::Result<_>>()?;
    lua.create_sequence_from(items).map(Value::Table)
}

/// The keys every robot shows: `id`, `x`, `y`, `vx`, `vy`, `angle`,
/// `turret`, `hp`, `shield`.
fn robot_fields(robot: &Robot) -> [(&'static str, Value); 9] {
    [
        ("id", Value::Integer(robot.id.into())),
        ("x", Value::Number(robot.x)),
        ("y", Value::Number(robot.y)),
        ("vx", Value::Number(robot.vx)),
        ("vy", Value::Number(robot.vy)),
        ("angle", Value::Number(robot.angle)),
        ("turret", Value::Number(turret_degrees(robot.turret))),
        ("hp", Value::Integer(robot.hp.into())),
        ("shield", Value::Boolean(robot.shield)),
    ]
}

/// `input.self`: the robot's own keys plus its boost reserve, weapons and
/// shield reserves.
fn own_table(lua: &Lua, me: &Robot, frame: u32) -> mlua::Result<Value> {
    let wait = Value::Integer(me.melee_wait(frame).into());
    let extra = [
        ("boost_left", Value::Number(me.boost_left)),
        ("cannon", weapon_table(lua, &me.cannon, frame)?),
        ("machine_gun", weapon_table(lua, &me.machine_gun, frame)?),
        ("missile", weapon_table(lua, &me.missile, frame)?),
        ("melee", record(lua, [("wait", wait)])?),
        ("shield_time", Value::Number(me.shield_state.time)),
        ("shield_strength", Value::Number(me.shield_state.strength)),
        (
            "shield_wait",
            Value::Integer(me.shield_state.wait(frame).into()),
        ),
    ];
    record(lua, robot_fields(me).into_iter().chain(extra))
}

/// `{ ammo, wait }` of a weapon as seen in `frame`.
fn weapon_table(lua: &Lua, weapon: &Weapon, frame: u32) -> mlua::Result<Value> {
    let fields = [
        ("ammo", Value::Integer(weapon.ammo.into())),
        ("wait", Value::Integer(weapon.wait(frame).into())),
    ];
    record(lua, fields)
}

/// One entry of `input.obstacles`.
fn obstacle_table(lua: &Lua, obstacle: &Obstacle) -> mlua::Result<Value> {
    let fields = [
        ("x", Value::Number(obstacle.x)),
        ("y", Value::Number(obstacle.y)),
        ("width", Value::Number(obstacle.width)),
        ("height", Value::Number(obstacle.height)),
    ];
    record(lua, fields)
}

/// One entry of `input.bullets`.
fn bullet_table(lua: &Lua, bullet: &Bullet) -> mlua::Result<Value> {
    let fields = [
        ("x", Value::Number(bullet.x)),
        ("y", Value::Number(bullet.y)),
        ("vx", Value::Number(bullet.vx)),
        ("vy", Value::Number(bullet.vy)),
        (
            "type",
            Value::String(lua.create_string(bullet.kind.name())?),
        ),
        ("owner", Value::Integer(bullet.owner.into())),
    ];
    record(lua, fields)
}

/// Checks the number of Lua files given on the command line.
///
/// `count` is the number of files. Returns the message (without the
/// `error: ` prefix) of the usage error when it is not 2 to 16.
pub fn check_file_count(count: usize) -> Result<(), String> {
    if (2..=16).contains(&count) {
        Ok(())
    } else {
        Err(format!("expected 2 to 16 Lua files, got {count}"))
    }
}

/// Loads one script per path with [`Script::load`]; the robot IDs are 1, 2, …
/// in the order of `paths`, and `seed` is the match seed.
///
/// Stops at the first file that fails to load and returns its message.
pub fn load_all(paths: &[String], seed: u64) -> Result<Vec<Script>, String> {
    (1..)
        .zip(paths)
        .map(|(id, path)| Script::load(path, seed, id))
        .collect()
}

/// Returns the first line of a Lua error message, without its line ending
/// (FR-7, FR-36). An empty message gives an empty string.
pub fn first_line(message: &str) -> &str {
    message.lines().next().unwrap_or("")
}

/// The stderr line of one `print` call of a script (FR-48).
///
/// `id` is the robot's ID and `parts` are the arguments, each already turned
/// to text as `tostring` does. Returns `robot <id>: <text>` without a line
/// ending, where `<text>` is the parts joined with single tab characters and
/// cut before its first line feed. No parts give an empty `<text>`.
pub fn print_line(id: u32, parts: &[String]) -> String {
    let text = parts.join("\t");
    let text = text.split('\n').next().unwrap_or_default();
    format!("robot {id}: {text}")
}

/// Turns a number key of the `update` result into a usable value (FR-39).
///
/// `value` is `None` when the key is missing or is not a Lua number. `None`
/// and NaN give 0; any other value is limited to `min..=max`.
pub fn clamp_number(value: Option<f64>, min: f64, max: f64) -> f64 {
    match value {
        Some(v) if !v.is_nan() => v.clamp(min, max),
        _ => 0.0,
    }
}

/// Turns the `aim` key of the `update` result into the turret's target (FR-51).
///
/// `value` is `None` when the key is missing or is not a Lua number. Returns
/// the angle in degrees taken modulo 360 (0 ≤ result < 360, so 450 and −270
/// both give 90), or `None` when `value` is `None`, NaN or infinite; `None`
/// stands for the robot's own angle.
pub fn aim_target(value: Option<f64>) -> Option<f64> {
    let degrees = value.filter(|v| v.is_finite())?.rem_euclid(360.0);
    // A tiny negative angle rounds up to exactly 360.
    Some(if degrees < 360.0 { degrees } else { 0.0 })
}

/// The turret's angle as scripts see it in `turret` (FR-40).
///
/// `radians` is the angle in the range 0 ≤ angle < 2π. Returns it in degrees
/// in the range 0 ≤ result < 360.
pub fn turret_degrees(radians: f64) -> f64 {
    let degrees = radians.to_degrees();
    // An angle just below 2π may round up to exactly 360.
    if degrees < 360.0 { degrees } else { 0.0 }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI;

    #[test]
    fn fr_2_file_count_from_2_to_16_is_accepted() {
        for count in 2..=16 {
            assert_eq!(check_file_count(count), Ok(()), "count {count}");
        }
    }

    #[test]
    fn fr_2_file_count_outside_2_to_16_is_rejected() {
        for count in [0, 1, 17] {
            assert_eq!(
                check_file_count(count),
                Err(format!("expected 2 to 16 Lua files, got {count}")),
            );
        }
    }

    #[test]
    fn fr_36_first_line_of_empty_message() {
        assert_eq!(first_line(""), "");
    }

    #[test]
    fn fr_36_first_line_of_only_whitespace_is_kept() {
        assert_eq!(first_line("  \nrest"), "  ");
    }

    #[test]
    fn fr_36_first_line_without_trailing_newline() {
        assert_eq!(first_line("boom"), "boom");
    }

    #[test]
    fn fr_36_first_line_drops_the_traceback() {
        assert_eq!(first_line("boom\nstack traceback:\n\t[C]: in ?"), "boom");
    }

    #[test]
    fn fr_36_first_line_with_crlf() {
        assert_eq!(first_line("boom\r\nmore\r\n"), "boom");
    }

    /// `Script::from_source` reduced to "loaded" or its error message.
    fn source_result(name: &str, source: &str) -> Result<(), String> {
        Script::from_source(name, source, 1, 1).map(|_| ())
    }

    #[test]
    fn game_window_ac_22_built_in_bots_load_from_source() {
        let bots = [
            ("player.lua", include_str!("../bots/template.lua")),
            ("hunter.lua", include_str!("../bots/hunter.lua")),
            ("patrol.lua", include_str!("../bots/patrol.lua")),
            ("sitting-duck.lua", include_str!("../bots/sitting-duck.lua")),
            ("ace.lua", include_str!("../bots/ace.lua")),
            ("combat.lua", include_str!("../bots/combat.lua")),
            ("brawler.lua", BRAWLER),
            ("sniper.lua", SNIPER),
            ("rocketeer.lua", ROCKETEER),
            ("turtle.lua", TURTLE),
            ("skirmisher.lua", SKIRMISHER),
            ("phantom.lua", include_str!("../bots/phantom.lua")),
            ("berserker.lua", include_str!("../bots/berserker.lua")),
            ("vulture.lua", include_str!("../bots/vulture.lua")),
        ];
        for (id, (name, source)) in (1..).zip(bots) {
            let loaded = Script::from_source(name, source, 1, id);
            assert_eq!(loaded.err(), None, "{name}");
        }
    }

    // Game window FR-53 to FR-58: what the five new enemy files do. Robot 1
    // is the bot under test; it starts at (960, 720) with angle 0, so +x is
    // ahead of it and +y (a positive `turn`) is to its right.

    const BRAWLER: &str = include_str!("../bots/brawler.lua");
    const SNIPER: &str = include_str!("../bots/sniper.lua");
    const ROCKETEER: &str = include_str!("../bots/rocketeer.lua");
    const TURTLE: &str = include_str!("../bots/turtle.lua");
    const SKIRMISHER: &str = include_str!("../bots/skirmisher.lua");
    /// A robot that does nothing.
    const IDLE: &str = "function update() return {} end";
    /// Where robot 1 starts in the tests of the new enemy files.
    const ME: (f64, f64) = (960.0, 720.0);

    /// The script `source` as robot `id`.
    fn bot(source: &str, id: u32) -> Script {
        Script::from_source("bot.lua", source, 1, id).expect("script loads")
    }

    /// A match without obstacles: robot 1 runs `me` at [`ME`] with angle 0,
    /// robot 2 runs `enemy` at `ME + offset` with angle π (toward robot 1
    /// when it is ahead of it).
    fn duel(me: &str, enemy: &str, offset: (f64, f64)) -> Match {
        let there = (ME.0 + offset.0, ME.1 + offset.1, PI);
        duel_at(me, (ME.0, ME.1, 0.0), enemy, there)
    }

    /// A match without obstacles between `me` and `enemy`, which start at the
    /// given x, y and angle.
    fn duel_at(me: &str, here: (f64, f64, f64), enemy: &str, there: (f64, f64, f64)) -> Match {
        use crate::arena::{Arena, RobotStart};
        let start = |(x, y, angle)| RobotStart { x, y, angle };
        let arena = Arena {
            packs: Vec::new(),
            obstacles: Vec::new(),
            robots: vec![start(here), start(there)],
        };
        Match::new(vec![bot(me, 1), bot(enemy, 2)], arena)
    }

    /// What `source` returns in frame 0 as robot 1 with an idle enemy at
    /// `ME + offset`.
    fn first_command(source: &str, offset: (f64, f64)) -> Command {
        let game = duel(IDLE, IDLE, offset);
        bot(source, 1).update(&game, 0).expect("update runs")
    }

    /// What `source` returns in each of the first `frames` frames as robot 1
    /// that stays at [`ME`], with an idle enemy out of view.
    fn commands_without_enemy(source: &str, frames: usize) -> Vec<Command> {
        let mut game = duel(IDLE, IDLE, (800.0, 0.0));
        let script = bot(source, 1);
        (0..frames)
            .map(|_| {
                let command = script.update(&game, 0).expect("update runs");
                game.step();
                command
            })
            .collect()
    }

    /// Distance between robot 1 and robot 2 of `game`.
    fn distance(game: &Match) -> f64 {
        let [a, b] = game.robots() else {
            panic!("two robots");
        };
        (a.x - b.x).hypot(a.y - b.y)
    }

    #[test]
    fn battle_fr_47_hunter_fires_at_an_idle_enemy_at_the_view_limit() {
        let command = first_command(HUNTER, (VIEW_RADIUS, 0.0));
        assert!(command.cannon, "{command:?}");
    }

    #[test]
    fn game_window_fr_53_brawler_drives_at_a_far_enemy_with_boost() {
        let command = first_command(BRAWLER, (300.0, 0.0));
        assert!(command.throttle > 0.0, "{command:?}");
        assert!(command.boost, "{command:?}");
        assert!(first_command(BRAWLER, (0.0, 300.0)).turn > 0.0);
        assert!(first_command(BRAWLER, (0.0, -300.0)).turn < 0.0);
    }

    #[test]
    fn game_window_fr_53_brawler_fires_no_cannon_and_no_missile() {
        for offset in [(300.0, 0.0), (100.0, 0.0), (70.0, 0.0)] {
            let command = first_command(BRAWLER, offset);
            assert!(!command.cannon && !command.missile, "{command:?}");
        }
    }

    #[test]
    fn game_window_fr_53_brawler_strikes_an_enemy_in_reach_and_in_front() {
        let command = first_command(BRAWLER, (70.0, 0.0));
        assert!(command.melee, "{command:?}");
        // Not farther than 150: no boost.
        assert!(!command.boost, "{command:?}");
        // In the reach, but behind.
        assert!(!first_command(BRAWLER, (-70.0, 0.0)).melee);
    }

    #[test]
    fn game_window_fr_53_brawler_shields_against_a_shell_at_its_front() {
        let shooter = "function update(input) return { cannon = input.frame == 0 } end";
        let mut game = duel(BRAWLER, shooter, (300.0, 0.0));
        let mut shielded = false;
        for _ in 0..30 {
            assert_eq!(game.step(), Vec::<String>::new());
            shielded |= game.robots()[0].shield;
        }
        assert!(shielded, "the shield was never up");
        assert_eq!(game.robots()[0].hp, 100);
    }

    /// The `turn` of the brawler at (500, 700) with angle 0 in each of 5
    /// frames in which an enemy that started at `there` drives with boost.
    fn brawler_turns(there: (f64, f64, f64)) -> Vec<f64> {
        let racer = "function update() return { throttle = 100, boost = true } end";
        let mut game = duel_at(IDLE, (500.0, 700.0, 0.0), racer, there);
        let brawler = bot(BRAWLER, 1);
        let turn = |_| {
            assert_eq!(game.step(), Vec::<String>::new());
            brawler.update(&game, 0).expect("update runs").turn
        };
        (0..5).map(turn).collect()
    }

    #[test]
    fn game_window_fr_53_brawler_keeps_its_hull_at_a_near_enemy_that_boosts_away() {
        let turns = brawler_turns((560.0, 700.0, 0.0));
        assert!(turns.iter().all(|turn| turn.abs() < 1.0), "{turns:?}");
    }

    #[test]
    fn game_window_fr_53_brawler_turns_to_a_near_enemy_that_boosts_across() {
        let turns = brawler_turns((600.0, 640.0, PI / 2.0));
        // The enemy passes ahead from left to right. A NaN would arrive as 0.
        assert!(turns.iter().all(|turn| *turn > 0.0), "{turns:?}");
    }

    #[test]
    fn game_window_fr_54_sniper_at_the_edge_does_not_drive_toward_the_enemy() {
        for (here, there) in [
            ((50.0, 300.0, PI / 2.0), (90.0, 520.0, 0.0)),
            ((40.0, 720.0, 0.0), (240.0, 720.0, 0.0)),
            ((30.0, 30.0, 1.6), (107.0, 215.0, 0.0)),
        ] {
            let mut game = duel_at(SNIPER, here, IDLE, there);
            let start = distance(&game);
            let mut nearest = start;
            for _ in 0..60 {
                assert_eq!(game.step(), Vec::<String>::new());
                nearest = nearest.min(distance(&game));
            }
            // The tolerance is for the way it covers while it turns.
            assert!(nearest > start - 10.0, "{here:?}: {nearest}, start {start}");
        }
    }

    #[test]
    fn game_window_fr_54_sniper_stands_still_and_fires_only_the_cannon() {
        let command = first_command(SNIPER, (300.0, 0.0));
        assert_eq!(command.throttle, 0.0, "{command:?}");
        assert!(command.cannon, "{command:?}");
        assert!(!command.machine_gun && !command.missile, "{command:?}");
    }

    #[test]
    fn game_window_fr_54_sniper_drives_away_from_a_near_enemy() {
        // Behind the sniper, 200 away.
        let command = first_command(SNIPER, (-200.0, 0.0));
        assert!(command.throttle > 0.0, "{command:?}");
        // Ahead of it; the enemy's shield keeps it alive.
        let shielded = "function update() return { shield = true } end";
        let mut game = duel(SNIPER, shielded, (200.0, 0.0));
        for _ in 0..100 {
            assert_eq!(game.step(), Vec::<String>::new());
        }
        assert!(distance(&game) > 245.0, "distance {}", distance(&game));
    }

    #[test]
    fn game_window_fr_54_sniper_aims_ahead_of_a_moving_enemy() {
        // The enemy turns from angle π to π/2 and then drives toward +y.
        let mover = "function update(input)
            if input.frame < 10 then return { turn = -100 } end
            return { throttle = 100 }
        end";
        let mut game = duel(IDLE, mover, (300.0, 0.0));
        for _ in 0..12 {
            game.step();
        }
        let [me, enemy] = game.robots() else {
            panic!("two robots");
        };
        // Where a shell from the sniper's center meets the enemy:
        // |p + v t| = speed × t.
        let (px, py) = (enemy.x - me.x, enemy.y - me.y);
        let (vx, vy) = (enemy.vx, enemy.vy);
        let speed = crate::battle::BulletKind::Cannon.speed();
        let a = vx * vx + vy * vy - speed * speed;
        let b = 2.0 * (px * vx + py * vy);
        let c = px * px + py * py;
        let t = (-b - (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
        let direct = py.atan2(px).to_degrees();
        let lead = (py + vy * t).atan2(px + vx * t).to_degrees();
        assert!(
            lead - direct > 3.0,
            "test setup: lead {lead}, direct {direct}"
        );
        let command = bot(SNIPER, 1).update(&game, 0).expect("update runs");
        let aim = command.aim.expect("the sniper aims");
        assert!((aim - lead).abs() < 1.5, "aim {aim}, expected {lead}");
    }

    #[test]
    fn game_window_fr_55_rocketeer_fires_missiles_and_no_cannon() {
        let command = first_command(ROCKETEER, (250.0, 0.0));
        assert!(command.missile, "{command:?}");
        assert!(!command.cannon, "{command:?}");
    }

    #[test]
    fn game_window_fr_55_rocketeer_drives_around_the_enemy() {
        let mut game = duel(ROCKETEER, IDLE, (250.0, 0.0));
        // Direction from the enemy to the rocketeer.
        let bearing = |game: &Match| {
            let [me, enemy] = game.robots() else {
                panic!("two robots");
            };
            (me.y - enemy.y).atan2(me.x - enemy.x)
        };
        let (mut swept, mut frames) = (0.0, 0.0);
        // Until its missiles destroy the enemy, at the latest.
        while frames < 120.0 && game.result().is_none() {
            let before = bearing(&game);
            assert_eq!(game.step(), Vec::<String>::new());
            swept += crate::battle::normalize_angle(bearing(&game) - before + PI) - PI;
            frames += 1.0;
            let distance = distance(&game);
            assert!((150.0..=350.0).contains(&distance), "distance {distance}");
        }
        // Throttle 100 at distance 250 gives 0.02 radians per frame.
        assert!(swept.abs() > 0.003 * frames, "{swept} in {frames} frames");
    }

    #[test]
    fn game_window_fr_56_turtle_turns_to_the_enemy_and_does_not_drive() {
        let right = first_command(TURTLE, (0.0, 300.0));
        assert!(right.turn > 0.0, "{right:?}");
        assert_eq!(right.throttle, 0.0, "{right:?}");
        let left = first_command(TURTLE, (0.0, -300.0));
        assert!(left.turn < 0.0, "{left:?}");
        assert_eq!(left.throttle, 0.0, "{left:?}");
    }

    #[test]
    fn game_window_fr_56_turtle_fires_cannon_and_machine_gun_without_a_bullet_in_view() {
        let command = first_command(TURTLE, (300.0, 0.0));
        assert!(command.cannon && command.machine_gun, "{command:?}");
        assert!(!command.shield, "{command:?}");
        assert_eq!(command.throttle, 0.0, "{command:?}");
    }

    #[test]
    fn game_window_fr_56_turtle_fires_and_keeps_its_shield_down_under_machine_gun_fire() {
        let gunner = "function update() return { machine_gun = true } end";
        let mut game = duel(IDLE, gunner, (300.0, 0.0));
        let turtle = bot(TURTLE, 1);
        game.step();
        for _ in 0..5 {
            let me = &game.robots()[0];
            let seen = |b: &crate::battle::Bullet| b.owner == 2 && in_view(me, b.x, b.y);
            assert!(game.bullets().iter().any(seen), "test setup: no bullet");
            let command = turtle.update(&game, 0).expect("update runs");
            assert!(!command.shield, "frame {}: {command:?}", game.frames());
            assert!(command.cannon && command.machine_gun, "{command:?}");
            assert_eq!(command.throttle, 0.0, "{command:?}");
            game.step();
        }
    }

    #[test]
    fn game_window_fr_56_turtle_shields_against_a_shell_at_its_front() {
        let shooter = "function update(input) return { cannon = input.frame == 0 } end";
        let mut game = duel(TURTLE, shooter, (300.0, 0.0));
        let mut shielded = false;
        for _ in 0..30 {
            assert_eq!(game.step(), Vec::<String>::new());
            shielded |= game.robots()[0].shield;
        }
        assert!(shielded, "the shield was never up");
        assert_eq!(game.robots()[0].hp, 100);
    }

    #[test]
    fn game_window_fr_57_skirmisher_boosts_and_fires_only_the_machine_gun() {
        let command = first_command(SKIRMISHER, (300.0, 0.0));
        assert!(command.throttle > 0.0, "{command:?}");
        assert!(command.boost, "{command:?}");
        assert!(command.machine_gun, "{command:?}");
        assert!(!command.cannon && !command.missile, "{command:?}");
    }

    #[test]
    fn game_window_fr_57_skirmisher_changes_its_turn_direction_every_second() {
        // One second is 20 frames.
        let turns: Vec<f64> = commands_without_enemy(SKIRMISHER, 80)
            .iter()
            .map(|command| command.turn)
            .collect();
        for frame in 0..60 {
            let (now, later) = (turns[frame], turns[frame + 20]);
            assert!(now * later < 0.0, "frame {frame}: {now}, then {later}");
        }
    }

    #[test]
    fn game_window_fr_58_brawler_rocketeer_and_skirmisher_search_on_the_move() {
        for (name, source) in [
            ("brawler", BRAWLER),
            ("rocketeer", ROCKETEER),
            ("skirmisher", SKIRMISHER),
        ] {
            for (frame, command) in commands_without_enemy(source, 40).iter().enumerate() {
                assert!(command.throttle > 0.0, "{name}, frame {frame}: {command:?}");
                assert!(command.turn != 0.0, "{name}, frame {frame}: {command:?}");
            }
        }
    }

    #[test]
    fn game_window_fr_58_turtle_and_sniper_search_on_the_spot() {
        for (name, source) in [("turtle", TURTLE), ("sniper", SNIPER)] {
            for (frame, command) in commands_without_enemy(source, 40).iter().enumerate() {
                assert_eq!(command.throttle, 0.0, "{name}, frame {frame}: {command:?}");
                assert!(command.turn != 0.0, "{name}, frame {frame}: {command:?}");
            }
        }
    }

    // Game window FR-59 to FR-61 (AC-50 to AC-52): shield, missile defence
    // and missiles near an obstacle, for every built-in file they name.

    const HUNTER: &str = include_str!("../bots/hunter.lua");
    const PATROL: &str = include_str!("../bots/patrol.lua");
    const ACE: &str = include_str!("../bots/ace.lua");
    const COMBAT: &str = include_str!("../bots/combat.lua");

    /// In how many of the first 60 frames the shield of robot 1 (`me`) is up
    /// against `enemy` at (1260, 720), and its HP after them.
    fn shield_frames_and_hp(me: &str, enemy: &str) -> (usize, i32) {
        let mut game = duel(me, enemy, (300.0, 0.0));
        let mut frames = 0;
        for _ in 0..60 {
            assert_eq!(game.step(), Vec::<String>::new());
            frames += usize::from(game.robots()[0].shield);
        }
        (frames, game.robots()[0].hp)
    }

    #[test]
    fn game_window_ac_50_shield_is_for_shells_and_never_for_machine_gun_bullets() {
        let gunner = "function update() return { machine_gun = true } end";
        let shooter = "function update(input) return { cannon = input.frame == 0 } end";
        let mut failures = Vec::new();
        for (name, source) in [
            ("hunter", HUNTER),
            ("patrol", PATROL),
            ("ace", ACE),
            ("combat", COMBAT),
            ("brawler", BRAWLER),
            ("turtle", TURTLE),
        ] {
            let (frames, _) = shield_frames_and_hp(source, gunner);
            if frames != 0 {
                failures.push(format!("{name}: shield up in {frames} frames of bullets"));
            }
            let (frames, hp) = shield_frames_and_hp(source, shooter);
            if frames == 0 || hp <= 80 {
                failures.push(format!("{name}: shell: {frames} shield frames, {hp} HP"));
            }
        }
        assert_eq!(failures, Vec::<String>::new());
    }

    /// Where the missile of AC-51 is, seen from robot 1.
    const MISSILE_OFFSET: (f64, f64) = (200.0, 60.0);

    /// A match in the frame of AC-51: robot 1 at [`ME`] with angle 0, no
    /// enemy in view, and one missile of robot 2 at `ME + MISSILE_OFFSET`
    /// that flies straight at robot 1. The turret of robot 1 points along +x,
    /// or at the missile when `turret_at_missile`.
    fn incoming_missile(turret_at_missile: bool) -> Match {
        use crate::arena::{Arena, RobotStart};
        let (dx, dy) = MISSILE_OFFSET;
        // Robot 2 is on the same line, 20 missile frames (12 a frame) behind.
        let scale = (dx.hypot(dy) + 240.0) / dx.hypot(dy);
        let arena = Arena {
            packs: Vec::new(),
            obstacles: Vec::new(),
            robots: vec![
                RobotStart {
                    x: ME.0,
                    y: ME.1,
                    angle: 0.0,
                },
                RobotStart {
                    x: ME.0 + dx * scale,
                    y: ME.1 + dy * scale,
                    angle: (-dy).atan2(-dx),
                },
            ],
        };
        let me = if turret_at_missile {
            "function update() return { aim = math.deg(math.atan(60, 200)) } end"
        } else {
            IDLE
        };
        let launcher = "function update(input) return { missile = input.frame == 0 } end";
        let mut game = Match::new(vec![bot(me, 1), bot(launcher, 2)], arena);
        let arrived = |game: &Match| {
            let at = |b: &Bullet| (b.x - ME.0 - dx).hypot(b.y - ME.1 - dy) < 1e-6;
            game.bullets().iter().any(at)
        };
        for _ in 0..30 {
            if arrived(&game) {
                break;
            }
            game.step();
        }
        assert!(arrived(&game), "test setup: {:?}", game.bullets());
        let turret = game.robots()[0].turret;
        let wanted = if turret_at_missile { dy.atan2(dx) } else { 0.0 };
        assert!(
            (turret - wanted).abs() < 1e-9,
            "test setup: turret {turret}"
        );
        assert_eq!(game.robots()[0].angle, 0.0, "test setup");
        game
    }

    /// What is wrong with the answers of `source` to the input of AC-51.
    fn missile_defence_faults(source: &str) -> Vec<String> {
        let mut faults = Vec::new();
        let update = |turret_at_missile| {
            let game = incoming_missile(turret_at_missile);
            bot(source, 1).update(&game, 0).expect("update runs")
        };
        let first = update(false);
        let to_missile = MISSILE_OFFSET.1.atan2(MISSILE_OFFSET.0).to_degrees();
        // "Toward the missile": within the 10 degrees in which FR-60 fires.
        let aimed = |aim: f64| ((aim - to_missile + 180.0).rem_euclid(360.0) - 180.0).abs() < 10.0;
        if !first.aim.is_some_and(aimed) {
            faults.push(format!("aim {:?} is not at {to_missile}", first.aim));
        }
        if first.machine_gun {
            faults.push("machine gun before the turret points at the missile".to_string());
        }
        let second = update(true);
        if !second.machine_gun {
            faults.push("no machine gun with the turret at the missile".to_string());
        }
        for (frame, command) in [("first", first), ("second", second)] {
            if command.cannon || command.missile {
                faults.push(format!("{frame}: cannon or missile: {command:?}"));
            }
        }
        faults
    }

    #[test]
    fn game_window_ac_51_bots_aim_at_an_incoming_missile_and_fire_the_machine_gun() {
        let mut failures = Vec::new();
        for (name, source) in [
            ("hunter", HUNTER),
            ("patrol", PATROL),
            ("ace", ACE),
            ("combat", COMBAT),
            ("brawler", BRAWLER),
            ("rocketeer", ROCKETEER),
            ("turtle", TURTLE),
            ("skirmisher", SKIRMISHER),
        ] {
            for fault in missile_defence_faults(source) {
                failures.push(format!("{name}: {fault}"));
            }
        }
        assert_eq!(failures, Vec::<String>::new());
    }

    /// In how many of the first 60 frames `source` asks for a missile as
    /// robot 1 that stays at [`ME`] with angle 0, with an idle enemy at
    /// (1260, 720) and the given obstacles.
    fn missile_requests(source: &str, obstacles: Vec<Obstacle>) -> usize {
        use crate::arena::{Arena, RobotStart};
        let start = |x, angle| RobotStart { x, y: ME.1, angle };
        let robots = vec![start(ME.0, 0.0), start(ME.0 + 300.0, PI)];
        let arena = Arena {
            obstacles,
            robots,
            packs: Vec::new(),
        };
        let mut game = Match::new(vec![bot(IDLE, 1), bot(IDLE, 2)], arena);
        let script = bot(source, 1);
        let mut requests = 0;
        for _ in 0..60 {
            let command = script.update(&game, 0).expect("update runs");
            requests += usize::from(command.missile);
            game.step();
        }
        requests
    }

    #[test]
    fn game_window_ac_52_no_missile_while_an_obstacle_is_nearer_than_90() {
        // Behind robot 1: its nearest point (900, 720) is 60 from the center.
        let behind = Obstacle {
            x: 860.0,
            y: 700.0,
            width: 40.0,
            height: 40.0,
        };
        assert_eq!(point_rect_distance(ME.0, ME.1, &behind), 60.0, "test setup");
        let mut failures = Vec::new();
        for (name, source) in [
            ("hunter", HUNTER),
            ("patrol", PATROL),
            ("ace", ACE),
            ("combat", COMBAT),
            ("rocketeer", ROCKETEER),
        ] {
            let near = missile_requests(source, vec![behind]);
            if near != 0 {
                failures.push(format!("{name}: {near} missiles next to the obstacle"));
            }
            if missile_requests(source, Vec::new()) == 0 {
                failures.push(format!("{name}: no missile without an obstacle"));
            }
        }
        assert_eq!(failures, Vec::<String>::new());
    }

    /// The enemy files that go for health packs (FR-64).
    const PACK_BOTS: [(&str, &str); 8] = [
        ("hunter", HUNTER),
        ("patrol", PATROL),
        ("ace", ACE),
        ("combat", COMBAT),
        ("brawler", BRAWLER),
        ("sniper", SNIPER),
        ("rocketeer", ROCKETEER),
        ("skirmisher", SKIRMISHER),
    ];

    /// [`duel`] whose arena has the health pack positions `packs`, in the
    /// frame in which the first pack appears (frame 200, Battle FR-72), with
    /// robot 1 at `hp` HP.
    fn pack_duel(me: &str, offset: (f64, f64), packs: &[(f64, f64)], hp: i32) -> Match {
        use crate::arena::{Arena, RobotStart};
        let start = |x, y, angle| RobotStart { x, y, angle };
        let arena = Arena {
            obstacles: Vec::new(),
            robots: vec![
                start(ME.0, ME.1, 0.0),
                start(ME.0 + offset.0, ME.1 + offset.1, PI),
            ],
            packs: packs.iter().map(|&(x, y)| Pack { x, y }).collect(),
        };
        let mut game = Match::new(vec![bot(me, 1), bot(IDLE, 2)], arena);
        game.set_frame_and_hp(200, hp);
        game
    }

    /// What `source` returns as robot 1 at [`ME`] with angle 0 and `hp` HP in
    /// its first frame, with an idle enemy at `ME + offset` and all of
    /// `packs` (at most three) on the field, in this order of appearance.
    fn command_with_packs(
        source: &str,
        offset: (f64, f64),
        packs: &[(f64, f64)],
        hp: i32,
    ) -> Command {
        let mut game = pack_duel(IDLE, offset, packs, hp);
        game.step();
        for frame in (2..=packs.len() as u32).map(|n| n * 200) {
            game.set_frame_and_hp(frame, hp);
            game.step();
        }
        let lying: Vec<_> = game.packs().iter().map(|p| (p.x, p.y)).collect();
        assert_eq!(lying, packs, "test setup");
        let me = &game.robots()[0];
        assert_eq!((me.x, me.y, me.angle, me.hp), (ME.0, ME.1, 0.0, hp));
        bot(source, 1).update(&game, 0).expect("update runs")
    }

    /// The enemy of AC-55 at (100, 100), out of view of robot 1.
    const FAR: (f64, f64) = (-860.0, -620.0);
    /// A pack straight to the left of robot 1 (toward −y), 200 away.
    const LEFT: (f64, f64) = (960.0, 520.0);
    /// A pack straight to the right of robot 1 (toward +y), 200 away.
    const RIGHT: (f64, f64) = (960.0, 920.0);

    /// The bots of [`PACK_BOTS`] whose command for the given setup does not
    /// request throttle 100 and a turn to the left (`left`) or to the right.
    fn pack_rule_failures(
        offset: (f64, f64),
        packs: &[(f64, f64)],
        hp: i32,
        left: bool,
    ) -> Vec<String> {
        let mut failures = Vec::new();
        for (name, source) in PACK_BOTS {
            let command = command_with_packs(source, offset, packs, hp);
            let turned = if left {
                command.turn < 0.0
            } else {
                command.turn > 0.0
            };
            if command.throttle != 100.0 || !turned {
                failures.push(format!(
                    "{name}: turn {}, throttle {}",
                    command.turn, command.throttle
                ));
            }
        }
        failures
    }

    #[test]
    fn game_window_ac_55_damaged_bots_drive_to_a_health_pack() {
        let mut failures = Vec::new();
        for (name, source) in PACK_BOTS {
            let mut game = pack_duel(source, FAR, &[LEFT], 50);
            for _ in 0..150 {
                if game.robots()[0].hp == 80 {
                    break;
                }
                assert_eq!(game.step(), Vec::<String>::new(), "{name}");
            }
            let me = &game.robots()[0];
            if me.hp != 80 {
                failures.push(format!("{name}: {} HP at ({}, {})", me.hp, me.x, me.y));
            }
        }
        assert_eq!(failures, Vec::<String>::new());
    }

    #[test]
    fn game_window_fr_64_bot_with_70_hp_turns_left_to_a_pack_on_its_left() {
        assert_eq!(pack_rule_failures(FAR, &[LEFT], 70, true), [""; 0]);
    }

    #[test]
    fn game_window_fr_64_bot_with_70_hp_turns_right_to_a_pack_on_its_right() {
        assert_eq!(pack_rule_failures(FAR, &[RIGHT], 70, false), [""; 0]);
    }

    #[test]
    fn game_window_fr_64_bot_goes_for_the_nearest_pack_and_not_the_first() {
        // The first pack is 300 away on the left, the second 200 on the right.
        let packs = [(960.0, 420.0), RIGHT];
        assert_eq!(pack_rule_failures(FAR, &packs, 50, false), [""; 0]);
    }

    #[test]
    fn game_window_fr_64_pack_rule_decides_turn_and_throttle_with_an_enemy_in_view() {
        // The enemy is 300 ahead; the pack is on the left.
        assert_eq!(pack_rule_failures((300.0, 0.0), &[LEFT], 50, true), [""; 0]);
    }

    #[test]
    fn game_window_fr_64_bot_with_1_hp_goes_for_a_pack_at_the_edge_of_view() {
        // Exactly 400 away (Battle FR-40), on the left.
        assert_eq!(pack_rule_failures(FAR, &[(960.0, 320.0)], 1, true), [""; 0]);
    }

    #[test]
    fn from_source_accepts_crlf_and_no_trailing_newline() {
        let source = "function update(input)\r\n  return {}\r\nend";
        assert_eq!(source_result("player.lua", source), Ok(()));
    }

    #[test]
    fn from_source_without_update_names_the_source() {
        let message = "player.lua: function 'update' is not defined".to_string();
        assert_eq!(source_result("player.lua", ""), Err(message.clone()));
        assert_eq!(source_result("player.lua", " \n\t\n"), Err(message));
    }

    #[test]
    fn from_source_reports_a_syntax_error_with_the_name() {
        let message = source_result("player.lua", "function update(").expect_err("no load");
        assert!(message.starts_with("player.lua: "), "{message}");
    }

    fn parts(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|t| (*t).to_string()).collect()
    }

    #[test]
    fn fr_48_print_line_joins_the_parts_with_tabs() {
        assert_eq!(print_line(1, &parts(&["hello"])), "robot 1: hello");
        assert_eq!(
            print_line(8, &parts(&["1", "nil", "true"])),
            "robot 8: 1\tnil\ttrue"
        );
    }

    #[test]
    fn fr_48_print_line_without_arguments_has_an_empty_text() {
        assert_eq!(print_line(2, &[]), "robot 2: ");
        assert_eq!(print_line(2, &parts(&[""])), "robot 2: ");
    }

    #[test]
    fn fr_48_print_line_keeps_whitespace() {
        assert_eq!(print_line(1, &parts(&["  ", " "])), "robot 1:   \t ");
    }

    #[test]
    fn fr_48_print_line_is_cut_before_the_first_line_feed() {
        assert_eq!(print_line(1, &parts(&["first\nsecond"])), "robot 1: first");
        assert_eq!(print_line(1, &parts(&["a", "b\nc", "d"])), "robot 1: a\tb");
        assert_eq!(print_line(1, &parts(&["\nrest"])), "robot 1: ");
    }

    #[test]
    fn fr_48_print_line_keeps_a_carriage_return_before_the_line_feed() {
        // FR-48 cuts at the line feed only.
        assert_eq!(print_line(1, &parts(&["a\r\nb"])), "robot 1: a\r");
    }

    #[test]
    fn fr_39_missing_or_nan_number_counts_as_zero() {
        assert_eq!(clamp_number(None, 0.0, 100.0), 0.0);
        assert_eq!(clamp_number(Some(f64::NAN), -100.0, 100.0), 0.0);
    }

    #[test]
    fn fr_39_numbers_are_limited_to_the_range() {
        assert_eq!(clamp_number(Some(250.0), 0.0, 100.0), 100.0);
        assert_eq!(clamp_number(Some(-5.0), 0.0, 100.0), 0.0);
        assert_eq!(clamp_number(Some(-250.0), -100.0, 100.0), -100.0);
        assert_eq!(clamp_number(Some(f64::INFINITY), -100.0, 100.0), 100.0);
        assert_eq!(clamp_number(Some(42.5), 0.0, 100.0), 42.5);
    }

    #[test]
    fn fr_51_aim_is_taken_modulo_360() {
        assert_eq!(aim_target(Some(90.0)), Some(90.0));
        assert_eq!(aim_target(Some(450.0)), Some(90.0));
        assert_eq!(aim_target(Some(-270.0)), Some(90.0));
        assert_eq!(aim_target(Some(-90.0)), Some(270.0));
        assert_eq!(aim_target(Some(0.0)), Some(0.0));
        assert_eq!(aim_target(Some(360.0)), Some(0.0));
        assert_eq!(aim_target(Some(-720.0)), Some(0.0));
        assert_eq!(aim_target(Some(359.5)), Some(359.5));
    }

    #[test]
    fn fr_51_tiny_negative_aim_stays_below_360() {
        let aim = aim_target(Some(-1e-20)).expect("finite aim");
        assert!((0.0..360.0).contains(&aim), "{aim}");
    }

    #[test]
    fn fr_51_missing_nan_or_infinite_aim_is_no_target() {
        assert_eq!(aim_target(None), None);
        assert_eq!(aim_target(Some(f64::NAN)), None);
        assert_eq!(aim_target(Some(f64::INFINITY)), None);
        assert_eq!(aim_target(Some(f64::NEG_INFINITY)), None);
    }

    /// `aim` of the command read from what the Lua expression `result` gives.
    fn aim_of(result: &str) -> Option<f64> {
        // Kept alive: the value belongs to this Lua state.
        let lua = Lua::new();
        let value: Value = lua
            .load(format!("return {result}"))
            .eval()
            .expect("expression runs");
        read_command(&value).aim
    }

    #[test]
    fn fr_39_aim_key_is_read_from_the_result() {
        assert_eq!(aim_of("{ aim = 90 }"), Some(90.0));
        assert_eq!(aim_of("{ aim = 22.5 }"), Some(22.5));
        assert_eq!(aim_of("{ aim = 450 }"), Some(90.0));
        assert_eq!(aim_of("{ aim = -270 }"), Some(90.0));
        assert_eq!(aim_of("{ aim = 0 }"), Some(0.0));
    }

    #[test]
    fn fr_51_aim_that_is_not_a_finite_number_is_no_target() {
        assert_eq!(aim_of("{}"), None);
        assert_eq!(aim_of("{ aim = '90' }"), None);
        assert_eq!(aim_of("{ aim = true }"), None);
        assert_eq!(aim_of("{ aim = 0 / 0 }"), None);
        assert_eq!(aim_of("{ aim = math.huge }"), None);
        assert_eq!(aim_of("{ aim = -math.huge }"), None);
        assert_eq!(aim_of("90"), None);
    }

    #[test]
    fn fr_40_turret_is_given_in_degrees() {
        use std::f64::consts::{PI, TAU};
        assert_eq!(turret_degrees(0.0), 0.0);
        assert!((turret_degrees(PI / 2.0) - 90.0).abs() < 1e-9);
        assert!((turret_degrees(PI / 10.0) - 18.0).abs() < 1e-9);
        assert!((turret_degrees(3.0 * PI / 2.0) - 270.0).abs() < 1e-9);
        let top = turret_degrees(TAU.next_down());
        assert!((0.0..360.0).contains(&top), "{top}");
    }

    #[test]
    fn fr_40_input_has_turret_of_self_and_enemies() {
        use crate::arena::{Arena, RobotStart};
        let script = || {
            Script::from_source("idle.lua", "function update() return {} end", 0, 1)
                .expect("script loads")
        };
        let start = |x| RobotStart {
            x,
            y: 300.0,
            angle: std::f64::consts::PI / 2.0,
        };
        let arena = Arena {
            packs: Vec::new(),
            obstacles: Vec::new(),
            robots: vec![start(100.0), start(300.0)],
        };
        let game = Match::new(vec![script(), script()], arena);
        let lua = Lua::new();
        let Value::Table(input) = input_table(&lua, &game, 0).expect("input") else {
            panic!("input is a table");
        };
        let own: Table = input.get("self").expect("self");
        let enemies: Table = input.get("enemies").expect("enemies");
        let enemy: Table = enemies.get(1).expect("one enemy");
        for (name, table) in [("self", own), ("enemy", enemy)] {
            let turret: Option<f64> = table.get("turret").expect("turret is a number or nil");
            let turret = turret.unwrap_or_else(|| panic!("{name} has no turret"));
            assert!((turret - 90.0).abs() < 1e-9, "{name}: {turret}");
        }
    }

    #[test]
    fn fr_40_input_self_has_the_shield_reserves_and_enemies_do_not() {
        let game = duel(IDLE, IDLE, (200.0, 0.0));
        let lua = Lua::new();
        let Value::Table(input) = input_table(&lua, &game, 0).expect("input") else {
            panic!("input is a table");
        };
        let own: Table = input.get("self").expect("self");
        let number = |key| own.get::<Value>(key).expect("readable");
        assert_eq!(number("shield_time"), Value::Number(100.0));
        assert_eq!(number("shield_strength"), Value::Number(40.0));
        assert_eq!(number("shield_wait"), Value::Integer(0));
        let enemies: Table = input.get("enemies").expect("enemies");
        let enemy: Table = enemies.get(1).expect("one enemy");
        for key in ["shield_time", "shield_strength", "shield_wait"] {
            assert_eq!(enemy.get::<Value>(key).expect("readable"), Value::Nil);
        }
    }

    #[test]
    fn fr_40_input_self_shows_a_reloading_shield() {
        let always = "function update() return { shield = true } end";
        let mut game = duel(always, IDLE, (800.0, 0.0));
        // The time reserve is 0 after frame 99 (FR-71); this is frame 101.
        for _ in 0..101 {
            game.step();
        }
        let lua = Lua::new();
        let Value::Table(input) = input_table(&lua, &game, 0).expect("input") else {
            panic!("input is a table");
        };
        let own: Table = input.get("self").expect("self");
        let value = |key| own.get::<Value>(key).expect("readable");
        assert_eq!(value("shield"), Value::Boolean(false));
        assert_eq!(value("shield_time"), Value::Number(0.0));
        assert_eq!(value("shield_strength"), Value::Number(40.0));
        assert_eq!(value("shield_wait"), Value::Integer(198));
    }

    #[test]
    fn fr_40_input_packs_are_the_packs_in_view_in_order_of_appearance() {
        use crate::arena::{Arena, Pack, RobotStart};
        let start = |x| RobotStart {
            x,
            y: 300.0,
            angle: 0.0,
        };
        // From robot 1 at (100, 300): exactly 400 away, 401 away, 200 away.
        let spots = [(500.0, 300.0), (501.0, 300.0), (100.0, 100.0)];
        let arena = Arena {
            obstacles: Vec::new(),
            robots: vec![start(100.0), start(1000.0)],
            packs: spots.iter().map(|&(x, y)| Pack { x, y }).collect(),
        };
        let mut game = Match::new(vec![bot(IDLE, 1), bot(IDLE, 2)], arena);
        let packs_of = |game: &Match| -> Vec<(f64, f64)> {
            let lua = Lua::new();
            let Value::Table(input) = input_table(&lua, game, 0).expect("input") else {
                panic!("input is a table");
            };
            let packs: Table = input.get("packs").expect("packs is an array");
            let pairs = packs.sequence_values::<Table>();
            pairs
                .map(|p| {
                    let p = p.expect("a pack is a table");
                    (p.get("x").expect("x"), p.get("y").expect("y"))
                })
                .collect()
        };
        assert_eq!(packs_of(&game), []);
        // Frames 0 to 600: the three packs appear in frames 200, 400 and 600.
        for _ in 0..=600 {
            game.step();
        }
        assert_eq!(packs_of(&game), [(500.0, 300.0), (100.0, 100.0)]);
    }
}
