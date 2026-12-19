//! The match itself: the frame loop, movement, weapons, bullets and the
//! result (FR-19 to FR-32, FR-41 to FR-43).

use std::f64::consts::{PI, TAU};

use crate::arena::{
    Arena, FIELD_HEIGHT, FIELD_WIDTH, Obstacle, Pack, ROBOT_RADIUS, point_rect_distance,
    segment_circle_hit, segment_rect_hit,
};
use crate::script::{Command, Script};

/// Length of one frame in seconds (FR-19).
pub const FRAME_SECONDS: f64 = 0.05;
/// Number of frames after which a match ends (FR-43).
pub const MAX_FRAMES: u32 = 3600;
/// How far a robot sees (FR-44 to FR-46).
pub const VIEW_RADIUS: f64 = 400.0;
/// HP of a robot at the start of a match (FR-32).
pub const START_HP: i32 = 100;
/// Largest boost reserve, in frames (FR-23).
pub const BOOST_MAX: f64 = 100.0;
/// How far a missile sees its target (FR-58).
const MISSILE_SIGHT: f64 = 400.0;
/// Frames a missile flies before it explodes (FR-60).
const MISSILE_LIFE: u32 = 60;
/// Radius of the circle a missile counts as for other robots' bullets (FR-66).
const MISSILE_RADIUS: f64 = 8.0;
/// Radius around an explosion in which robots take blast damage (FR-65).
const BLAST_RADIUS: f64 = 60.0;
/// Blast damage of an exploding missile (FR-65).
const BLAST_DAMAGE: i32 = 10;
/// Largest center distance at which a strike hits (FR-62).
const STRIKE_REACH: f64 = 80.0;
/// Damage of a strike (FR-62).
const STRIKE_DAMAGE: i32 = 30;
/// Frames from a strike to the next one (FR-63).
const STRIKE_INTERVAL: u32 = 40;
/// Tolerance for rounding in the difference of two angles.
const EPSILON: f64 = 1e-9;

/// The weapons of a robot that fire bullets, also the kind of a bullet
/// (FR-25, FR-57).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletKind {
    /// Slow, strong shots.
    Cannon,
    /// Fast, weak shots.
    MachineGun,
    /// Slow, strong shots that turn toward the nearest enemy (FR-57).
    Missile,
}

impl BulletKind {
    /// The name scripts see in `bullet.type`: `cannon`, `machine_gun` or
    /// `missile`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cannon => "cannon",
            Self::MachineGun => "machine_gun",
            Self::Missile => "missile",
        }
    }

    /// Damage of one bullet.
    pub fn damage(self) -> i32 {
        match self {
            Self::Cannon => 20,
            Self::MachineGun => 2,
            Self::Missile => 25,
        }
    }

    /// Bullet speed in units per second.
    pub fn speed(self) -> f64 {
        match self {
            Self::Cannon => 400.0,
            Self::MachineGun => 600.0,
            Self::Missile => 240.0,
        }
    }

    /// Shots in a full magazine.
    pub fn magazine(self) -> u32 {
        match self {
            Self::Cannon => 5,
            Self::MachineGun => 40,
            Self::Missile => 4,
        }
    }

    /// Frames from the shot that empties the magazine until the weapon is
    /// ready again with a full magazine (FR-27): 300 for the cannon, 200 for
    /// the machine gun, 400 for the missile.
    pub fn reload(self) -> u32 {
        self.delay(0)
    }

    /// Frames from a shot to the next one: the fire interval, or the reload
    /// time when the shot emptied the magazine (`ammo_left` is 0).
    fn delay(self, ammo_left: u32) -> u32 {
        match (self, ammo_left) {
            (Self::Cannon, 0) => 300,
            (Self::Cannon, _) => 100,
            (Self::MachineGun, 0) => 200,
            (Self::MachineGun, _) => 5,
            (Self::Missile, 0) => 400,
            (Self::Missile, _) => 60,
        }
    }
}

/// Magazine and timer of one weapon of one robot (FR-26, FR-27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Weapon {
    /// Shots left in the magazine; 0 while reloading.
    pub ammo: u32,
    /// First frame in which the weapon can fire again.
    pub ready_at: u32,
}

impl Weapon {
    /// Frames until the weapon is ready, seen from `frame`; 0 when it is ready.
    pub fn wait(&self, frame: u32) -> u32 {
        self.ready_at.saturating_sub(frame)
    }
}

/// Time reserve of a full shield in frames (FR-69).
pub const SHIELD_TIME: f64 = 100.0;
/// Strength of a full shield (FR-69).
pub const SHIELD_STRENGTH: f64 = 40.0;

/// The limits of one robot's shield (FR-69 to FR-71).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Shield {
    /// Time reserve in frames, 0 to 100 (FR-69).
    pub time: f64,
    /// Strength, 0 to 40: the damage the shield can still stop (FR-69).
    pub strength: f64,
    /// First frame in which the shield is available again after a reload
    /// (FR-71); 0 before the first reload.
    pub ready_at: u32,
}

impl Shield {
    /// A full shield that is available from frame 0.
    pub fn new() -> Self {
        Self {
            time: SHIELD_TIME,
            strength: SHIELD_STRENGTH,
            ready_at: 0,
        }
    }

    /// Frames until the shield is available, seen from `frame`; 0 when it is
    /// available in `frame` (FR-40, FR-71).
    pub fn wait(&self, frame: u32) -> u32 {
        self.ready_at.saturating_sub(frame)
    }

    /// Whether the shield can go up in `frame`: it is not reloading (FR-71).
    pub fn available(&self, frame: u32) -> bool {
        frame >= self.ready_at
    }

    /// A bullet with `damage` hits the front of the raised shield (FR-69).
    ///
    /// Returns `true` when the shield stops the hit: the strength was above
    /// 0. The damage is then taken from the strength, which never goes below
    /// 0. Returns `false`, and changes nothing, when the strength is 0. The
    /// caller checks that the shield is up and the hit point is on the front.
    pub fn absorb(&mut self, damage: i32) -> bool {
        let stops = self.strength > 0.0;
        if stops {
            self.strength = (self.strength - f64::from(damage)).max(0.0);
        }
        stops
    }

    /// Updates the shield at the end of frame `frame`, in which it was `up`
    /// or not, after the hits of the frame (FR-69 to FR-71).
    ///
    /// Outside a reload: takes 1 from the time reserve when `up`, otherwise
    /// adds 0.5 to the time reserve (up to 100) and 0.2 to the strength (up
    /// to 40); when the time reserve or the strength is then 0, the reload
    /// starts and `ready_at` becomes `frame + 200`. During a reload nothing
    /// changes, except that the call for frame `ready_at - 1` makes both
    /// values full, so they are what `input.self` shows in frame `ready_at`.
    pub fn end_frame(&mut self, frame: u32, up: bool) {
        if frame < self.ready_at {
            if frame + 1 == self.ready_at {
                (self.time, self.strength) = (SHIELD_TIME, SHIELD_STRENGTH);
            }
            return;
        }
        if up {
            self.time = (self.time - 1.0).max(0.0);
        } else {
            self.time = (self.time + 0.5).min(SHIELD_TIME);
            self.strength = (self.strength + 0.2).min(SHIELD_STRENGTH);
        }
        if self.time <= 0.0 || self.strength <= 0.0 {
            self.ready_at = frame + 200;
        }
    }
}

impl Default for Shield {
    fn default() -> Self {
        Self::new()
    }
}

/// One robot of a match. A destroyed robot keeps its last state.
#[derive(Debug, Clone, PartialEq)]
pub struct Robot {
    /// ID, starting at 1 (FR-4).
    pub id: u32,
    /// Center x.
    pub x: f64,
    /// Center y.
    pub y: f64,
    /// Heading in radians, 0 ≤ angle < 2π.
    pub angle: f64,
    /// Field angle of the turret in radians, 0 ≤ turret < 2π (FR-50).
    pub turret: f64,
    /// Position change along x in the previous frame, per second.
    pub vx: f64,
    /// Position change along y in the previous frame, per second.
    pub vy: f64,
    /// Hit points; 0 or less once destroyed.
    pub hp: i32,
    /// Boost reserve in frames (FR-23).
    pub boost_left: f64,
    /// The cannon.
    pub cannon: Weapon,
    /// The machine gun.
    pub machine_gun: Weapon,
    /// The missile launcher (FR-57).
    pub missile: Weapon,
    /// First frame in which the robot can strike again (FR-63).
    pub melee_ready_at: u32,
    /// Whether the shield was up in the last simulated frame (FR-53).
    pub shield: bool,
    /// Time reserve, strength and reload of the shield (FR-69 to FR-71).
    pub shield_state: Shield,
    /// Index of the frame in which the robot was destroyed; `None` while alive.
    pub destroyed_at: Option<u32>,
    /// Boost ran empty and is unavailable until the reserve is full (FR-24).
    boost_locked: bool,
    /// The first `update` error was already reported (FR-36).
    error_reported: bool,
}

impl Robot {
    /// Whether the robot is still in the match.
    pub fn is_alive(&self) -> bool {
        self.destroyed_at.is_none()
    }

    /// Whether boost is unavailable: the reserve ran empty and is not yet
    /// back at 100 (FR-24).
    pub fn boost_unavailable(&self) -> bool {
        self.boost_locked
    }

    /// Frames until the next strike is ready, seen from `frame`; 0 when it
    /// is ready (FR-63).
    pub fn melee_wait(&self, frame: u32) -> u32 {
        self.melee_ready_at.saturating_sub(frame)
    }

    fn weapon_mut(&mut self, kind: BulletKind) -> &mut Weapon {
        match kind {
            BulletKind::Cannon => &mut self.cannon,
            BulletKind::MachineGun => &mut self.machine_gun,
            BulletKind::Missile => &mut self.missile,
        }
    }

    /// Turns the robot and updates its boost reserve; returns the distance it
    /// wants to move in this frame (FR-20, FR-21, FR-23, FR-24).
    fn steer(&mut self, command: &Command) -> f64 {
        self.angle = normalize_angle(self.angle + command.turn / 100.0 * PI / 20.0);
        let boosting = command.boost && !self.boost_locked;
        if boosting {
            self.boost_left -= 1.0;
            self.boost_locked = self.boost_left <= 0.0;
        } else {
            self.boost_left = (self.boost_left + 0.5).min(BOOST_MAX);
            self.boost_locked &= self.boost_left < BOOST_MAX;
        }
        let factor = if boosting { 3.0 } else { 1.0 };
        command.throttle * factor * FRAME_SECONDS
    }
}

/// A flying bullet.
#[derive(Debug, Clone, PartialEq)]
pub struct Bullet {
    /// Position x.
    pub x: f64,
    /// Position y.
    pub y: f64,
    /// Velocity along x in units per second.
    pub vx: f64,
    /// Velocity along y in units per second.
    pub vy: f64,
    /// The weapon that fired it.
    pub kind: BulletKind,
    /// ID of the robot that fired it.
    pub owner: u32,
    /// Frames of flight done so far; 0 for a bullet that has not moved yet
    /// (FR-60).
    pub age: u32,
}

/// A shot fired in a frame (game-window FR-38).
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// ID of the robot that fired.
    pub robot: u32,
    /// The weapon that fired.
    pub kind: BulletKind,
}

/// The point where a bullet stopped on a robot or an obstacle, or where a
/// missile exploded, in a frame (FR-30, FR-65, game-window FR-38).
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    /// Position x of the point where the bullet stopped.
    pub x: f64,
    /// Position y of the point where the bullet stopped.
    pub y: f64,
    /// The weapon that fired the bullet.
    pub kind: BulletKind,
    /// Whether this is the explosion of a missile (FR-65, game-window
    /// FR-38), with `x` and `y` the explosion point; `false` for a bullet
    /// that stopped on a robot, or a shell or round on an obstacle.
    pub explosion: bool,
}

/// What happened in one simulated frame, for the effects of the game window
/// (game-window FR-38). It only reports; it changes nothing in the match.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Events {
    /// The shots fired in the frame, in ascending robot ID order.
    pub shots: Vec<Shot>,
    /// The bullets that stopped on a robot or an obstacle and the missiles
    /// that exploded in the frame. A bullet that left the field, or that
    /// stopped on a missile, is not listed.
    pub impacts: Vec<Impact>,
    /// IDs of the robots that moved with boost in the frame (FR-23), in
    /// ascending order. A boosting robot that did not move is not listed.
    pub boosted: Vec<u32>,
    /// IDs of the robots that struck in the frame (FR-62), in ascending
    /// order, whether the strike hit a robot or not. A request while the
    /// strike is not ready, or while the shield is up (FR-54), is not listed.
    pub strikes: Vec<u32>,
}

/// What a bullet hits in a frame.
enum Hit {
    /// The robot at this index.
    Robot(usize),
    Obstacle,
    /// The missile at this index in the bullets (FR-66).
    Missile(usize),
}

/// One match: create it with [`Match::new`], call [`Match::step`] until
/// [`Match::result`] is `Some`, and read the state between frames.
pub struct Match {
    obstacles: Vec<Obstacle>,
    robots: Vec<Robot>,
    scripts: Vec<Script>,
    bullets: Vec<Bullet>,
    /// The health packs on the field, in the order in which they appeared
    /// (FR-72, FR-76).
    packs: Vec<Pack>,
    /// The positions the packs appear at, used in order and cycling (FR-74).
    pack_spots: Vec<Pack>,
    /// How many packs have appeared so far.
    packs_appeared: usize,
    frames: u32,
    result: Option<String>,
    /// What happened in the last simulated frame (game-window FR-38).
    events: Events,
}

impl Match {
    /// Starts a match. `scripts[n]` controls robot n + 1, which starts at
    /// `arena.robots[n]`; when the two lengths differ, the extra entries are
    /// ignored. The arena is used as given, without any overlap check.
    pub fn new(scripts: Vec<Script>, arena: Arena) -> Self {
        let full = |kind: BulletKind| Weapon {
            ammo: kind.magazine(),
            ready_at: 0,
        };
        let robots = (1..)
            .zip(arena.robots.iter().take(scripts.len()))
            .map(|(id, start)| Robot {
                id,
                x: start.x,
                y: start.y,
                angle: normalize_angle(start.angle),
                turret: normalize_angle(start.angle),
                vx: 0.0,
                vy: 0.0,
                hp: START_HP,
                boost_left: BOOST_MAX,
                cannon: full(BulletKind::Cannon),
                machine_gun: full(BulletKind::MachineGun),
                missile: full(BulletKind::Missile),
                melee_ready_at: 0,
                shield: false,
                shield_state: Shield::new(),
                destroyed_at: None,
                boost_locked: false,
                error_reported: false,
            })
            .collect();
        Self {
            obstacles: arena.obstacles,
            robots,
            scripts,
            bullets: Vec::new(),
            packs: Vec::new(),
            pack_spots: arena.packs,
            packs_appeared: 0,
            frames: 0,
            result: None,
            events: Events::default(),
        }
    }

    /// All robots in ascending ID order, destroyed ones included.
    pub fn robots(&self) -> &[Robot] {
        &self.robots
    }

    /// The flying bullets, oldest first.
    pub fn bullets(&self) -> &[Bullet] {
        &self.bullets
    }

    /// The health packs on the field, in the order in which they appeared
    /// (FR-72).
    pub fn packs(&self) -> &[Pack] {
        &self.packs
    }

    /// The obstacles in arena order.
    pub fn obstacles(&self) -> &[Obstacle] {
        &self.obstacles
    }

    /// Number of frames simulated so far; also the index of the next frame.
    pub fn frames(&self) -> u32 {
        self.frames
    }

    /// The text after `result: ` (`win 1`, `draw 1 2`, `no survivors`) once
    /// the match has ended, `None` before (FR-41 to FR-43).
    pub fn result(&self) -> Option<&str> {
        self.result.as_deref()
    }

    /// What happened in the last simulated frame (game-window FR-38): the
    /// shots fired, the points where bullets stopped and the robots that
    /// moved with boost. Empty before the first [`Match::step`]; each step
    /// replaces the events of the step before.
    pub fn events(&self) -> &Events {
        &self.events
    }

    /// Simulates one frame (FR-19). Does nothing once the match has ended.
    ///
    /// Returns the diagnostic lines of FR-36 (`robot <id>: frame <n>:
    /// <message>`, without line ending) for robots whose `update` failed for
    /// the first time in this frame; the caller decides where they go.
    pub fn step(&mut self) -> Vec<String> {
        if self.result.is_some() {
            return Vec::new();
        }
        self.events = Events::default();
        self.refill_magazines();
        self.add_pack();
        let (commands, errors) = self.run_scripts();
        for (index, command) in commands.iter().enumerate() {
            if self.robots[index].is_alive() {
                self.move_robot(index, command);
            }
        }
        self.pick_up_packs();
        self.fire_weapons(&commands);
        let mut damage = self.strike(&commands);
        self.move_bullets(&mut damage);
        self.apply_damage(&damage);
        for robot in self.robots.iter_mut().filter(|r| r.is_alive()) {
            robot.shield_state.end_frame(self.frames, robot.shield);
        }
        self.frames += 1;
        self.result = self.decide();
        errors
    }

    /// Lets a health pack appear when one is due (FR-72, FR-74).
    fn add_pack(&mut self) {
        let due = self.frames > 0 && self.frames.is_multiple_of(PACK_INTERVAL);
        if !due || self.packs.len() >= MAX_PACKS || self.pack_spots.is_empty() {
            return;
        }
        let spot = self.pack_spots[self.packs_appeared % self.pack_spots.len()];
        self.packs.push(spot);
        self.packs_appeared += 1;
    }

    /// Removes every pack a robot reaches and heals that robot (FR-75).
    fn pick_up_packs(&mut self) {
        let robots = &mut self.robots;
        self.packs.retain(|pack| {
            let taker = pack_taker(pack.x, pack.y, robots);
            if let Some(index) = taker {
                robots[index].hp = healed(robots[index].hp);
            }
            taker.is_none()
        });
    }

    /// A magazine is full again from the frame in which its reload ends (FR-27).
    fn refill_magazines(&mut self) {
        let frame = self.frames;
        for robot in &mut self.robots {
            for kind in [
                BulletKind::Cannon,
                BulletKind::MachineGun,
                BulletKind::Missile,
            ] {
                let weapon = robot.weapon_mut(kind);
                if weapon.ammo == 0 && frame >= weapon.ready_at {
                    weapon.ammo = kind.magazine();
                }
            }
        }
    }

    /// Step 1: one command per robot (the default for a destroyed or failing
    /// one) and the FR-36 lines of first failures. The shields go up only
    /// after every `update` ran, so each input shows the frame before (FR-53).
    fn run_scripts(&mut self) -> (Vec<Command>, Vec<String>) {
        let mut commands = Vec::new();
        let mut errors = Vec::new();
        for index in 0..self.robots.len() {
            let mut command = Command::default();
            if self.robots[index].is_alive() {
                match self.scripts[index].update(self, index) {
                    Ok(c) => command = c,
                    Err(message) => errors.extend(self.first_error(index, &message)),
                }
            }
            commands.push(command);
        }
        for (robot, command) in self.robots.iter_mut().zip(&commands) {
            robot.shield = command.shield;
        }
        (commands, errors)
    }

    /// The FR-36 line for a failed `update`, only for the robot's first failure.
    fn first_error(&mut self, index: usize, message: &str) -> Option<String> {
        let frame = self.frames;
        let robot = &mut self.robots[index];
        let first = !std::mem::replace(&mut robot.error_reported, true);
        first.then(|| format!("robot {}: frame {frame}: {message}", robot.id))
    }

    /// Step 2 for one robot: turn, turn the turret (FR-51), then move one
    /// axis at a time (FR-22).
    fn move_robot(&mut self, index: usize, command: &Command) {
        let boosting = command.boost && !self.robots[index].boost_locked;
        let distance = self.robots[index].steer(command);
        let robot = &mut self.robots[index];
        let target = command
            .aim
            .map_or(robot.angle, |aim| normalize_angle(aim.to_radians()));
        robot.turret = turn_turret(robot.turret, target);
        let (old_x, old_y, angle) = {
            let r = &self.robots[index];
            (r.x, r.y, r.angle)
        };
        let (mut x, mut y) = (old_x, old_y);
        let new_x =
            (old_x + angle.cos() * distance).clamp(ROBOT_RADIUS, FIELD_WIDTH - ROBOT_RADIUS);
        if !self.blocked(index, new_x, y) {
            x = new_x;
        }
        let new_y =
            (old_y + angle.sin() * distance).clamp(ROBOT_RADIUS, FIELD_HEIGHT - ROBOT_RADIUS);
        if !self.blocked(index, x, new_y) {
            y = new_y;
        }
        let robot = &mut self.robots[index];
        robot.vx = (x - old_x) / FRAME_SECONDS;
        robot.vy = (y - old_y) / FRAME_SECONDS;
        (robot.x, robot.y) = (x, y);
        if boosting && (x, y) != (old_x, old_y) {
            self.events.boosted.push(robot.id);
        }
    }

    /// Whether the robot at `index` would overlap an obstacle or another
    /// living robot when its center is at (`x`, `y`).
    fn blocked(&self, index: usize, x: f64, y: f64) -> bool {
        let hits_obstacle = self
            .obstacles
            .iter()
            .any(|o| point_rect_distance(x, y, o) < ROBOT_RADIUS);
        let hits_robot = self.robots.iter().enumerate().any(|(i, other)| {
            i != index && other.is_alive() && (other.x - x).hypot(other.y - y) < 2.0 * ROBOT_RADIUS
        });
        hits_obstacle || hits_robot
    }

    /// Step 3: every living robot fires the weapons it asked for and that are
    /// ready (FR-25 to FR-27).
    fn fire_weapons(&mut self, commands: &[Command]) {
        let frame = self.frames;
        for (robot, command) in self.robots.iter_mut().zip(commands) {
            let wanted = [
                (BulletKind::Cannon, command.cannon),
                (BulletKind::MachineGun, command.machine_gun),
                (BulletKind::Missile, command.missile),
            ];
            for (kind, _) in wanted.into_iter().filter(|&(_, wanted)| wanted) {
                let weapon = robot.weapon_mut(kind);
                if !robot_can_fire(weapon, frame) {
                    continue;
                }
                let weapon = robot.weapon_mut(kind);
                weapon.ammo -= 1;
                weapon.ready_at = frame + kind.delay(weapon.ammo);
                self.bullets.push(Bullet {
                    x: robot.x,
                    y: robot.y,
                    vx: robot.turret.cos() * kind.speed(),
                    vy: robot.turret.sin() * kind.speed(),
                    kind,
                    owner: robot.id,
                    age: 0,
                });
                let robot = robot.id;
                self.events.shots.push(Shot { robot, kind });
            }
        }
    }

    /// Step 3, strikes: every robot that asked for a strike and whose strike
    /// is ready hits the robots in reach (FR-62, FR-63). Returns the damage
    /// per robot index.
    fn strike(&mut self, commands: &[Command]) -> Vec<i32> {
        let frame = self.frames;
        let mut damage = vec![0; self.robots.len()];
        for (index, command) in commands.iter().enumerate() {
            if !command.melee || frame < self.robots[index].melee_ready_at {
                continue;
            }
            self.robots[index].melee_ready_at = frame + STRIKE_INTERVAL;
            self.events.strikes.push(self.robots[index].id);
            let striker = &self.robots[index];
            for (other, hurt) in self.robots.iter().zip(&mut damage) {
                if other.id != striker.id && other.is_alive() && strike_hits(striker, other) {
                    *hurt += STRIKE_DAMAGE;
                }
            }
        }
        damage
    }

    /// Step 4: moves every bullet and removes those that hit something, left
    /// the field or flew too long. Adds the damage per robot index to
    /// `damage` (FR-30, FR-31, FR-56, FR-60, FR-65, FR-66).
    fn move_bullets(&mut self, damage: &mut [i32]) {
        // Bullets stay in place while the others move, so that a missile can
        // be hit where it is at that moment (FR-66); `gone` marks the removed.
        let mut gone = vec![false; self.bullets.len()];
        for index in 0..self.bullets.len() {
            if !gone[index] {
                self.move_bullet(index, &mut gone, damage);
            }
        }
        let mut gone = gone.into_iter();
        self.bullets.retain(|_| !gone.next().unwrap_or(false));
    }

    /// Moves the bullet at `index` for one frame. Marks it, and a missile it
    /// shot down, in `gone` when its flight ends.
    fn move_bullet(&mut self, index: usize, gone: &mut [bool], damage: &mut [i32]) {
        let mut bullet = self.bullets[index].clone();
        self.steer_missile(&mut bullet);
        let end = (
            bullet.x + bullet.vx * FRAME_SECONDS,
            bullet.y + bullet.vy * FRAME_SECONDS,
        );
        let Some((t, hit)) = self.first_hit(&bullet, end, gone) else {
            (bullet.x, bullet.y) = end;
            bullet.age += 1;
            let spent = bullet.kind == BulletKind::Missile && bullet.age >= MISSILE_LIFE;
            gone[index] = spent || !in_field(end);
            // A missile that leaves the field does not explode (FR-65).
            if spent && in_field(end) {
                self.explode(end, damage);
            }
            self.bullets[index] = bullet;
            return;
        };
        gone[index] = true;
        let point = (
            bullet.x + (end.0 - bullet.x) * t,
            bullet.y + (end.1 - bullet.y) * t,
        );
        self.stop_bullet(bullet.kind, point, hit, gone, damage);
    }

    /// What follows when a bullet of `kind` stops at `point` on `hit`
    /// (FR-30, FR-56, FR-65, FR-66).
    fn stop_bullet(
        &mut self,
        kind: BulletKind,
        point: (f64, f64),
        hit: Hit,
        gone: &mut [bool],
        damage: &mut [i32],
    ) {
        let is_missile = kind == BulletKind::Missile;
        match hit {
            Hit::Missile(other) => {
                gone[other] = true;
                let missile = &self.bullets[other];
                self.explode((missile.x, missile.y), damage);
                if is_missile {
                    self.explode(point, damage);
                }
            }
            Hit::Obstacle if is_missile => self.explode(point, damage),
            Hit::Obstacle => self.report_impact(point, kind, false),
            Hit::Robot(index) => {
                self.report_impact(point, kind, false);
                if !self.shield_stops(index, point, kind.damage()) {
                    damage[index] += kind.damage();
                }
            }
        }
    }

    /// A missile explodes at `point`: reports it and adds the blast damage
    /// per robot index to `damage` (FR-65).
    fn explode(&mut self, point: (f64, f64), damage: &mut [i32]) {
        self.report_impact(point, BulletKind::Missile, true);
        let blast = blast_damage(point.0, point.1, &self.robots);
        for (total, blast) in damage.iter_mut().zip(blast) {
            *total += blast;
        }
    }

    /// Reports an impact of the frame to the window (game-window FR-38).
    fn report_impact(&mut self, (x, y): (f64, f64), kind: BulletKind, explosion: bool) {
        self.events.impacts.push(Impact {
            x,
            y,
            kind,
            explosion,
        });
    }

    /// Turns a missile toward its target, if it has one (FR-58, FR-59).
    fn steer_missile(&self, bullet: &mut Bullet) {
        if bullet.kind != BulletKind::Missile {
            return;
        }
        let Some(index) = missile_target(bullet.x, bullet.y, bullet.owner, &self.robots) else {
            return;
        };
        let target = &self.robots[index];
        let wanted = (target.y - bullet.y).atan2(target.x - bullet.x);
        let direction = turn_missile(bullet.vy.atan2(bullet.vx), wanted);
        bullet.vx = direction.cos() * bullet.kind.speed();
        bullet.vy = direction.sin() * bullet.kind.speed();
    }

    /// Whether the shield of the robot at `index` is up and stops a bullet
    /// with `damage` at the hit point (FR-56); a stopped hit takes its damage
    /// from the shield's strength (FR-69).
    fn shield_stops(&mut self, index: usize, (x, y): (f64, f64), damage: i32) -> bool {
        let robot = &mut self.robots[index];
        robot.shield
            && in_front(robot.x, robot.y, robot.angle, x, y)
            && robot.shield_state.absorb(damage)
    }

    /// The first thing on the segment from `bullet` to `end`, with the
    /// fraction of the segment at which the bullet stops; an obstacle wins
    /// against an equally near robot (FR-30), and both win against an
    /// equally near missile (FR-66). `gone` marks the bullets already removed.
    fn first_hit(&self, bullet: &Bullet, end: (f64, f64), gone: &[bool]) -> Option<(f64, Hit)> {
        let solid = self.first_solid(bullet, end);
        let nearest = solid.as_ref().map_or(f64::INFINITY, |(t, _)| *t);
        match self.nearest_missile(bullet, end, gone) {
            Some((t, index)) if t < nearest => Some((t, Hit::Missile(index))),
            _ => solid,
        }
    }

    /// The first robot or obstacle on the segment from `bullet` to `end`;
    /// an obstacle wins against an equally near robot (FR-30).
    fn first_solid(&self, bullet: &Bullet, end: (f64, f64)) -> Option<(f64, Hit)> {
        let start = (bullet.x, bullet.y);
        let obstacle = self
            .obstacles
            .iter()
            .filter_map(|o| segment_rect_hit(start, end, o))
            .min_by(f64::total_cmp);
        let robot = self.nearest_robot(bullet, end);
        match (robot, obstacle) {
            (Some((t, index)), Some(wall)) if t < wall => Some((t, Hit::Robot(index))),
            (Some((t, index)), None) => Some((t, Hit::Robot(index))),
            (_, Some(wall)) => Some((wall, Hit::Obstacle)),
            (None, None) => None,
        }
    }

    /// The first flying missile of another owner on the segment from
    /// `bullet` to `end`, as (fraction of the segment, bullet index)
    /// (FR-66, FR-67).
    fn nearest_missile(
        &self,
        bullet: &Bullet,
        end: (f64, f64),
        gone: &[bool],
    ) -> Option<(f64, usize)> {
        let start = (bullet.x, bullet.y);
        let hit = |m: &Bullet| segment_circle_hit(start, end, (m.x, m.y), MISSILE_RADIUS);
        self.bullets
            .iter()
            .enumerate()
            .filter(|(i, m)| !gone[*i] && m.kind == BulletKind::Missile && m.owner != bullet.owner)
            .filter_map(|(i, m)| hit(m).map(|t| (t, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// The first living robot other than the owner on the segment from
    /// `bullet` to `end`, as (fraction of the segment, robot index).
    fn nearest_robot(&self, bullet: &Bullet, end: (f64, f64)) -> Option<(f64, usize)> {
        let start = (bullet.x, bullet.y);
        let hit = |r: &Robot| segment_circle_hit(start, end, (r.x, r.y), ROBOT_RADIUS);
        self.robots
            .iter()
            .enumerate()
            .filter(|(_, r)| r.is_alive() && r.id != bullet.owner)
            .filter_map(|(i, r)| hit(r).map(|t| (t, i)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
    }

    /// Step 5: applies the damage of the frame at once and removes the
    /// destroyed robots (FR-32).
    fn apply_damage(&mut self, damage: &[i32]) {
        let frame = self.frames;
        for (robot, damage) in self.robots.iter_mut().zip(damage) {
            robot.hp -= damage;
            if robot.is_alive() && robot.hp <= 0 {
                robot.destroyed_at = Some(frame);
            }
        }
    }

    /// Step 6: the result when the match has ended (FR-41 to FR-43).
    fn decide(&self) -> Option<String> {
        let alive: Vec<(u32, i32)> = self
            .robots
            .iter()
            .filter(|r| r.is_alive())
            .map(|r| (r.id, r.hp))
            .collect();
        match alive.as_slice() {
            [] => Some("no survivors".to_string()),
            [(id, _)] => Some(format!("win {id}")),
            _ if self.frames >= MAX_FRAMES => Some(timeout_result(&alive)),
            _ => None,
        }
    }
}

/// Whether a weapon with ammunition is ready in `frame`.
fn robot_can_fire(weapon: &Weapon, frame: u32) -> bool {
    weapon.ammo > 0 && frame >= weapon.ready_at
}

/// Whether a point is inside the field or on its edge (FR-31).
fn in_field((x, y): (f64, f64)) -> bool {
    (0.0..=FIELD_WIDTH).contains(&x) && (0.0..=FIELD_HEIGHT).contains(&y)
}

/// Brings an angle in radians into the range 0 ≤ angle < 2π (FR-10).
pub fn normalize_angle(angle: f64) -> f64 {
    let wrapped = angle.rem_euclid(TAU);
    // A tiny negative angle rounds up to exactly 2π.
    if wrapped < TAU { wrapped } else { 0.0 }
}

/// The turret's angle after one frame of turning toward its target (FR-52).
///
/// `current` is the turret's angle and `target` the angle it should reach,
/// both field angles in radians in the range 0 ≤ angle < 2π. The turret
/// turns by the shorter way, at most π/10. Returns `target` itself when the
/// difference is at most π/10; when the target is exactly opposite, the
/// turret turns toward +y (the angle grows). The result is in the range
/// 0 ≤ angle < 2π.
pub fn turn_turret(current: f64, target: f64) -> f64 {
    turn_toward(current, target, PI / 10.0)
}

/// `current` turned toward `target` by the shorter way, at most `limit`
/// (FR-52, FR-58): `target` itself when the difference is at most `limit`,
/// and toward +y when the target is exactly opposite.
fn turn_toward(current: f64, target: f64, limit: f64) -> f64 {
    let diff = (target - current).rem_euclid(TAU);
    if diff <= limit + EPSILON || diff >= TAU - limit - EPSILON {
        target
    } else if diff <= PI + EPSILON {
        normalize_angle(current + limit)
    } else {
        normalize_angle(current - limit)
    }
}

/// Whether a point is on the front of a robot (FR-56, FR-62).
///
/// (`x`, `y`) is the robot's center, `angle` its angle in radians and
/// (`px`, `py`) the point: where a bullet stopped, or the center of a robot
/// in reach of a strike. Returns `true` when the angle between the robot's
/// angle and the direction from the center to the point is at most π/3
/// (60 degrees), whatever the distance.
pub fn in_front(x: f64, y: f64, angle: f64, px: f64, py: f64) -> bool {
    let direction = (py - y).atan2(px - x);
    let diff = (direction - angle + PI).rem_euclid(TAU) - PI;
    diff.abs() <= PI / 3.0 + EPSILON
}

/// The flight direction of a missile after one frame of turning toward its
/// target (FR-58).
///
/// `current` is the missile's flight direction and `target` the direction
/// from the missile to its target's center, both in radians; any value is
/// allowed. The missile turns by the shorter way, at most π/30. Returns
/// `target` when the difference is at most π/30; when the target is exactly
/// behind (a difference of π), the missile turns toward +y (the angle
/// grows). The result is equal to the new direction modulo 2π.
pub fn turn_missile(current: f64, target: f64) -> f64 {
    turn_toward(current, target, PI / 30.0)
}

/// The robot a missile at (`x`, `y`) fired by the robot with ID `owner`
/// turns toward (FR-58).
///
/// `robots` holds all robots in ascending ID order. Returns the index in
/// `robots` of the nearest living robot other than the owner whose center is
/// at most 400 from the missile; of two equally near robots the one with the
/// lower ID. Returns `None` when there is no such robot.
pub fn missile_target(x: f64, y: f64, owner: u32, robots: &[Robot]) -> Option<usize> {
    robots
        .iter()
        .enumerate()
        .filter(|(_, r)| r.is_alive() && r.id != owner)
        .map(|(i, r)| (i, (r.x - x).hypot(r.y - y)))
        .filter(|&(_, distance)| distance <= MISSILE_SIGHT)
        // `min_by` keeps the first of equal distances: the lower ID.
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The blast damage of a missile exploding at (`x`, `y`) (FR-65).
///
/// `robots` holds all robots. Returns the damage per robot index: 10 for
/// every living robot whose center is at most 60 from the explosion point,
/// the missile's owner included, and 0 for every other robot. A shield does
/// not matter (FR-68).
pub fn blast_damage(x: f64, y: f64, robots: &[Robot]) -> Vec<i32> {
    let hit = |r: &Robot| r.is_alive() && (r.x - x).hypot(r.y - y) <= BLAST_RADIUS;
    robots
        .iter()
        .map(|r| if hit(r) { BLAST_DAMAGE } else { 0 })
        .collect()
}

/// Frames between two health packs (FR-72).
const PACK_INTERVAL: u32 = 200;
/// Most health packs on the field at once (FR-72).
const MAX_PACKS: usize = 3;
/// Largest distance from a robot's center to a pack it picks up (FR-75).
const PACK_REACH: f64 = 36.0;
/// HP a health pack gives (FR-75).
const PACK_HEAL: i32 = 30;

/// The robot that picks up a health pack at (`x`, `y`) (FR-75).
///
/// `robots` holds all robots in ascending ID order. Returns the index of the
/// living robot with the lowest ID whose center is at most 36 from the pack's
/// position, or `None` when there is none.
pub fn pack_taker(x: f64, y: f64, robots: &[Robot]) -> Option<usize> {
    robots
        .iter()
        .position(|r| r.is_alive() && (r.x - x).hypot(r.y - y) <= PACK_REACH)
}

/// The HP of a robot that had `hp` and picks up a health pack: 30 more, up
/// to 100 (FR-75).
pub fn healed(hp: i32) -> i32 {
    (hp + PACK_HEAL).min(START_HP)
}

/// Whether a strike of `striker` reaches `other` (FR-62).
///
/// Returns `true` when the center of `other` is at most 80 from the center of
/// `striker` and on its front (the angle between the striker's angle and the
/// direction to `other` is at most π/3). It does not check that `other` is
/// alive or is another robot than `striker`; the caller does.
pub fn strike_hits(striker: &Robot, other: &Robot) -> bool {
    let distance = (other.x - striker.x).hypot(other.y - striker.y);
    distance <= STRIKE_REACH && in_front(striker.x, striker.y, striker.angle, other.x, other.y)
}

/// The result of a match that reached the frame limit (FR-43).
///
/// `alive` holds `(id, hp)` of the living robots in ascending ID order and has
/// at least two entries. Returns the text after `result: `: `win <id>` when one
/// robot has more HP than every other, otherwise `draw <ids>` with the IDs that
/// share the highest HP.
pub fn timeout_result(alive: &[(u32, i32)]) -> String {
    let best = alive.iter().map(|&(_, hp)| hp).max();
    let ids: Vec<String> = alive
        .iter()
        .filter(|&&(_, hp)| Some(hp) == best)
        .map(|(id, _)| id.to_string())
        .collect();
    let kind = if ids.len() == 1 { "win" } else { "draw" };
    format!("{kind} {}", ids.join(" "))
}

#[cfg(test)]
impl Match {
    /// Test setup for the tests of other modules: makes `frame` the index of
    /// the next frame and gives robot 1 `hp` HP.
    pub(crate) fn set_frame_and_hp(&mut self, frame: u32, hp: i32) {
        self.frames = frame;
        self.robots[0].hp = hp;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fr_10_angle_in_range_is_unchanged() {
        assert_eq!(normalize_angle(0.0), 0.0);
        assert_eq!(normalize_angle(1.5), 1.5);
    }

    #[test]
    fn fr_10_angle_wraps_into_range() {
        assert_eq!(normalize_angle(TAU), 0.0);
        assert!((normalize_angle(-PI / 20.0) - (TAU - PI / 20.0)).abs() < 1e-12);
        assert!((normalize_angle(TAU + 0.25) - 0.25).abs() < 1e-12);
        assert!((normalize_angle(-3.0 * TAU + 1.0) - 1.0).abs() < 1e-12);
    }

    #[test]
    fn fr_10_tiny_negative_angle_stays_below_two_pi() {
        let angle = normalize_angle(-1e-20);
        assert!((0.0..TAU).contains(&angle), "{angle}");
    }

    #[test]
    fn fr_25_machine_gun_numbers() {
        let gun = BulletKind::MachineGun;
        assert_eq!((gun.damage(), gun.magazine()), (2, 40));
        assert_eq!(gun.speed(), 600.0);
        // Fire interval while shots are left, down to the last one.
        assert_eq!((gun.delay(39), gun.delay(1)), (5, 5));
    }

    #[test]
    fn fr_25_cannon_numbers_are_unchanged() {
        let gun = BulletKind::Cannon;
        assert_eq!((gun.damage(), gun.magazine()), (20, 5));
        assert_eq!((gun.speed(), gun.delay(4)), (400.0, 100));
    }

    #[test]
    fn fr_27_reload_frames_of_each_weapon() {
        assert_eq!(BulletKind::Cannon.reload(), 300);
        assert_eq!(BulletKind::MachineGun.reload(), 200);
    }

    /// A robot whose boost reserve is `boost_left`, locked or not.
    fn robot(boost_left: f64, boost_locked: bool) -> Robot {
        let weapon = Weapon {
            ammo: 0,
            ready_at: 0,
        };
        Robot {
            id: 1,
            x: 0.0,
            y: 0.0,
            angle: 0.0,
            turret: 0.0,
            vx: 0.0,
            vy: 0.0,
            hp: START_HP,
            boost_left,
            cannon: weapon,
            machine_gun: weapon,
            missile: weapon,
            melee_ready_at: 0,
            shield: false,
            shield_state: Shield::new(),
            destroyed_at: None,
            boost_locked,
            error_reported: false,
        }
    }

    #[test]
    fn fr_24_boost_is_unavailable_only_while_locked() {
        assert!(!robot(BOOST_MAX, false).boost_unavailable());
        // Not empty yet: a low reserve alone does not make boost unavailable.
        assert!(!robot(0.5, false).boost_unavailable());
        assert!(robot(0.0, true).boost_unavailable());
        assert!(robot(99.5, true).boost_unavailable());
    }

    #[test]
    fn fr_57_missile_numbers() {
        let gun = BulletKind::Missile;
        assert_eq!((gun.damage(), gun.magazine()), (25, 4));
        assert_eq!(gun.speed(), 240.0);
        // Fire interval while shots are left, down to the last one.
        assert_eq!((gun.delay(3), gun.delay(1)), (60, 60));
        assert_eq!(gun.reload(), 400);
    }

    #[test]
    fn fr_40_missile_bullet_type_name() {
        assert_eq!(BulletKind::Missile.name(), "missile");
    }

    #[test]
    fn ac_80_front_of_a_robot_with_angle_0() {
        assert!(in_front(0.0, 0.0, 0.0, 24.0, 0.0));
        assert!(in_front(0.0, 0.0, 0.0, 17.0, 17.0));
        assert!(!in_front(0.0, 0.0, 0.0, 0.0, 24.0));
        assert!(!in_front(0.0, 0.0, 0.0, 0.0, -24.0));
        assert!(!in_front(0.0, 0.0, 0.0, -24.0, 0.0));
    }

    #[test]
    fn ac_80_front_of_a_robot_with_angle_half_pi() {
        assert!(in_front(0.0, 0.0, PI / 2.0, 0.0, 24.0));
        assert!(!in_front(0.0, 0.0, PI / 2.0, 24.0, 0.0));
    }

    /// The point at `degrees` and `distance` from (300, 200).
    fn point_at(degrees: f64, distance: f64) -> (f64, f64) {
        let angle = degrees * DEG;
        (
            300.0 + angle.cos() * distance,
            200.0 + angle.sin() * distance,
        )
    }

    #[test]
    fn fr_56_front_ends_at_60_degrees_on_both_sides() {
        for (degrees, front) in [
            (59.99, true),
            (60.01, false),
            (-59.99, true),
            (-60.01, false),
        ] {
            let (px, py) = point_at(degrees, 24.0);
            assert_eq!(in_front(300.0, 200.0, 0.0, px, py), front, "{degrees}");
        }
    }

    #[test]
    fn fr_56_front_wraps_around_angle_zero() {
        // Robot angle 350 degrees: 40 degrees is 50 away, 60 degrees is 70 away.
        let (px, py) = point_at(40.0, 24.0);
        assert!(in_front(300.0, 200.0, 350.0 * DEG, px, py));
        let (px, py) = point_at(60.0, 24.0);
        assert!(!in_front(300.0, 200.0, 350.0 * DEG, px, py));
        // Robot angle 10 degrees: 320 degrees is 50 away, 300 degrees is 70 away.
        let (px, py) = point_at(320.0, 24.0);
        assert!(in_front(300.0, 200.0, 10.0 * DEG, px, py));
        let (px, py) = point_at(300.0, 24.0);
        assert!(!in_front(300.0, 200.0, 10.0 * DEG, px, py));
    }

    #[test]
    fn fr_56_front_does_not_depend_on_the_distance() {
        let (px, py) = point_at(30.0, 70.0);
        assert!(in_front(300.0, 200.0, 0.0, px, py));
        let (px, py) = point_at(90.0, 1.0);
        assert!(!in_front(300.0, 200.0, 0.0, px, py));
    }

    /// Two angles are the same direction, to 6 decimals.
    fn same_direction(actual: f64, expected: f64) {
        let diff = (actual - expected + PI).rem_euclid(TAU) - PI;
        assert!(diff.abs() < 1e-6, "{actual} != {expected}");
    }

    #[test]
    fn ac_87_missile_turns_at_most_6_degrees() {
        same_direction(turn_missile(0.0, PI / 2.0), PI / 30.0);
        same_direction(turn_missile(0.0, -PI / 2.0), -PI / 30.0);
    }

    #[test]
    fn ac_87_missile_snaps_to_a_target_within_the_limit() {
        same_direction(turn_missile(0.0, PI / 60.0), PI / 60.0);
    }

    #[test]
    fn ac_87_target_exactly_behind_turns_the_missile_toward_plus_y() {
        same_direction(turn_missile(0.0, PI), PI / 30.0);
    }

    #[test]
    fn fr_58_missile_difference_of_exactly_6_degrees_snaps() {
        same_direction(turn_missile(1.0, 1.0 + PI / 30.0), 1.0 + PI / 30.0);
        same_direction(turn_missile(1.0, 1.0 - PI / 30.0), 1.0 - PI / 30.0);
        same_direction(turn_missile(0.3, 0.3), 0.3);
    }

    #[test]
    fn fr_58_missile_takes_the_shorter_way_across_zero() {
        same_direction(turn_missile(350.0 * DEG, 30.0 * DEG), 356.0 * DEG);
        same_direction(turn_missile(10.0 * DEG, 330.0 * DEG), 4.0 * DEG);
        same_direction(turn_missile(0.0, 270.0 * DEG), 354.0 * DEG);
        same_direction(turn_missile(357.0 * DEG, 2.0 * DEG), 2.0 * DEG);
        // Exactly behind, from 177 degrees: the +y way goes on to 183.
        same_direction(turn_missile(177.0 * DEG, 357.0 * DEG), 183.0 * DEG);
    }

    /// A living robot `id` at (`x`, `y`) with angle 0.
    fn robot_at(id: u32, x: f64, y: f64) -> Robot {
        Robot {
            id,
            x,
            y,
            ..robot(BOOST_MAX, false)
        }
    }

    #[test]
    fn fr_58_missile_target_is_the_nearest_robot() {
        let robots = [
            robot_at(1, 100.0, 300.0),
            robot_at(2, 500.0, 300.0),
            robot_at(3, 300.0, 400.0),
        ];
        assert_eq!(missile_target(250.0, 300.0, 1, &robots), Some(2));
        assert_eq!(missile_target(450.0, 300.0, 1, &robots), Some(1));
    }

    #[test]
    fn fr_58_missile_never_targets_its_owner() {
        let robots = [robot_at(1, 100.0, 300.0), robot_at(2, 400.0, 300.0)];
        // Just fired: the missile is at its owner's center.
        assert_eq!(missile_target(100.0, 300.0, 1, &robots), Some(1));
        assert_eq!(missile_target(390.0, 300.0, 2, &robots), Some(0));
    }

    #[test]
    fn fr_58_equally_near_robots_give_the_lower_id() {
        let robots = [
            robot_at(1, 0.0, 0.0),
            robot_at(2, 400.0, 300.0),
            robot_at(3, 200.0, 300.0),
        ];
        assert_eq!(missile_target(300.0, 300.0, 1, &robots), Some(1));
    }

    #[test]
    fn fr_58_destroyed_robot_is_not_a_target() {
        let mut robots = [
            robot_at(1, 100.0, 300.0),
            robot_at(2, 200.0, 300.0),
            robot_at(3, 400.0, 300.0),
        ];
        robots[1].destroyed_at = Some(7);
        assert_eq!(missile_target(210.0, 300.0, 1, &robots), Some(2));
    }

    #[test]
    fn fr_58_robot_farther_than_400_is_not_a_target() {
        let robots = [robot_at(1, 100.0, 300.0), robot_at(2, 900.0, 300.0)];
        assert_eq!(missile_target(499.0, 300.0, 1, &robots), None);
        // Exactly 400 is still "at most 400".
        assert_eq!(missile_target(500.0, 300.0, 1, &robots), Some(1));
        // The owner alone is no target, however near.
        assert_eq!(missile_target(110.0, 300.0, 1, &robots[..1]), None);
        assert_eq!(missile_target(110.0, 300.0, 1, &[]), None);
    }

    #[test]
    fn fr_62_strike_reaches_80() {
        let striker = robot_at(1, 100.0, 300.0);
        assert!(strike_hits(&striker, &robot_at(2, 170.0, 300.0)));
        assert!(strike_hits(&striker, &robot_at(2, 180.0, 300.0)));
        assert!(!strike_hits(&striker, &robot_at(2, 180.01, 300.0)));
    }

    #[test]
    fn fr_62_strike_hits_only_the_front_60_degrees() {
        let striker = robot_at(1, 300.0, 200.0);
        for (degrees, hit) in [
            (59.99, true),
            (60.01, false),
            (-59.99, true),
            (180.0, false),
        ] {
            let (x, y) = point_at(degrees, 70.0);
            assert_eq!(strike_hits(&striker, &robot_at(2, x, y)), hit, "{degrees}");
        }
    }

    #[test]
    fn fr_62_strike_follows_the_body_not_the_turret() {
        let mut striker = robot_at(1, 300.0, 200.0);
        striker.angle = PI / 2.0;
        // The turret still points to +x; the body points to +y.
        assert!(strike_hits(&striker, &robot_at(2, 300.0, 270.0)));
        assert!(!strike_hits(&striker, &robot_at(2, 370.0, 200.0)));
    }

    #[test]
    fn fr_43_highest_hp_wins() {
        assert_eq!(timeout_result(&[(1, 100), (2, 80)]), "win 1");
        assert_eq!(timeout_result(&[(1, 20), (2, 80), (3, 60)]), "win 2");
    }

    #[test]
    fn fr_43_shared_highest_hp_is_a_draw() {
        assert_eq!(timeout_result(&[(1, 100), (2, 100)]), "draw 1 2");
        assert_eq!(
            timeout_result(&[(1, 80), (3, 40), (5, 80), (8, 80)]),
            "draw 1 5 8"
        );
    }

    /// One degree in radians.
    const DEG: f64 = PI / 180.0;

    fn close(actual: f64, expected: f64) {
        assert!((actual - expected).abs() < 1e-9, "{actual} != {expected}");
    }

    #[test]
    fn fr_52_turret_already_at_the_target_stays() {
        assert_eq!(turn_turret(0.0, 0.0), 0.0);
        assert_eq!(turn_turret(0.3, 0.3), 0.3);
    }

    #[test]
    fn fr_52_turret_snaps_to_a_target_within_the_limit() {
        // The result is the target itself, not a rounded sum.
        assert_eq!(turn_turret(1.0, 1.0 + 5.0 * DEG), 1.0 + 5.0 * DEG);
        assert_eq!(turn_turret(1.0, 1.0 - 5.0 * DEG), 1.0 - 5.0 * DEG);
        // A difference of exactly π/10 is still "at most π/10".
        assert_eq!(turn_turret(0.0, PI / 10.0), PI / 10.0);
        assert_eq!(turn_turret(PI / 10.0, 0.0), 0.0);
    }

    #[test]
    fn fr_52_turret_turns_at_most_18_degrees() {
        close(turn_turret(0.0, 90.0 * DEG), 18.0 * DEG);
        close(turn_turret(72.0 * DEG, 91.0 * DEG), 90.0 * DEG);
        close(turn_turret(200.0 * DEG, 100.0 * DEG), 182.0 * DEG);
    }

    #[test]
    fn fr_52_turret_takes_the_shorter_way() {
        // 0 → 270 degrees is shorter through 342 than through 18.
        close(turn_turret(0.0, 270.0 * DEG), 342.0 * DEG);
        close(turn_turret(10.0 * DEG, 200.0 * DEG), 352.0 * DEG);
        close(turn_turret(10.0 * DEG, 170.0 * DEG), 28.0 * DEG);
    }

    #[test]
    fn fr_52_turret_wraps_around_zero() {
        close(turn_turret(350.0 * DEG, 30.0 * DEG), 8.0 * DEG);
        close(turn_turret(10.0 * DEG, 330.0 * DEG), 352.0 * DEG);
        // Within the limit across 0/360: the target itself.
        assert_eq!(turn_turret(351.0 * DEG, 9.0 * DEG), 9.0 * DEG);
        assert_eq!(turn_turret(9.0 * DEG, 351.0 * DEG), 351.0 * DEG);
        assert_eq!(turn_turret(355.0 * DEG, 0.0), 0.0);
    }

    #[test]
    fn fr_52_exactly_opposite_target_turns_toward_plus_y() {
        close(turn_turret(0.0, PI), PI / 10.0);
        close(turn_turret(PI, 0.0), PI + PI / 10.0);
        close(turn_turret(PI / 2.0, 3.0 * PI / 2.0), PI / 2.0 + PI / 10.0);
        // From 351 degrees the +y way crosses 0.
        close(turn_turret(351.0 * DEG, 171.0 * DEG), 9.0 * DEG);
    }

    #[test]
    fn fr_52_turret_result_stays_in_range() {
        for (current, target) in [(350.0, 30.0), (10.0, 330.0), (351.0, 171.0), (359.0, 180.0)] {
            let angle = turn_turret(current * DEG, target * DEG);
            assert!(
                (0.0..TAU).contains(&angle),
                "{current} -> {target}: {angle}"
            );
        }
    }

    /// A match of two robots that never set `aim`, both starting at `angle`.
    fn idle_match(angle: f64) -> Match {
        let script = || {
            Script::from_source("idle.lua", "function update() return {} end", 0, 1)
                .expect("script loads")
        };
        let start = |x| crate::arena::RobotStart { x, y: 300.0, angle };
        let arena = Arena {
            packs: Vec::new(),
            obstacles: Vec::new(),
            robots: vec![start(100.0), start(500.0)],
        };
        Match::new(vec![script(), script()], arena)
    }

    #[test]
    fn fr_50_turret_starts_at_the_start_angle() {
        let game = idle_match(PI / 2.0);
        for robot in game.robots() {
            assert_eq!(robot.turret, robot.angle);
            assert_eq!(robot.turret, PI / 2.0);
        }
    }

    #[test]
    fn fr_51_turret_without_aim_stays_straight_ahead() {
        let mut game = idle_match(PI / 2.0);
        assert_eq!(game.step(), Vec::<String>::new());
        assert_eq!(game.robots()[0].turret, PI / 2.0);
    }

    /// The match of game-window AC-28: robot 1 at (100, 300) with `angle`,
    /// controlled by `source`, and robot 2 at (500, 300) with angle 0, which
    /// always returns throttle 0 and `boost = true`.
    fn effects_match(source: &str, angle: f64, obstacles: Vec<Obstacle>) -> Match {
        let script = |name, source, id| Script::from_source(name, source, 0, id).expect("loads");
        let start = |x, angle| crate::arena::RobotStart { x, y: 300.0, angle };
        let arena = Arena {
            packs: Vec::new(),
            obstacles,
            robots: vec![start(100.0, angle), start(500.0, 0.0)],
        };
        let still = "function update() return { throttle = 0, boost = true } end";
        Match::new(
            vec![script("one.lua", source, 1), script("two.lua", still, 2)],
            arena,
        )
    }

    /// Robot 1 fires its cannon only in frame 0.
    const ONE_SHOT: &str = "function update(input) return { cannon = input.frame == 0 } end";

    /// Simulates frames until frame `index` is done.
    fn run_through(game: &mut Match, index: u32) {
        while game.frames() <= index {
            game.step();
        }
    }

    #[test]
    fn game_window_ac_28_shot_is_reported_only_in_its_frame() {
        let mut game = effects_match(ONE_SHOT, 0.0, Vec::new());
        game.step();
        let shot = Shot {
            robot: 1,
            kind: BulletKind::Cannon,
        };
        assert_eq!(game.events().shots, vec![shot]);
        assert_eq!(game.events().impacts, Vec::new());
        game.step();
        assert_eq!(game.events().shots, Vec::new());
        assert_eq!(game.events().impacts, Vec::new());
    }

    #[test]
    fn game_window_ac_28_impact_on_a_robot_is_reported_in_frame_18() {
        let mut game = effects_match(ONE_SHOT, 0.0, Vec::new());
        run_through(&mut game, 17);
        assert_eq!(game.events().impacts, Vec::new());
        game.step();
        let impacts = &game.events().impacts;
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].kind, BulletKind::Cannon);
        assert!((impacts[0].x - 476.0).abs() < 1e-6, "x = {}", impacts[0].x);
        assert!((impacts[0].y - 300.0).abs() < 1e-6, "y = {}", impacts[0].y);
        assert_eq!(game.events().shots, Vec::new());
        game.step();
        assert_eq!(game.events().impacts, Vec::new());
    }

    #[test]
    fn game_window_ac_28_boosting_robot_that_stands_still_is_not_reported() {
        let mut game = effects_match(ONE_SHOT, 0.0, Vec::new());
        for _ in 0..19 {
            game.step();
            assert_eq!(game.events().boosted, Vec::<u32>::new());
        }
    }

    #[test]
    fn game_window_ac_28_robot_moving_with_boost_is_reported() {
        let source = "function update() return { throttle = 100, boost = true } end";
        let mut game = effects_match(source, 0.0, Vec::new());
        game.step();
        assert_eq!(game.events().boosted, vec![1]);
    }

    #[test]
    fn game_window_fr_38_robot_moving_without_boost_is_not_reported() {
        let source = "function update() return { throttle = 100 } end";
        let mut game = effects_match(source, 0.0, Vec::new());
        game.step();
        assert_eq!(game.events().boosted, Vec::<u32>::new());
    }

    #[test]
    fn game_window_fr_38_impact_on_an_obstacle_is_reported() {
        let wall = Obstacle {
            x: 310.0,
            y: 250.0,
            width: 40.0,
            height: 100.0,
        };
        let mut game = effects_match(ONE_SHOT, 0.0, vec![wall]);
        // The shell flies 20 per frame from x = 100: it crosses x = 310 in frame 10.
        run_through(&mut game, 9);
        assert_eq!(game.events().impacts, Vec::new());
        game.step();
        let impacts = &game.events().impacts;
        assert_eq!(impacts.len(), 1);
        assert_eq!(impacts[0].kind, BulletKind::Cannon);
        assert!((impacts[0].x - 310.0).abs() < 1e-6, "x = {}", impacts[0].x);
        assert!((impacts[0].y - 300.0).abs() < 1e-6, "y = {}", impacts[0].y);
    }

    #[test]
    fn game_window_fr_38_bullet_leaving_the_field_gives_no_impact() {
        // Robot 1 faces left: its shell leaves the field at x = 0 in frame 5.
        let mut game = effects_match(ONE_SHOT, PI, Vec::new());
        for _ in 0..8 {
            game.step();
            assert_eq!(game.events().impacts, Vec::new());
        }
        assert!(game.bullets().is_empty());
    }

    #[test]
    fn ac_99_blast_damages_robots_within_60() {
        let mut robots = [
            robot_at(1, 60.0, 0.0),
            robot_at(2, 0.0, -60.0),
            robot_at(3, 0.0, 0.0),
            robot_at(4, 60.01, 0.0),
            robot_at(5, 10.0, 0.0),
        ];
        robots[4].destroyed_at = Some(3);
        assert_eq!(blast_damage(0.0, 0.0, &robots), [10, 10, 10, 0, 0]);
    }

    #[test]
    fn fr_65_blast_measures_from_the_explosion_point() {
        // (336, 248) is exactly 60 from (300, 200); (337, 248) is farther.
        let robots = [robot_at(1, 336.0, 248.0), robot_at(2, 337.0, 248.0)];
        assert_eq!(blast_damage(300.0, 200.0, &robots), [10, 0]);
    }

    #[test]
    fn fr_65_blast_without_robots_gives_no_damage() {
        assert_eq!(blast_damage(0.0, 0.0, &[]), Vec::<i32>::new());
    }

    #[test]
    fn fr_68_blast_ignores_a_shield() {
        let mut robots = [robot_at(1, 30.0, 0.0)];
        robots[0].shield = true;
        assert_eq!(blast_damage(0.0, 0.0, &robots), [10]);
    }

    /// A bullet of robot `owner` that has not moved yet.
    fn bullet(kind: BulletKind, owner: u32, (x, y): (f64, f64), (vx, vy): (f64, f64)) -> Bullet {
        Bullet {
            x,
            y,
            vx,
            vy,
            kind,
            owner,
            age: 0,
        }
    }

    /// The impacts of the last frame as (x, y, kind, explosion), rounded to
    /// 6 decimals.
    fn impacts(game: &Match) -> Vec<(f64, f64, BulletKind, bool)> {
        let round = |v: f64| (v * 1e6).round() / 1e6;
        let impacts = game.events().impacts.iter();
        impacts
            .map(|i| (round(i.x), round(i.y), i.kind, i.explosion))
            .collect()
    }

    /// The HP of robot 1 and robot 2.
    fn hp(game: &Match) -> (i32, i32) {
        (game.robots()[0].hp, game.robots()[1].hp)
    }

    use BulletKind::{Cannon, MachineGun, Missile};

    #[test]
    fn fr_60_missile_explodes_after_its_60th_frame_where_it_is() {
        // Too far from robot 2 at (500, 300) to turn: it flies straight on.
        let mut game = idle_match(0.0);
        let mut missile = bullet(Missile, 1, (980.0, 50.0), (-240.0, 0.0));
        missile.age = 58;
        game.bullets.push(missile);
        game.step();
        assert_eq!(game.bullets().len(), 1);
        assert_eq!(impacts(&game), []);
        game.step();
        assert!(game.bullets().is_empty());
        assert_eq!(impacts(&game), [(956.0, 50.0, Missile, true)]);
        assert_eq!(hp(&game), (100, 100));
    }

    #[test]
    fn fr_60_shell_does_not_explode_after_60_frames() {
        let mut game = idle_match(0.0);
        let mut shell = bullet(Cannon, 1, (980.0, 50.0), (-10.0, 0.0));
        shell.age = 59;
        game.bullets.push(shell);
        game.step();
        assert_eq!(game.bullets().len(), 1);
        assert_eq!(impacts(&game), []);
    }

    #[test]
    fn fr_65_timed_out_missile_damages_its_owner() {
        // No target in sight; it ends at (112, 250), 51.4 from robot 1.
        let mut game = idle_match(0.0);
        let mut missile = bullet(Missile, 1, (100.0, 250.0), (240.0, 0.0));
        missile.age = 59;
        game.bullets.push(missile);
        game.step();
        assert_eq!(hp(&game), (90, 100));
        assert_eq!(impacts(&game), [(112.0, 250.0, Missile, true)]);
    }

    #[test]
    fn fr_65_missile_that_hits_a_robot_does_not_explode() {
        let mut game = idle_match(0.0);
        game.bullets
            .push(bullet(Missile, 1, (470.0, 300.0), (240.0, 0.0)));
        game.step();
        // 25 of the hit, no 10 of a blast.
        assert_eq!(hp(&game), (100, 75));
        assert_eq!(impacts(&game), [(476.0, 300.0, Missile, false)]);
    }

    #[test]
    fn fr_65_missile_that_leaves_the_field_does_not_explode() {
        // It leaves at the left edge in its third frame, about 56 from
        // robot 1, toward which it turns on the way.
        let mut game = idle_match(0.0);
        (game.robots[0].x, game.robots[0].y) = (40.0, 140.0);
        game.bullets
            .push(bullet(Missile, 2, (30.0, 100.0), (-240.0, 0.0)));
        for _ in 0..5 {
            game.step();
            assert_eq!(impacts(&game), []);
        }
        assert!(game.bullets().is_empty());
        assert_eq!(hp(&game), (100, 100));
    }

    #[test]
    fn fr_66_machine_gun_bullet_shoots_down_a_missile() {
        let mut game = idle_match(0.0);
        // The bullet moves first: from x = 330 toward the missile at x = 300.
        game.bullets
            .push(bullet(MachineGun, 2, (330.0, 100.0), (-600.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 1, (300.0, 100.0), (240.0, 0.0)));
        game.step();
        assert!(game.bullets().is_empty(), "{:?}", game.bullets());
        // The missile explodes at its own position, not where the bullet stopped.
        assert_eq!(impacts(&game), [(300.0, 100.0, Missile, true)]);
        assert_eq!(hp(&game), (100, 100));
    }

    #[test]
    fn fr_66_missile_that_already_moved_is_shot_down_where_it_is_now() {
        let mut game = idle_match(0.0);
        // The missile moves first, straight on (no robot within 400).
        game.robots[1].x = 900.0;
        game.bullets
            .push(bullet(Missile, 1, (300.0, 100.0), (240.0, 0.0)));
        game.bullets
            .push(bullet(Cannon, 2, (335.0, 100.0), (-400.0, 0.0)));
        game.step();
        assert!(game.bullets().is_empty(), "{:?}", game.bullets());
        assert_eq!(impacts(&game), [(312.0, 100.0, Missile, true)]);
    }

    #[test]
    fn fr_66_bullet_misses_a_missile_more_than_8_away() {
        let mut game = idle_match(0.0);
        game.robots[1].x = 900.0;
        game.bullets
            .push(bullet(MachineGun, 2, (330.0, 108.5), (-600.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 1, (300.0, 100.0), (240.0, 0.0)));
        game.step();
        assert_eq!(game.bullets().len(), 2);
        assert_eq!(impacts(&game), []);
    }

    #[test]
    fn fr_66_shot_down_missile_damages_robots_within_60() {
        let mut game = idle_match(0.0);
        // The missile of robot 2 is 50 from robot 1 at (100, 300), outside
        // its circle; the shell of robot 1 starts inside the missile's circle.
        game.bullets
            .push(bullet(Cannon, 1, (145.0, 300.0), (400.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 2, (150.0, 300.0), (-240.0, 0.0)));
        game.step();
        assert!(game.bullets().is_empty(), "{:?}", game.bullets());
        assert_eq!(impacts(&game), [(150.0, 300.0, Missile, true)]);
        assert_eq!(hp(&game), (90, 100));
    }

    #[test]
    fn fr_66_missile_that_stops_on_a_missile_explodes_too() {
        let mut game = idle_match(0.0);
        // Both fly along y = 100; the first stops 8 before the second.
        game.bullets
            .push(bullet(Missile, 1, (292.0, 100.0), (240.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 2, (308.0, 100.0), (-240.0, 0.0)));
        game.robots[0].x = 900.0;
        game.robots[0].y = 550.0;
        game.robots[1].x = 900.0;
        game.robots[1].y = 500.0;
        game.step();
        assert!(game.bullets().is_empty(), "{:?}", game.bullets());
        let mut found = impacts(&game);
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(
            found,
            [(300.0, 100.0, Missile, true), (308.0, 100.0, Missile, true)]
        );
    }

    #[test]
    fn fr_66_robot_as_near_as_a_missile_counts() {
        let mut game = idle_match(0.0);
        // From x = 460 the shell meets the circle of robot 2 (center 500,
        // radius 24) and of its missile (center 484, radius 8) at x = 476.
        let (start, end) = ((460.0, 300.0), (480.0, 300.0));
        assert_eq!(
            segment_circle_hit(start, end, (500.0, 300.0), ROBOT_RADIUS),
            segment_circle_hit(start, end, (484.0, 300.0), 8.0)
        );
        game.bullets.push(bullet(Cannon, 1, start, (400.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 2, (484.0, 300.0), (-240.0, 0.0)));
        game.step();
        // The shell hits the robot; the missile flies on and does not explode.
        assert_eq!(hp(&game), (100, 80));
        assert_eq!(impacts(&game), [(476.0, 300.0, Cannon, false)]);
        assert_eq!(game.bullets().len(), 1);
        assert_eq!(game.bullets()[0].kind, Missile);
    }

    #[test]
    fn fr_67_own_bullets_pass_through_own_missile() {
        let mut game = idle_match(0.0);
        game.bullets
            .push(bullet(MachineGun, 1, (290.0, 100.0), (600.0, 0.0)));
        game.bullets
            .push(bullet(Cannon, 1, (295.0, 100.0), (400.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 1, (296.0, 100.0), (240.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 1, (300.0, 100.0), (240.0, 0.0)));
        game.step();
        assert_eq!(game.bullets().len(), 4);
        assert_eq!(impacts(&game), []);
    }

    #[test]
    fn fr_68_explosion_does_not_make_a_missile_nearby_explode() {
        let mut game = idle_match(0.0);
        let mut old = bullet(Missile, 1, (300.0, 100.0), (240.0, 0.0));
        old.age = 59;
        game.bullets.push(old);
        game.bullets
            .push(bullet(Missile, 1, (310.0, 100.0), (240.0, 0.0)));
        game.bullets
            .push(bullet(Missile, 2, (300.0, 130.0), (0.0, 240.0)));
        game.step();
        assert_eq!(game.bullets().len(), 2, "{:?}", game.bullets());
        assert_eq!(game.events().impacts.len(), 1);
        assert!(game.events().impacts[0].explosion);
    }

    /// The match of game-window AC-48: robot 1 at (100, 300) fires a missile
    /// only in frame 0, robot 2 at (250, 300) does nothing, and an obstacle
    /// stands between them.
    fn obstacle_blast_match() -> Match {
        let script = |name, source, id| Script::from_source(name, source, 0, id).expect("loads");
        let start = |x| crate::arena::RobotStart {
            x,
            y: 300.0,
            angle: 0.0,
        };
        let wall = Obstacle {
            x: 200.0,
            y: 250.0,
            width: 20.0,
            height: 100.0,
        };
        let arena = Arena {
            packs: Vec::new(),
            obstacles: vec![wall],
            robots: vec![start(100.0), start(250.0)],
        };
        let fire = "function update(input) return { missile = input.frame == 0 } end";
        let idle = "function update() return {} end";
        Match::new(
            vec![script("one.lua", fire, 1), script("two.lua", idle, 2)],
            arena,
        )
    }

    #[test]
    fn game_window_ac_48_missile_on_an_obstacle_is_reported_as_one_explosion() {
        let mut game = obstacle_blast_match();
        run_through(&mut game, 7);
        assert_eq!(impacts(&game), []);
        game.step();
        assert_eq!(impacts(&game), [(200.0, 300.0, Missile, true)]);
        // Battle FR-65: robot 2 is 50 from the explosion, robot 1 is 100.
        assert_eq!(hp(&game), (100, 90));
    }

    #[test]
    fn game_window_fr_38_shell_on_an_obstacle_is_not_an_explosion() {
        let wall = Obstacle {
            x: 310.0,
            y: 250.0,
            width: 40.0,
            height: 100.0,
        };
        let mut game = effects_match(ONE_SHOT, 0.0, vec![wall]);
        run_through(&mut game, 10);
        assert_eq!(impacts(&game), [(310.0, 300.0, Cannon, false)]);
    }

    /// The match of game-window AC-41: robot 1 at (100, 300), controlled by
    /// `source`, and robot 2 at (500, 300), which does nothing; both with
    /// angle 0, no obstacles.
    fn strike_match(source: &str) -> Match {
        let script = |name, source, id| Script::from_source(name, source, 0, id).expect("loads");
        let start = |x| crate::arena::RobotStart {
            x,
            y: 300.0,
            angle: 0.0,
        };
        let arena = Arena {
            packs: Vec::new(),
            obstacles: Vec::new(),
            robots: vec![start(100.0), start(500.0)],
        };
        let idle = "function update() return {} end";
        Match::new(
            vec![script("one.lua", source, 1), script("two.lua", idle, 2)],
            arena,
        )
    }

    /// Robot 1 asks for a strike in every frame.
    const ALWAYS_MELEE: &str = "function update() return { melee = true } end";

    #[test]
    fn game_window_ac_41_strike_is_reported_in_frame_0_and_not_in_frame_1() {
        let mut game = strike_match(ALWAYS_MELEE);
        game.step();
        assert_eq!(game.events().strikes, vec![1]);
        game.step();
        assert_eq!(game.events().strikes, Vec::<u32>::new());
    }

    #[test]
    fn game_window_ac_41_next_strike_is_reported_in_frame_40() {
        let mut game = strike_match(ALWAYS_MELEE);
        game.step();
        // Frames 1 to 39: the strike is not ready (FR-63).
        for _ in 1..40 {
            game.step();
            assert_eq!(game.events().strikes, Vec::<u32>::new());
        }
        game.step();
        assert_eq!(game.frames(), 41);
        assert_eq!(game.events().strikes, vec![1]);
    }

    #[test]
    fn game_window_fr_38_robot_that_does_not_strike_is_not_reported() {
        let mut game = strike_match("function update() return {} end");
        game.step();
        assert_eq!(game.events().strikes, Vec::<u32>::new());
    }

    #[test]
    fn game_window_fr_38_strike_request_behind_a_shield_is_not_reported() {
        // Battle FR-54: a robot whose shield is up does not strike.
        let mut game = strike_match("function update() return { melee = true, shield = true } end");
        game.step();
        assert_eq!(game.events().strikes, Vec::<u32>::new());
    }

    /// A shield with the given reserves that is not reloading.
    fn shield(time: f64, strength: f64) -> Shield {
        Shield {
            time,
            strength,
            ready_at: 0,
        }
    }

    /// A full shield whose strength a 40-damage hit used up in frame 7, after
    /// the end of that frame: it reloads until frame 207 (FR-71).
    fn broken_shield() -> Shield {
        let mut shield = Shield::new();
        assert!(shield.absorb(40));
        shield.end_frame(7, true);
        shield
    }

    #[test]
    fn fr_69_new_shield_is_full_and_available() {
        let shield = Shield::new();
        assert_eq!((shield.time, shield.strength), (100.0, 40.0));
        assert!(shield.available(0));
        assert_eq!(shield.wait(0), 0);
    }

    #[test]
    fn fr_69_frame_with_the_shield_up_takes_1_from_the_time_reserve() {
        let mut shield = Shield::new();
        shield.end_frame(0, true);
        assert_eq!(shield, self::shield(99.0, 40.0));
        assert!(shield.available(1));
    }

    #[test]
    fn fr_69_stopped_hit_takes_its_damage_from_the_strength() {
        let mut shield = Shield::new();
        assert!(shield.absorb(20));
        assert_eq!((shield.time, shield.strength), (100.0, 20.0));
        assert!(shield.absorb(2));
        assert_eq!(shield.strength, 18.0);
    }

    #[test]
    fn fr_69_hit_that_uses_up_the_strength_is_stopped_and_a_later_one_is_not() {
        let mut shield = shield(100.0, 20.0);
        // 25 damage against 20 strength: stopped in full, strength 0, not −5.
        assert!(shield.absorb(25));
        assert_eq!(shield.strength, 0.0);
        // A later hit in the same frame.
        assert!(!shield.absorb(2));
        assert_eq!(shield.strength, 0.0);
    }

    #[test]
    fn fr_69_hit_with_exactly_the_strength_left_is_stopped() {
        let mut shield = Shield::new();
        assert!(shield.absorb(40));
        assert_eq!(shield.strength, 0.0);
        assert!(!shield.absorb(20));
    }

    #[test]
    fn fr_70_frame_with_the_shield_down_recovers_time_and_strength() {
        let mut shield = shield(50.0, 20.0);
        shield.end_frame(3, false);
        assert_eq!(shield.time, 50.5);
        assert!((shield.strength - 20.2).abs() < 1e-9, "{shield:?}");
        assert!(shield.available(4));
    }

    #[test]
    fn fr_70_time_and_strength_are_capped() {
        let mut shield = shield(99.8, 39.9);
        shield.end_frame(0, false);
        assert_eq!(shield, Shield::new());
        shield.end_frame(1, false);
        assert_eq!(shield, Shield::new());
    }

    #[test]
    fn fr_70_shield_that_is_up_does_not_recover_strength() {
        let mut shield = shield(100.0, 20.0);
        shield.end_frame(0, true);
        assert_eq!((shield.time, shield.strength), (99.0, 20.0));
    }

    #[test]
    fn fr_71_shield_reloads_when_the_time_reserve_is_used_up() {
        let mut shield = Shield::new();
        for frame in 0..100 {
            assert!(shield.available(frame), "frame {frame}");
            shield.end_frame(frame, true);
        }
        // f = 99: not available in frames 100 to 298, available in frame 299.
        assert_eq!((shield.time, shield.strength), (0.0, 40.0));
        assert_eq!(shield.ready_at, 299);
        assert!(!shield.available(100) && !shield.available(298));
        assert!(shield.available(299));
        assert_eq!(
            (shield.wait(100), shield.wait(298), shield.wait(299)),
            (199, 1, 0)
        );
    }

    #[test]
    fn fr_71_shield_reloads_when_the_strength_is_used_up() {
        let shield = broken_shield();
        // The frame of the hit still counts as a frame with the shield up.
        assert_eq!((shield.time, shield.strength), (99.0, 0.0));
        assert_eq!(shield.ready_at, 207);
        assert!(!shield.available(8) && !shield.available(206));
        assert!(shield.available(207));
        assert_eq!((shield.wait(8), shield.wait(207)), (199, 0));
    }

    #[test]
    fn fr_71_reserves_do_not_change_during_the_reload() {
        let mut shield = broken_shield();
        for frame in 8..206 {
            shield.end_frame(frame, false);
            assert_eq!((shield.time, shield.strength), (99.0, 0.0), "{frame}");
            assert_eq!(shield.ready_at, 207, "frame {frame}");
        }
    }

    #[test]
    fn fr_71_shield_is_full_when_the_reload_ends() {
        let mut shield = broken_shield();
        for frame in 8..207 {
            shield.end_frame(frame, false);
        }
        assert_eq!((shield.time, shield.strength), (100.0, 40.0));
        assert!(shield.available(207));
        // Frame 207 is an ordinary frame again.
        shield.end_frame(207, true);
        assert_eq!((shield.time, shield.strength), (99.0, 40.0));
        assert!(shield.available(208));
    }

    /// Robot 1 asks for the shield, the cannon and boost in every frame.
    const SHIELD_AND_ATTACK: &str = "function update() return { shield = true, cannon = true, boost = true, throttle = 10 } end";

    #[test]
    fn fr_54_fr_55_available_shield_stops_fire_and_boost() {
        let mut game = strike_match(SHIELD_AND_ATTACK);
        for frame in 0..100 {
            game.step();
            assert!(game.robots()[0].shield, "frame {frame}");
            assert_eq!(game.events().shots.len(), 0, "frame {frame}");
            assert_eq!(game.events().boosted, Vec::<u32>::new(), "frame {frame}");
        }
        assert_eq!(game.robots()[0].shield_state.time, 0.0);
    }

    #[test]
    fn fr_53_request_during_the_reload_leaves_the_robot_free_to_fire_and_boost() {
        let mut game = strike_match(SHIELD_AND_ATTACK);
        run_through(&mut game, 99);
        // Frame 100: the shield reloads (FR-71), so the request does nothing.
        game.step();
        let robot = &game.robots()[0];
        assert!(!robot.shield);
        assert_eq!(game.events().shots.len(), 1);
        assert_eq!(game.events().boosted, vec![1]);
        assert_eq!(robot.boost_left, 99.0);
        assert_eq!(robot.cannon.ammo, 4);
    }

    #[test]
    fn fr_71_shield_goes_up_again_200_frames_after_it_ran_out() {
        let mut game = strike_match("function update() return { shield = true } end");
        // The time reserve is 0 after frame 99: down in frames 100 to 298.
        for frame in 0..299 {
            game.step();
            assert_eq!(game.robots()[0].shield, frame < 100, "frame {frame}");
        }
        game.step();
        let robot = &game.robots()[0];
        assert!(robot.shield, "frame 299");
        assert_eq!(
            (robot.shield_state.time, robot.shield_state.strength),
            (99.0, 40.0)
        );
    }

    #[test]
    fn fr_71_robot_that_does_not_ask_for_the_shield_keeps_it_full() {
        let mut game = strike_match("function update() return {} end");
        run_through(&mut game, 10);
        assert_eq!(game.robots()[0].shield_state, Shield::new());
        assert_eq!(game.robots()[1].shield_state, Shield::new());
    }

    #[test]
    fn ac_110_pack_goes_to_the_lowest_id_within_36() {
        let robots = [
            robot_at(1, 100.0, 300.0),
            robot_at(2, 236.0, 300.0),
            robot_at(3, 200.0, 300.0),
        ];
        let taker = pack_taker(200.0, 300.0, &robots);
        assert_eq!(taker.map(|i| robots[i].id), Some(2));
    }

    #[test]
    fn ac_110_robot_farther_than_36_does_not_pick_up() {
        assert_eq!(
            pack_taker(200.0, 300.0, &[robot_at(1, 236.01, 300.0)]),
            None
        );
    }

    #[test]
    fn ac_110_destroyed_robot_does_not_pick_up() {
        let mut wreck = robot_at(1, 200.0, 300.0);
        wreck.destroyed_at = Some(5);
        assert_eq!(pack_taker(200.0, 300.0, &[wreck]), None);
    }

    #[test]
    fn fr_75_pack_without_robots_is_not_picked_up() {
        assert_eq!(pack_taker(200.0, 300.0, &[]), None);
    }

    #[test]
    fn fr_75_reach_is_measured_in_every_direction() {
        // Exactly 36 above the pack, and just out of reach on the diagonal.
        assert_eq!(
            pack_taker(200.0, 300.0, &[robot_at(1, 200.0, 264.0)]),
            Some(0)
        );
        assert_eq!(pack_taker(200.0, 300.0, &[robot_at(1, 226.0, 326.0)]), None);
    }

    #[test]
    fn ac_110_pack_heals_30_up_to_100() {
        assert_eq!(healed(80), 100);
        assert_eq!(healed(60), 90);
    }

    #[test]
    fn fr_75_heal_edges() {
        assert_eq!(healed(70), 100);
        assert_eq!(healed(100), 100);
        assert_eq!(healed(1), 31);
    }

    /// [`idle_match`] with angle 0 whose arena has the pack positions `spots`.
    fn pack_match(spots: &[(f64, f64)]) -> Match {
        let script = |id| {
            Script::from_source("idle.lua", "function update() return {} end", 0, id)
                .expect("script loads")
        };
        let start = |x| crate::arena::RobotStart {
            x,
            y: 300.0,
            angle: 0.0,
        };
        let arena = Arena {
            obstacles: Vec::new(),
            robots: vec![start(100.0), start(500.0)],
            packs: spots.iter().map(|&(x, y)| Pack { x, y }).collect(),
        };
        Match::new(vec![script(1), script(2)], arena)
    }

    /// Simulates frame `frame` as the next one, skipping the frames before it
    /// (nothing changes in them while both robots idle).
    fn step_frame(game: &mut Match, frame: u32) {
        game.frames = frame;
        game.step();
    }

    /// The positions of the packs on the field.
    fn pack_spots(game: &Match) -> Vec<(f64, f64)> {
        game.packs().iter().map(|p| (p.x, p.y)).collect()
    }

    /// Four positions out of reach of both robots.
    const SPOTS: [(f64, f64); 4] = [
        (300.0, 100.0),
        (300.0, 200.0),
        (300.0, 400.0),
        (300.0, 500.0),
    ];

    #[test]
    fn fr_72_no_pack_in_frame_0_and_the_first_in_frame_200() {
        let mut game = pack_match(&SPOTS);
        assert_eq!(pack_spots(&game), []);
        run_through(&mut game, 199);
        assert_eq!(pack_spots(&game), []);
        game.step();
        assert_eq!(pack_spots(&game), [SPOTS[0]]);
        // Frame 201 is not a multiple of 200.
        game.step();
        assert_eq!(pack_spots(&game), [SPOTS[0]]);
    }

    #[test]
    fn fr_72_fourth_pack_waits_while_three_lie_and_uses_up_no_line() {
        let mut game = pack_match(&SPOTS);
        for frame in [200, 400, 600] {
            step_frame(&mut game, frame);
        }
        assert_eq!(pack_spots(&game), SPOTS[..3]);
        step_frame(&mut game, 800);
        assert_eq!(pack_spots(&game), SPOTS[..3]);
        // One pack is gone: the next one takes the line frame 800 left unused.
        game.packs.remove(0);
        step_frame(&mut game, 1000);
        assert_eq!(pack_spots(&game), SPOTS[1..]);
    }

    #[test]
    fn fr_74_first_line_is_used_again_after_the_last() {
        let spots = [(300.0, 100.0), (300.0, 200.0)];
        let mut game = pack_match(&spots);
        for frame in [200, 400, 600] {
            step_frame(&mut game, frame);
        }
        assert_eq!(pack_spots(&game), [spots[0], spots[1], spots[0]]);
    }

    #[test]
    fn fr_74_arena_without_pack_positions_gives_no_packs() {
        let mut game = pack_match(&[]);
        step_frame(&mut game, 200);
        assert_eq!(pack_spots(&game), []);
        assert_eq!(hp(&game), (100, 100));
    }

    #[test]
    fn fr_75_pack_on_a_robot_is_picked_up_in_the_frame_it_appears() {
        let mut game = pack_match(&[(100.0, 300.0)]);
        game.robots[0].hp = 50;
        step_frame(&mut game, 200);
        assert_eq!(pack_spots(&game), []);
        assert_eq!(hp(&game), (80, 100));
    }

    #[test]
    fn fr_75_robot_with_100_hp_picks_a_pack_up_too() {
        let mut game = pack_match(&[(500.0, 300.0)]);
        step_frame(&mut game, 200);
        assert_eq!(pack_spots(&game), []);
        assert_eq!(hp(&game), (100, 100));
    }

    #[test]
    fn fr_75_heal_comes_before_the_damage_of_the_frame() {
        // The shell of robot 2 reaches robot 1 in this frame: 90 + 30 is
        // capped at 100 first, then the 20 damage is taken off.
        let mut game = pack_match(&[(100.0, 300.0)]);
        game.robots[0].hp = 90;
        game.bullets
            .push(bullet(Cannon, 2, (140.0, 300.0), (-400.0, 0.0)));
        step_frame(&mut game, 200);
        assert_eq!(pack_spots(&game), []);
        assert_eq!(hp(&game), (80, 100));
    }

    #[test]
    fn fr_75_heal_saves_a_robot_from_the_damage_of_the_frame() {
        let mut game = pack_match(&[(100.0, 300.0)]);
        game.robots[0].hp = 10;
        game.bullets
            .push(bullet(Cannon, 2, (140.0, 300.0), (-400.0, 0.0)));
        step_frame(&mut game, 200);
        assert_eq!(hp(&game), (20, 100));
        assert!(game.robots()[0].is_alive());
    }

    #[test]
    fn fr_75_one_robot_picks_up_every_pack_in_reach() {
        let mut game = pack_match(&[(900.0, 900.0)]);
        game.robots[0].hp = 30;
        game.packs.push(Pack { x: 110.0, y: 300.0 });
        game.packs.push(Pack { x: 100.0, y: 330.0 });
        game.step();
        assert_eq!(pack_spots(&game), []);
        assert_eq!(hp(&game), (90, 100));
    }

    #[test]
    fn fr_76_pack_out_of_reach_stays_and_stops_no_bullet() {
        // The shell flies over the pack at (300, 300) and goes on.
        let mut game = pack_match(&[(900.0, 900.0)]);
        game.packs.push(Pack { x: 300.0, y: 300.0 });
        game.bullets
            .push(bullet(Cannon, 1, (290.0, 300.0), (400.0, 0.0)));
        game.step();
        assert_eq!(pack_spots(&game), [(300.0, 300.0)]);
        assert_eq!(game.bullets().len(), 1);
        assert_eq!(game.bullets()[0].x, 310.0);
        assert_eq!(impacts(&game), []);
    }

    #[test]
    fn game_window_fr_38_no_events_before_the_first_frame() {
        let game = effects_match(ONE_SHOT, 0.0, Vec::new());
        assert_eq!(*game.events(), Events::default());
    }
}
