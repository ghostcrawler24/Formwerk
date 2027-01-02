//! Seam G (ADR 0001) for the triangles of a polygon of the floor plan (#662): they cover the
//! polygon once and nothing beside it, whatever its shape: rings with a bridge to each hole,
//! doubled points, edges on one another, arcs as chords, either direction.
//!
//! The expected area comes from the polygon and, for the outlines with holes, from the shapes it
//! was made of. That no two triangles overlap follows from points tried against the polygon by
//! the even-odd rule.

use geometry::triangulated;

type Point = [f64; 2];

/// Twice the signed area of `ring`, positive counter-clockwise, measured from its first point.
fn doubled_area(ring: &[Point]) -> f64 {
    let [x, y] = ring[0];
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|(a, b)| (a[0] - x) * (b[1] - y) - (b[0] - x) * (a[1] - y))
        .sum()
}

fn corners(ring: &[Point], triangle: &[u32]) -> [Point; 3] {
    [0, 1, 2].map(|corner| ring[triangle[corner] as usize])
}

/// Whether `point` lies inside `ring` by the even-odd rule.
fn is_inside(ring: &[Point], point: Point) -> bool {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .filter(|(a, b)| {
            (a[1] > point[1]) != (b[1] > point[1])
                && point[0] < a[0] + (point[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        })
        .count()
        % 2
        == 1
}

/// How far `point` lies from the segment `a` `b`.
fn distance(point: Point, a: Point, b: Point) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        (((point[0] - a[0]) * dx + (point[1] - a[1]) * dy) / length).clamp(0.0, 1.0)
    };
    (point[0] - a[0] - along * dx).hypot(point[1] - a[1] - along * dy)
}

/// The triangles of `ring` run counter-clockwise, have its area `area` together, and every one of
/// `tries` points in and around it lies in exactly one of them if it is inside, else in none.
#[track_caller]
fn assert_covers(ring: &[Point], area: f64, tries: usize, dice: &mut Dice, what: &str) {
    let indices = triangulated(ring);
    assert_eq!(indices.len() % 3, 0, "{what}");
    let triangles: Vec<[Point; 3]> = indices
        .chunks_exact(3)
        .map(|triangle| corners(ring, triangle))
        .collect();
    let mut sum = 0.0;
    for triangle in &triangles {
        let doubled = doubled_area(triangle);
        // The area of a sliver, e.g. between steps on one line, is lost in rounding here.
        assert!(
            doubled > -1e-12,
            "{what}: {triangle:?} is counter-clockwise"
        );
        sum += doubled / 2.0;
    }
    let scale = area.abs().max(1.0);
    assert!(
        (sum - area.abs()).abs() < 1e-9 * scale,
        "{what}: the triangles have {sum}, the polygon {area}"
    );

    let along = |axis: usize| {
        let values = ring.iter().map(|point| point[axis]);
        let low = values.clone().fold(f64::INFINITY, f64::min);
        (low, values.fold(f64::NEG_INFINITY, f64::max) - low)
    };
    let ((x, width), (y, height)) = (along(0), along(1));
    let near = 1e-7 * (width + height);
    for _ in 0..tries {
        let point = [
            x + width * (dice.unit() * 1.2 - 0.1),
            y + height * (dice.unit() * 1.2 - 0.1),
        ];
        let edges = ring.iter().zip(ring.iter().cycle().skip(1));
        if edges.clone().any(|(a, b)| distance(point, *a, *b) < near) {
            continue;
        }
        let sides = |triangle: &[Point; 3]| {
            [0, 1, 2]
                .map(|corner| doubled_area(&[triangle[corner], triangle[(corner + 1) % 3], point]))
        };
        // On the common edge of two triangles it would count in both or none.
        if triangles.iter().any(|triangle| {
            (0..3)
                .any(|corner| distance(point, triangle[corner], triangle[(corner + 1) % 3]) < near)
        }) {
            continue;
        }
        let covering = triangles
            .iter()
            .filter(|triangle| sides(triangle).iter().all(|side| *side > 0.0))
            .count();
        assert_eq!(
            covering,
            usize::from(is_inside(ring, point)),
            "{what}: {point:?}"
        );
    }
}

/// [`assert_covers`] for `ring` in both directions and from every tenth or so of its corners on.
#[track_caller]
fn assert_covers_however_it_runs(ring: &[Point], area: f64, dice: &mut Dice, what: &str) {
    let step = (ring.len() / 10).max(1);
    for start in (0..ring.len()).step_by(step) {
        let mut turned = ring.to_vec();
        turned.rotate_left(start);
        assert_covers(&turned, area, 20, dice, &format!("{what}, from {start}"));
        turned.reverse();
        assert_covers(
            &turned,
            area,
            20,
            dice,
            &format!("{what}, back from {start}"),
        );
    }
}

/// A fixed row of numbers that looks like chance (xorshift).
struct Dice(u64);

impl Dice {
    fn unit(&mut self) -> f64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 11) as f64 / (1u64 << 53) as f64
    }

    fn between(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.unit()
    }

    fn below(&mut self, count: usize) -> usize {
        ((self.unit() * count as f64) as usize).min(count - 1)
    }
}

/// `outline` with each of `holes` hung on it by a bridge straight to the left there and back, as
/// the hatch of a slab with cut-outs comes (`with_holes` in the scene). The holes come from left
/// to right and run against the outline.
fn bridged(outline: &[Point], holes: &[Vec<Point>]) -> Vec<Point> {
    let mut ring = outline.to_vec();
    for hole in holes {
        let start = (0..hole.len())
            .min_by(|&a, &b| hole[a].partial_cmp(&hole[b]).unwrap())
            .unwrap();
        let corner = hole[start];
        let (_, index, bridge) = (0..ring.len())
            .filter_map(|index| {
                let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
                if (a[1] > corner[1]) == (b[1] > corner[1]) {
                    return None;
                }
                let x = a[0] + (corner[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                (corner[0] >= x).then_some((corner[0] - x, index, [x, corner[1]]))
            })
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .expect("the hole lies in the outline");
        let mut joined = ring[..=index].to_vec();
        joined.push(bridge);
        joined.extend(hole[start..].iter().chain(&hole[..start]));
        joined.extend([corner, bridge]);
        joined.extend(&ring[index + 1..]);
        ring = joined;
    }
    ring
}

/// A circle of `count` chords, clockwise like a hole.
fn circle(centre: Point, radius: f64, count: usize) -> Vec<Point> {
    (0..count)
        .map(|index| {
            let angle = -std::f64::consts::TAU * index as f64 / count as f64;
            [
                centre[0] + radius * angle.cos(),
                centre[1] + radius * angle.sin(),
            ]
        })
        .collect()
}

/// No triangles.
const NONE: [u32; 0] = [];

#[test]
fn a_rectangle_is_two_triangles_in_either_direction() {
    let mut ring = vec![[0.0, 0.0], [4.0, 0.0], [4.0, 0.24], [0.0, 0.24]];
    let mut dice = Dice(0x51);
    assert_eq!(triangulated(&ring).len(), 6);
    assert_covers(&ring, 0.96, 200, &mut dice, "counter-clockwise");
    ring.reverse();
    assert_eq!(triangulated(&ring).len(), 6);
    assert_covers(&ring, 0.96, 200, &mut dice, "clockwise");
}

#[test]
fn what_has_no_area_has_no_triangles() {
    assert_eq!(triangulated(&[]), NONE);
    assert_eq!(triangulated(&[[1.0, 1.0]]), NONE);
    assert_eq!(triangulated(&[[0.0, 0.0], [1.0, 1.0]]), NONE);
    assert_eq!(triangulated(&[[0.0, 0.0], [1.0, 1.0], [3.0, 3.0]]), NONE);
    assert_eq!(triangulated(&[[2.0, 5.0]; 6]), NONE);
    let there_and_back = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [1.0, 0.0]];
    assert_eq!(triangulated(&there_and_back), NONE);
}

#[test]
fn points_that_are_no_numbers_give_no_triangles() {
    for bad in [f64::NAN, f64::INFINITY] {
        assert_eq!(
            triangulated(&[[0.0, 0.0], [4.0, 0.0], [bad, 3.0], [0.0, 3.0]]),
            NONE
        );
    }
}

#[test]
fn doubled_points_points_on_an_edge_and_a_spike_change_nothing() {
    let ring = [
        [0.0, 0.0],
        [0.0, 0.0],
        [2.0, 0.0],
        [4.0, 0.0],
        [6.0, 0.0],
        [4.0, 0.0],
        [4.0, 3.0],
        [4.0, 3.0],
        [4.0, 3.0],
        [0.0, 3.0],
        [0.0, 1.5],
    ];
    assert_covers_however_it_runs(&ring, 12.0, &mut Dice(0x52), "a rectangle of 4 × 3");
}

#[test]
fn holes_on_bridges_stay_open() {
    let outline = [[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]];
    let square = |x: f64, y: f64, size: f64| {
        vec![[x, y], [x, y + size], [x + size, y + size], [x + size, y]]
    };
    let mut dice = Dice(0x53);

    // The second bridge ends on the first hole, the third on the corner of the second.
    let holes = [
        square(2.0, 2.0, 2.0),
        square(6.0, 3.0, 1.0),
        square(8.0, 3.0, 1.0),
    ];
    let ring = bridged(&outline, &holes);
    assert_covers_however_it_runs(&ring, 80.0 - 6.0, &mut dice, "three holes");

    // Cut-outs that touch the outline, one another and share an edge.
    let holes = [
        square(0.0, 2.0, 2.0),
        square(2.0, 2.0, 2.0),
        square(4.0, 4.0, 1.0),
    ];
    let ring = bridged(&outline, &holes);
    assert_covers_however_it_runs(&ring, 80.0 - 9.0, &mut dice, "holes side by side");

    let round = circle([5.0, 4.0], 2.5, 90);
    let open = -doubled_area(&round) / 2.0;
    let ring = bridged(&outline, &[round]);
    assert_covers_however_it_runs(&ring, 80.0 - open, &mut dice, "a round hole");
}

#[test]
fn an_arc_wall_and_a_flight_of_steps_keep_their_area() {
    let mut dice = Dice(0x54);
    let arc = |radius: f64| -> Vec<Point> {
        (0..=120)
            .map(|index| {
                let angle = 5.5 * f64::from(index) / 120.0;
                [radius * angle.cos(), radius * angle.sin()]
            })
            .collect()
    };
    let mut wall = arc(3.24);
    wall.extend(arc(3.0).into_iter().rev());
    let area = doubled_area(&wall) / 2.0;
    assert_covers_however_it_runs(&wall, area, &mut dice, "an arc wall");

    // Seventeen steps of 0.28 × 0.17 m, the underside straight.
    let mut steps = vec![[0.0, 0.0]];
    for step in 0..17 {
        let (x, y) = (0.28 * f64::from(step), 0.17 * f64::from(step + 1));
        steps.extend([[x, y], [x + 0.28, y]]);
    }
    steps.push([0.28 * 17.0, 0.0]);
    let area = (1..=17).map(|step| 0.28 * 0.17 * f64::from(step)).sum();
    assert_covers_however_it_runs(&steps, area, &mut dice, "steps");
}

#[test]
fn far_from_the_origin_the_triangles_are_the_same() {
    let near = bridged(
        &[[0.0, 0.0], [12.0, 0.0], [12.0, 9.0], [0.0, 9.0]],
        &[vec![[2.0, 2.0], [2.0, 5.0], [6.0, 5.0], [6.0, 2.0]]],
    );
    let far: Vec<Point> = near
        .iter()
        .map(|[x, y]| [x + 2_600_000.0, y + 1_200_000.0])
        .collect();
    assert_eq!(triangulated(&far), triangulated(&near));
}

/// A star-shaped ring round `centre`: `count` corners at growing angles, each at a distance
/// between the shares `inner` and 1 of `radius`.
fn star(dice: &mut Dice, centre: Point, radius: f64, inner: f64, count: usize) -> Vec<Point> {
    (0..count)
        .map(|index| {
            let angle =
                std::f64::consts::TAU * (index as f64 + dice.between(0.1, 0.9)) / count as f64;
            let distance = radius * dice.between(inner, 1.0);
            [
                centre[0] + distance * angle.cos(),
                centre[1] + distance * angle.sin(),
            ]
        })
        .collect()
}

#[test]
fn over_a_row_of_random_outlines_with_holes_the_area_is_that_of_the_polygon_and_nothing_overlaps() {
    let mut dice = Dice(0x9e37_79b9_7f4a_7c15);
    for round in 0..400 {
        let centre = [dice.between(-500.0, 500.0), dice.between(-500.0, 500.0)];
        let count = 3 + dice.below(40);
        let outline = star(&mut dice, centre, 10.0, 0.6, count.max(8));
        let mut area = doubled_area(&outline) / 2.0;
        // The holes lie in a grid within the circle every corner is outside of.
        let mut holes = Vec::new();
        for column in 0..3 {
            for row in 0..3 {
                if dice.below(3) > 0 {
                    continue;
                }
                let at = [
                    centre[0] + 2.4 * (f64::from(column) - 1.0),
                    centre[1] + 2.4 * (f64::from(row) - 1.0),
                ];
                let corners = 3 + dice.below(30);
                let mut hole = star(&mut dice, at, 1.15, 0.2, corners);
                hole.reverse();
                area += doubled_area(&hole) / 2.0;
                holes.push(hole);
            }
        }
        let leftmost = |hole: &Vec<Point>| hole.iter().map(|p| p[0]).fold(f64::INFINITY, f64::min);
        holes.sort_by(|a, b| leftmost(a).total_cmp(&leftmost(b)));
        let mut ring = bridged(&outline, &holes);
        // Some points twice, some in the middle of an edge.
        for _ in 0..dice.below(5) {
            let index = dice.below(ring.len());
            ring.insert(index, ring[index]);
        }
        let start = dice.below(ring.len());
        ring.rotate_left(start);
        if dice.below(2) == 0 {
            ring.reverse();
        }
        assert_covers(&ring, area, 60, &mut dice, &format!("round {round}"));
    }
}

#[test]
fn over_random_outlines_on_a_grid_with_edges_on_one_another_nothing_overlaps() {
    // Cells of a grid grown from one cell to the next, walked round their tree: the ring passes
    // the same points and edges again and again, all at whole numbers.
    let mut dice = Dice(0x2545_f491_4f6c_dd1d);
    for round in 0..200 {
        let mut ring: Vec<Point> = vec![[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let mut cells = vec![[0i32, 0i32]];
        for _ in 0..dice.below(40) {
            let index = dice.below(ring.len());
            let (a, b) = (ring[index], ring[(index + 1) % ring.len()]);
            // The cell to the right of the edge, outside of the ring.
            let out = [b[1] - a[1], a[0] - b[0]];
            let cell = [0, 1].map(|axis| ((a[axis] + b[axis] + out[axis]) / 2.0).floor() as i32);
            if cells.contains(&cell) {
                continue;
            }
            cells.push(cell);
            let grown = [a, b].map(|point| [point[0] + out[0], point[1] + out[1]]);
            ring.splice(index + 1..index + 1, grown);
        }
        let what = format!("round {round}: {} cells", cells.len());
        assert_covers(&ring, cells.len() as f64, 60, &mut dice, &what);
        ring.reverse();
        assert_covers(&ring, cells.len() as f64, 60, &mut dice, &what);
    }
}

#[test]
fn over_random_cut_outs_that_touch_each_other_and_the_edge_nothing_overlaps() {
    let mut dice = Dice(0x1234_5678_9abc_def1);
    for round in 0..400 {
        let mut free = [[true; 8]; 10];
        let mut holes: Vec<Vec<Point>> = Vec::new();
        let mut area = 80.0;
        for _ in 0..dice.below(14) {
            let (x, y) = (dice.below(10), dice.below(8));
            let (width, height) = (1 + dice.below(3), 1 + dice.below(3));
            if x + width > 10 || y + height > 8 {
                continue;
            }
            let cells = || (x..x + width).flat_map(move |x| (y..y + height).map(move |y| (x, y)));
            if !cells().all(|(x, y)| free[x][y]) {
                continue;
            }
            cells().for_each(|(x, y)| free[x][y] = false);
            let [left, right] = [x, x + width].map(|x| x as f64);
            let [low, high] = [y, y + height].map(|y| y as f64);
            holes.push(vec![[left, low], [left, high], [right, high], [right, low]]);
            area -= (width * height) as f64;
        }
        holes.sort_by(|a, b| a[0][0].total_cmp(&b[0][0]));
        let outline = [[0.0, 0.0], [10.0, 0.0], [10.0, 8.0], [0.0, 8.0]];
        let mut ring = bridged(&outline, &holes);
        let start = dice.below(ring.len());
        ring.rotate_left(start);
        let what = format!("round {round}: {holes:?}");
        assert_covers(&ring, area, 60, &mut dice, &what);
        ring.reverse();
        assert_covers(&ring, area, 60, &mut dice, &what);
    }
}

#[test]
fn a_ring_that_crosses_itself_ends_and_names_only_its_own_corners() {
    let mut dice = Dice(0xdead_beef);
    for _ in 0..200 {
        let count = 4 + dice.below(12);
        let ring: Vec<Point> = (0..count)
            .map(|_| [dice.between(0.0, 5.0), dice.between(0.0, 5.0)])
            .collect();
        let indices = triangulated(&ring);
        assert!(indices.len() <= 3 * (count - 2));
        assert!(indices.iter().all(|index| (*index as usize) < count));
    }
}
