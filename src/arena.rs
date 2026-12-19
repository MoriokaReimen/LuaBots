//! The arena: obstacles, robot start positions, seeded generation (FR-14 to
//! FR-18) and the geometry helpers the engine needs (FR-11).

/// Width of the field (FR-10).
pub const FIELD_WIDTH: f64 = 1920.0;
/// Height of the field (FR-10).
pub const FIELD_HEIGHT: f64 = 1440.0;
/// Radius of a robot (FR-11).
pub const ROBOT_RADIUS: f64 = 24.0;

/// An axis-aligned rectangle given by its top-left corner, width and height.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Obstacle {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Extent along x.
    pub width: f64,
    /// Extent along y.
    pub height: f64,
}

/// Start position and angle (radians) of one robot.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RobotStart {
    /// Center x.
    pub x: f64,
    /// Center y.
    pub y: f64,
    /// Start angle in radians.
    pub angle: f64,
}

/// Position of one health pack (FR-73, FR-74).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pack {
    /// Position x.
    pub x: f64,
    /// Position y.
    pub y: f64,
}

/// Obstacles, robot starts and health pack positions of one match, each in
/// arena order.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Arena {
    /// Obstacles in arena order.
    pub obstacles: Vec<Obstacle>,
    /// Robot starts; index n holds robot n + 1.
    pub robots: Vec<RobotStart>,
    /// Positions of the health packs: the n-th pack that appears in a match
    /// uses entry n, and after the last entry the first is used again
    /// (FR-73, FR-74). Empty for a match without health packs.
    pub packs: Vec<Pack>,
}

/// Generates the arena for `seed` and `robot_count` robots (FR-14 to FR-18).
///
/// The same arguments always give the same arena.
pub fn generate(seed: u64, robot_count: usize) -> Arena {
    let mut rng = fastrand::Rng::with_seed(seed);
    loop {
        // A crowded draw can leave no room for the last robots: draw again.
        if let Some(arena) = try_generate(&mut rng, robot_count) {
            return arena;
        }
    }
}

/// Tries to place something up to this many times before the arena is redrawn.
const PLACE_ATTEMPTS: usize = 1000;
/// Smallest gap between two obstacles and between an obstacle and a field edge (FR-16).
const OBSTACLE_GAP: f64 = 48.0;
/// Smallest center distance between two generated robots (FR-17).
const ROBOT_GAP: f64 = 200.0;

/// Number of health pack positions of a generated arena (FR-73).
const PACK_POSITIONS: usize = 17;
/// Smallest distance of a generated pack position to an obstacle and to a
/// field edge (FR-73).
const PACK_GAP: f64 = 36.0;

/// One draw of a whole arena; `None` when something found no free place.
fn try_generate(rng: &mut fastrand::Rng, robot_count: usize) -> Option<Arena> {
    let mut arena = Arena::default();
    for _ in 0..rng.usize(5..=10) {
        let obstacle = (0..PLACE_ATTEMPTS)
            .map(|_| random_obstacle(rng))
            .find(|o| {
                arena
                    .obstacles
                    .iter()
                    .all(|other| rect_distance(o, other) >= OBSTACLE_GAP)
            })?;
        arena.obstacles.push(obstacle);
    }
    for _ in 0..robot_count {
        let robot = (0..PLACE_ATTEMPTS)
            .map(|_| random_robot(rng))
            .find(|r| robot_fits(r, &arena))?;
        arena.robots.push(robot);
    }
    // Drawn last, so the obstacles and robots of a seed do not depend on them.
    arena.packs = random_packs(rng, &arena.obstacles);
    Some(arena)
}

/// A random obstacle that keeps the FR-15 sizes and the FR-16 edge distance.
fn random_obstacle(rng: &mut fastrand::Rng) -> Obstacle {
    let width = rng.u32(40..=160);
    let height = rng.u32(40..=160);
    // The field size and the gap are whole numbers, so the casts are exact.
    let (gap, right, bottom) = (
        OBSTACLE_GAP as u32,
        (FIELD_WIDTH - OBSTACLE_GAP) as u32,
        (FIELD_HEIGHT - OBSTACLE_GAP) as u32,
    );
    Obstacle {
        x: f64::from(rng.u32(gap..=right - width)),
        y: f64::from(rng.u32(gap..=bottom - height)),
        width: f64::from(width),
        height: f64::from(height),
    }
}

/// A random robot start inside the field (FR-17, FR-18).
fn random_robot(rng: &mut fastrand::Rng) -> RobotStart {
    // The field size and the robot radius are whole numbers, so the casts are exact.
    let radius = ROBOT_RADIUS as u32;
    RobotStart {
        x: f64::from(rng.u32(radius..=FIELD_WIDTH as u32 - radius)),
        y: f64::from(rng.u32(radius..=FIELD_HEIGHT as u32 - radius)),
        angle: rng.f64() * std::f64::consts::TAU,
    }
}

/// The health pack positions of a generated arena, in order (FR-73).
fn random_packs(rng: &mut fastrand::Rng, obstacles: &[Obstacle]) -> Vec<Pack> {
    (0..PACK_POSITIONS)
        .map(|_| random_pack(rng, obstacles))
        .collect()
}

/// A random health pack position that keeps the FR-73 distances to the field
/// edges and to `obstacles`.
fn random_pack(rng: &mut fastrand::Rng, obstacles: &[Obstacle]) -> Pack {
    // The field size and the gap are whole numbers, so the casts are exact.
    let gap = PACK_GAP as u32;
    // Ends: at most 10 obstacles of at most 160 x 160 cannot cover the field.
    loop {
        let x = f64::from(rng.u32(gap..=FIELD_WIDTH as u32 - gap));
        let y = f64::from(rng.u32(gap..=FIELD_HEIGHT as u32 - gap));
        let clear = |o: &Obstacle| point_rect_distance(x, y, o) >= PACK_GAP;
        if obstacles.iter().all(clear) {
            return Pack { x, y };
        }
    }
}

/// Whether `robot` keeps the FR-17 distances to everything already in `arena`.
fn robot_fits(robot: &RobotStart, arena: &Arena) -> bool {
    let clear_of_obstacles = arena
        .obstacles
        .iter()
        .all(|o| point_rect_distance(robot.x, robot.y, o) >= ROBOT_RADIUS);
    let clear_of_robots = arena
        .robots
        .iter()
        .all(|r| (r.x - robot.x).hypot(r.y - robot.y) >= ROBOT_GAP);
    clear_of_obstacles && clear_of_robots
}

/// Gap between the ranges `a_min..=a_max` and `b_min..=b_max`; 0 when they touch or overlap.
fn range_gap(a_min: f64, a_max: f64, b_min: f64, b_max: f64) -> f64 {
    (b_min - a_max).max(a_min - b_max).max(0.0)
}

/// Distance from the point (`x`, `y`) to the nearest point of `rect`;
/// 0 when the point is inside or on the edge.
pub fn point_rect_distance(x: f64, y: f64, rect: &Obstacle) -> f64 {
    let dx = range_gap(x, x, rect.x, rect.x + rect.width);
    let dy = range_gap(y, y, rect.y, rect.y + rect.height);
    dx.hypot(dy)
}

/// Shortest distance between two rectangles; 0 when they touch or overlap.
pub fn rect_distance(a: &Obstacle, b: &Obstacle) -> f64 {
    let dx = range_gap(a.x, a.x + a.width, b.x, b.x + b.width);
    let dy = range_gap(a.y, a.y + a.height, b.y, b.y + b.height);
    dx.hypot(dy)
}

/// Where the segment `start`..`end` first touches the circle.
///
/// Returns the fraction of the segment (0 at `start`, 1 at `end`) of the first
/// touching point, 0 when `start` is inside the circle, or `None` when the
/// segment does not touch it. A tangent segment touches.
pub fn segment_circle_hit(
    start: (f64, f64),
    end: (f64, f64),
    center: (f64, f64),
    radius: f64,
) -> Option<f64> {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let (fx, fy) = (start.0 - center.0, start.1 - center.1);
    let c = fx * fx + fy * fy - radius * radius;
    if c <= 0.0 {
        return Some(0.0);
    }
    // Smaller root of |start + t * d - center|^2 = radius^2.
    let a = dx * dx + dy * dy;
    let b = 2.0 * (fx * dx + fy * dy);
    let discriminant = b * b - 4.0 * a * c;
    if a == 0.0 || discriminant < 0.0 {
        return None;
    }
    let t = (-b - discriminant.sqrt()) / (2.0 * a);
    (0.0..=1.0).contains(&t).then_some(t)
}

/// Where the segment `start`..`end` first touches `rect`.
///
/// Returns the fraction of the segment (0 at `start`, 1 at `end`) of the first
/// touching point, 0 when `start` is inside the rectangle, or `None` when the
/// segment does not touch it.
pub fn segment_rect_hit(start: (f64, f64), end: (f64, f64), rect: &Obstacle) -> Option<f64> {
    let (x0, x1) = slab(start.0, end.0, rect.x, rect.x + rect.width)?;
    let (y0, y1) = slab(start.1, end.1, rect.y, rect.y + rect.height)?;
    let enter = x0.max(y0);
    (enter <= x1.min(y1)).then_some(enter)
}

/// The part of the segment fractions 0..=1 in which a coordinate going from
/// `from` to `to` is inside `min..=max`, as (first, last); `None` when it never is.
fn slab(from: f64, to: f64, min: f64, max: f64) -> Option<(f64, f64)> {
    let d = to - from;
    if d == 0.0 {
        return (min..=max).contains(&from).then_some((0.0, 1.0));
    }
    let (a, b) = ((min - from) / d, (max - from) / d);
    let (enter, leave) = (a.min(b).max(0.0), a.max(b).min(1.0));
    (enter <= leave).then_some((enter, leave))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    const RECT: Obstacle = Obstacle {
        x: 280.0,
        y: 250.0,
        width: 40.0,
        height: 100.0,
    };

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn fr_10_fr_11_field_and_robot_size() {
        assert_eq!(
            (FIELD_WIDTH, FIELD_HEIGHT, ROBOT_RADIUS),
            (1920.0, 1440.0, 24.0)
        );
    }

    #[test]
    fn fr_11_point_rect_distance() {
        assert_eq!(point_rect_distance(300.0, 300.0, &RECT), 0.0); // inside
        assert_eq!(point_rect_distance(280.0, 250.0, &RECT), 0.0); // corner
        assert!(close(point_rect_distance(180.0, 300.0, &RECT), 100.0)); // left
        assert!(close(point_rect_distance(300.0, 400.0, &RECT), 50.0)); // below
        assert!(close(point_rect_distance(323.0, 246.0, &RECT), 5.0)); // 3-4-5 off a corner
    }

    #[test]
    fn fr_16_rect_distance() {
        let rect = |x, y| Obstacle {
            x,
            y,
            width: 40.0,
            height: 100.0,
        };
        assert_eq!(rect_distance(&RECT, &rect(300.0, 300.0)), 0.0); // overlap
        assert_eq!(rect_distance(&RECT, &rect(320.0, 250.0)), 0.0); // touching
        assert!(close(rect_distance(&RECT, &rect(368.0, 200.0)), 48.0)); // side by side
        assert!(close(rect_distance(&RECT, &rect(300.0, 398.0)), 48.0)); // above/below
        assert!(close(rect_distance(&RECT, &rect(350.0, 390.0)), 50.0)); // diagonal 30-40-50
        assert!(close(rect_distance(&rect(350.0, 390.0), &RECT), 50.0)); // symmetric
    }

    #[test]
    fn fr_30_segment_circle_hit() {
        let hit = |start, end| segment_circle_hit(start, end, (130.0, 300.0), 16.0);
        let t = hit((100.0, 300.0), (120.0, 300.0)).unwrap();
        assert!(close(t, 0.7), "{t}");
        assert_eq!(hit((100.0, 300.0), (110.0, 300.0)), None); // stops short
        assert_eq!(hit((100.0, 320.0), (160.0, 320.0)), None); // passes beside
        assert_eq!(hit((150.0, 300.0), (170.0, 300.0)), None); // flies away
        assert_eq!(hit((125.0, 300.0), (145.0, 300.0)), Some(0.0)); // starts inside
        assert!(hit((100.0, 284.0), (160.0, 284.0)).is_some()); // tangent touches
    }

    #[test]
    fn fr_30_segment_rect_hit() {
        let t = segment_rect_hit((260.0, 300.0), (290.0, 300.0), &RECT).unwrap();
        assert!(close(t, 20.0 / 30.0), "{t}");
        assert_eq!(
            segment_rect_hit((240.0, 300.0), (270.0, 300.0), &RECT),
            None
        );
        assert_eq!(
            segment_rect_hit((260.0, 200.0), (290.0, 200.0), &RECT),
            None
        );
        assert_eq!(
            segment_rect_hit((300.0, 300.0), (330.0, 300.0), &RECT),
            Some(0.0)
        );
        // Comes from above, moving down: first touch is the top edge.
        let t = segment_rect_hit((300.0, 240.0), (300.0, 260.0), &RECT).unwrap();
        assert!(close(t, 0.5), "{t}");
    }

    #[test]
    fn fr_14_same_seed_and_count_give_same_arena() {
        assert_eq!(generate(3, 4), generate(3, 4));
    }

    #[test]
    fn fr_14_different_seeds_give_different_obstacles() {
        assert_ne!(generate(1, 2).obstacles, generate(2, 2).obstacles);
    }

    #[test]
    fn fr_15_fr_16_generated_obstacles() {
        for seed in 0..30 {
            let arena = generate(seed, 8);
            let obstacles = &arena.obstacles;
            assert!((5..=10).contains(&obstacles.len()), "seed {seed}");
            for (i, o) in obstacles.iter().enumerate() {
                for v in [o.x, o.y, o.width, o.height] {
                    assert_eq!(v.fract(), 0.0, "seed {seed}: {o:?}");
                }
                assert!((40.0..=160.0).contains(&o.width), "seed {seed}: {o:?}");
                assert!((40.0..=160.0).contains(&o.height), "seed {seed}: {o:?}");
                assert!(o.x >= 48.0 && o.y >= 48.0, "seed {seed}: {o:?}");
                assert!(o.x + o.width <= FIELD_WIDTH - 48.0, "seed {seed}: {o:?}");
                assert!(o.y + o.height <= FIELD_HEIGHT - 48.0, "seed {seed}: {o:?}");
                for other in &obstacles[i + 1..] {
                    assert!(
                        rect_distance(o, other) >= 48.0,
                        "seed {seed}: {o:?} {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn fr_17_fr_18_generated_robots() {
        for seed in 0..30 {
            let arena = generate(seed, 8);
            assert_eq!(arena.robots.len(), 8, "seed {seed}");
            for (i, r) in arena.robots.iter().enumerate() {
                assert_eq!(r.x.fract(), 0.0, "seed {seed}: {r:?}");
                assert_eq!(r.y.fract(), 0.0, "seed {seed}: {r:?}");
                assert!((24.0..=1896.0).contains(&r.x), "seed {seed}: {r:?}");
                assert!((24.0..=1416.0).contains(&r.y), "seed {seed}: {r:?}");
                assert!((0.0..TAU).contains(&r.angle), "seed {seed}: {r:?}");
                for o in &arena.obstacles {
                    assert!(
                        point_rect_distance(r.x, r.y, o) >= 24.0,
                        "seed {seed}: {r:?} {o:?}"
                    );
                }
                for other in &arena.robots[i + 1..] {
                    assert!(
                        (r.x - other.x).hypot(r.y - other.y) >= 200.0,
                        "seed {seed}: {r:?} {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn fr_17_sixteen_robots_keep_their_distance() {
        for seed in 0..30 {
            let arena = generate(seed, 16);
            assert_eq!(arena.robots.len(), 16, "seed {seed}");
            for (i, r) in arena.robots.iter().enumerate() {
                for o in &arena.obstacles {
                    assert!(
                        point_rect_distance(r.x, r.y, o) >= 24.0,
                        "seed {seed}: {r:?} {o:?}"
                    );
                }
                for other in &arena.robots[i + 1..] {
                    assert!(
                        (r.x - other.x).hypot(r.y - other.y) >= 200.0,
                        "seed {seed}: {r:?} {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn ac_109_generated_pack_positions() {
        for seed in 1..=20 {
            let arena = generate(seed, 2);
            assert!(arena.packs.len() >= 3, "seed {seed}: {:?}", arena.packs);
            for p in &arena.packs[..3] {
                assert_eq!(p.x.fract(), 0.0, "seed {seed}: {p:?}");
                assert_eq!(p.y.fract(), 0.0, "seed {seed}: {p:?}");
                assert!((36.0..=1884.0).contains(&p.x), "seed {seed}: {p:?}");
                assert!((36.0..=1404.0).contains(&p.y), "seed {seed}: {p:?}");
                for o in &arena.obstacles {
                    assert!(
                        point_rect_distance(p.x, p.y, o) >= 36.0,
                        "seed {seed}: {p:?} {o:?}"
                    );
                }
            }
            assert_eq!(generate(seed, 2).packs, arena.packs, "seed {seed}");
        }
        assert_ne!(generate(1, 2).packs[..3], generate(2, 2).packs[..3]);
    }

    #[test]
    fn fr_73_every_generated_pack_position_keeps_the_rules() {
        // Not only the first 3: every position a match can use.
        for seed in 0..30 {
            let arena = generate(seed, 8);
            assert!(!arena.packs.is_empty(), "seed {seed}");
            for p in &arena.packs {
                assert_eq!((p.x.fract(), p.y.fract()), (0.0, 0.0), "seed {seed}");
                assert!((36.0..=1884.0).contains(&p.x), "seed {seed}: {p:?}");
                assert!((36.0..=1404.0).contains(&p.y), "seed {seed}: {p:?}");
                for o in &arena.obstacles {
                    assert!(
                        point_rect_distance(p.x, p.y, o) >= 36.0,
                        "seed {seed}: {p:?} {o:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn fr_14_robot_count_is_respected() {
        assert_eq!(generate(0, 2).robots.len(), 2);
    }
}
