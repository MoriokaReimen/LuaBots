//! The match itself: the frame loop, movement, weapons, bullets and the
//! result (FR-19 to FR-32, FR-41 to FR-43).

use std::f64::consts::{PI, TAU};

use crate::arena::{
    Arena, FIELD_HEIGHT, FIELD_WIDTH, Obstacle, ROBOT_RADIUS, point_rect_distance,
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

/// The two weapons of a robot, also the kind of a bullet (FR-25).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BulletKind {
    /// Slow, strong shots.
    Cannon,
    /// Fast, weak shots.
    MachineGun,
}

impl BulletKind {
    /// The name scripts see in `bullet.type`: `cannon` or `machine_gun`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Cannon => "cannon",
            Self::MachineGun => "machine_gun",
        }
    }

    /// Damage of one bullet.
    pub fn damage(self) -> i32 {
        match self {
            Self::Cannon => 20,
            Self::MachineGun => 2,
        }
    }

    /// Bullet speed in units per second.
    pub fn speed(self) -> f64 {
        match self {
            Self::Cannon => 400.0,
            Self::MachineGun => 600.0,
        }
    }

    /// Shots in a full magazine.
    pub fn magazine(self) -> u32 {
        match self {
            Self::Cannon => 5,
            Self::MachineGun => 40,
        }
    }

    /// Frames from the shot that empties the magazine until the weapon is
    /// ready again with a full magazine (FR-27): 300 for the cannon, 200 for
    /// the machine gun.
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

    fn weapon_mut(&mut self, kind: BulletKind) -> &mut Weapon {
        match kind {
            BulletKind::Cannon => &mut self.cannon,
            BulletKind::MachineGun => &mut self.machine_gun,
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
}

/// A shot fired in a frame (game-window FR-38).
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    /// ID of the robot that fired.
    pub robot: u32,
    /// The weapon that fired.
    pub kind: BulletKind,
}

/// The point where a bullet stopped on a robot or an obstacle in a frame
/// (FR-30, game-window FR-38).
#[derive(Debug, Clone, PartialEq)]
pub struct Impact {
    /// Position x of the point where the bullet stopped.
    pub x: f64,
    /// Position y of the point where the bullet stopped.
    pub y: f64,
    /// The weapon that fired the bullet.
    pub kind: BulletKind,
}

/// What happened in one simulated frame, for the effects of the game window
/// (game-window FR-38). It only reports; it changes nothing in the match.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Events {
    /// The shots fired in the frame, in ascending robot ID order.
    pub shots: Vec<Shot>,
    /// The bullets that stopped on a robot or an obstacle in the frame. A
    /// bullet that left the field is not listed.
    pub impacts: Vec<Impact>,
    /// IDs of the robots that moved with boost in the frame (FR-23), in
    /// ascending order. A boosting robot that did not move is not listed.
    pub boosted: Vec<u32>,
}

/// What a bullet hits in a frame.
enum Hit {
    /// The robot at this index.
    Robot(usize),
    Obstacle,
}

/// One match: create it with [`Match::new`], call [`Match::step`] until
/// [`Match::result`] is `Some`, and read the state between frames.
pub struct Match {
    obstacles: Vec<Obstacle>,
    robots: Vec<Robot>,
    scripts: Vec<Script>,
    bullets: Vec<Bullet>,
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
        let (commands, errors) = self.run_scripts();
        for (index, command) in commands.iter().enumerate() {
            if self.robots[index].is_alive() {
                self.move_robot(index, command);
            }
        }
        self.fire_weapons(&commands);
        let damage = self.move_bullets();
        self.apply_damage(&damage);
        self.frames += 1;
        self.result = self.decide();
        errors
    }

    /// A magazine is full again from the frame in which its reload ends (FR-27).
    fn refill_magazines(&mut self) {
        let frame = self.frames;
        for robot in &mut self.robots {
            for kind in [BulletKind::Cannon, BulletKind::MachineGun] {
                let weapon = robot.weapon_mut(kind);
                if weapon.ammo == 0 && frame >= weapon.ready_at {
                    weapon.ammo = kind.magazine();
                }
            }
        }
    }

    /// Step 1: one command per robot (the default for a destroyed or failing
    /// one) and the FR-36 lines of first failures.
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
                });
                let robot = robot.id;
                self.events.shots.push(Shot { robot, kind });
            }
        }
    }

    /// Step 4: moves every bullet and removes those that hit something or
    /// left the field. Returns the damage per robot index (FR-30, FR-31).
    fn move_bullets(&mut self) -> Vec<i32> {
        let mut damage = vec![0; self.robots.len()];
        for mut bullet in std::mem::take(&mut self.bullets) {
            let end = (
                bullet.x + bullet.vx * FRAME_SECONDS,
                bullet.y + bullet.vy * FRAME_SECONDS,
            );
            let hit = self.first_hit(&bullet, end).map(|(t, hit)| {
                self.events.impacts.push(Impact {
                    x: bullet.x + (end.0 - bullet.x) * t,
                    y: bullet.y + (end.1 - bullet.y) * t,
                    kind: bullet.kind,
                });
                hit
            });
            match hit {
                Some(Hit::Robot(index)) => damage[index] += bullet.kind.damage(),
                Some(Hit::Obstacle) => {}
                None if in_field(end) => {
                    (bullet.x, bullet.y) = end;
                    self.bullets.push(bullet);
                }
                None => {}
            }
        }
        damage
    }

    /// The first thing on the segment from `bullet` to `end`, with the
    /// fraction of the segment at which the bullet stops; an obstacle wins
    /// against an equally near robot (FR-30).
    fn first_hit(&self, bullet: &Bullet, end: (f64, f64)) -> Option<(f64, Hit)> {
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
    // Tolerance for rounding in the difference of two angles.
    const EPSILON: f64 = 1e-9;
    let limit = PI / 10.0;
    let diff = (target - current).rem_euclid(TAU);
    if diff <= limit + EPSILON || diff >= TAU - limit - EPSILON {
        target
    } else if diff <= PI + EPSILON {
        normalize_angle(current + limit)
    } else {
        normalize_angle(current - limit)
    }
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
    fn game_window_fr_38_no_events_before_the_first_frame() {
        let game = effects_match(ONE_SHOT, 0.0, Vec::new());
        assert_eq!(*game.events(), Events::default());
    }
}
