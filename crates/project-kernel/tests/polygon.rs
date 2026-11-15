//! Polygonrechnung mit Bögen (#308, ADR 0013) at Seam A (ADR 0001): the union and the
//! difference of two rings of `project_kernel::polygon`, cut exactly at their arcs. A table of
//! the special cases (touching edges, a common point, tangent arcs, an arc through a corner,
//! edges that lie on each other), each result with its points and bulges to 1e-9 m. The UI
//! and the mock compute by the same rules (`app/src/plan/Polygon.ts`), checked against each
//! other by the golden files of the parity seam.

use project_kernel::polygon::{Vertex, difference, moments, perimeter, union};

/// tan(π/8): the bulge of a quarter circle.
const QUARTER: f64 = 0.414_213_562_373_095_03;
/// tan(π/6), 1/√3: the bulge of a third of a circle.
const THIRD: f64 = 0.577_350_269_189_625_8;
/// √3/2: how far above and below the line of their centres two circles of radius 1 cross
/// whose centres lie 1 apart.
const HALF_ROOT_3: f64 = 0.866_025_403_784_438_6;

fn vertex(x: f64, y: f64, bulge: f64) -> Vertex {
    Vertex {
        point: [x, y],
        bulge,
    }
}

/// The straight ring through `points`.
fn straight(points: &[[f64; 2]]) -> Vec<Vertex> {
    points.iter().map(|&[x, y]| vertex(x, y, 0.0)).collect()
}

/// The square from `[x, y]` to `[x + size, y + size]`, counter-clockwise.
fn square(x: f64, y: f64, size: f64) -> Vec<Vertex> {
    straight(&[[x, y], [x + size, y], [x + size, y + size], [x, y + size]])
}

/// The circle round `[x, y]` with `radius`: two points with bulge 1, counter-clockwise.
fn circle(x: f64, y: f64, radius: f64) -> Vec<Vertex> {
    vec![vertex(x - radius, y, 1.0), vertex(x + radius, y, 1.0)]
}

/// `ring` from its lowest corner, of those the leftmost (within 1e-9), so that rings compare
/// whatever corner they start at.
fn from_lowest(ring: &[Vertex]) -> Vec<Vertex> {
    let lowest = (0..ring.len())
        .min_by(|&a, &b| {
            let (a, b) = (ring[a].point, ring[b].point);
            if (a[1] - b[1]).abs() > 1e-9 {
                a[1].total_cmp(&b[1])
            } else {
                a[0].total_cmp(&b[0])
            }
        })
        .unwrap_or(0);
    let mut ring = ring.to_vec();
    ring.rotate_left(lowest);
    ring
}

#[track_caller]
fn assert_rings(case: &str, actual: &[Vec<Vertex>], expected: &[Vec<Vertex>]) {
    let order = |rings: &[Vec<Vertex>]| {
        let mut rings: Vec<Vec<Vertex>> = rings.iter().map(|ring| from_lowest(ring)).collect();
        rings.sort_by(|a, b| {
            let (a, b) = (a[0].point, b[0].point);
            a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1]))
        });
        rings
    };
    let (actual, expected) = (order(actual), order(expected));
    let close = |a: &Vertex, b: &Vertex| {
        (a.point[0] - b.point[0]).abs() <= 1e-9
            && (a.point[1] - b.point[1]).abs() <= 1e-9
            && (a.bulge - b.bulge).abs() <= 1e-9
    };
    assert!(
        actual.len() == expected.len()
            && actual
                .iter()
                .zip(&expected)
                .all(|(a, b)| { a.len() == b.len() && a.iter().zip(b).all(|(a, b)| close(a, b)) }),
        "{case}:\n  got      {actual:?}\n  expected {expected:?}"
    );
}

enum Operation {
    Union,
    Difference,
}

/// A special case: its name, the operation, the rings `a` and `b`, and the rings of the
/// result.
type Case = (
    &'static str,
    Operation,
    Vec<Vertex>,
    Vec<Vertex>,
    Vec<Vec<Vertex>>,
);

fn special_cases() -> Vec<Case> {
    use Operation::{Difference, Union};
    let lune_bottom = 1.0 - HALF_ROOT_3;
    let lune_top = 1.0 + HALF_ROOT_3;
    vec![
        (
            "berührende Kanten, gerade",
            Union,
            square(0.0, 0.0, 2.0),
            straight(&[[2.0, 1.0], [3.0, 1.0], [3.0, 3.0], [2.0, 3.0]]),
            vec![straight(&[
                [0.0, 0.0],
                [2.0, 0.0],
                [2.0, 1.0],
                [3.0, 1.0],
                [3.0, 3.0],
                [2.0, 3.0],
                [2.0, 2.0],
                [0.0, 2.0],
            ])],
        ),
        (
            "berührende Kanten, gerade",
            Difference,
            square(0.0, 0.0, 2.0),
            straight(&[[2.0, 1.0], [3.0, 1.0], [3.0, 3.0], [2.0, 3.0]]),
            vec![square(0.0, 0.0, 2.0)],
        ),
        (
            "Kreis berührt eine Kante von außen",
            Union,
            square(0.0, 0.0, 2.0),
            circle(1.0, 3.0, 1.0),
            vec![square(0.0, 0.0, 2.0), circle(1.0, 3.0, 1.0)],
        ),
        (
            "Kreis berührt eine Kante von außen",
            Difference,
            square(0.0, 0.0, 2.0),
            circle(1.0, 3.0, 1.0),
            vec![square(0.0, 0.0, 2.0)],
        ),
        (
            "Kreis berührt eine Kante von innen",
            Union,
            square(0.0, 0.0, 4.0),
            circle(2.0, 1.0, 1.0),
            vec![square(0.0, 0.0, 4.0)],
        ),
        (
            "Kreis berührt eine Kante von innen: der Rest berührt sich selbst",
            Difference,
            square(0.0, 0.0, 4.0),
            circle(2.0, 1.0, 1.0),
            vec![vec![
                vertex(0.0, 0.0, 0.0),
                vertex(2.0, 0.0, -QUARTER),
                vertex(1.0, 1.0, -1.0),
                vertex(3.0, 1.0, -QUARTER),
                vertex(2.0, 0.0, 0.0),
                vertex(4.0, 0.0, 0.0),
                vertex(4.0, 4.0, 0.0),
                vertex(0.0, 4.0, 0.0),
            ]],
        ),
        (
            "tangentiale Bögen",
            Union,
            circle(0.0, 0.0, 1.0),
            circle(0.0, 2.0, 1.0),
            vec![circle(0.0, 0.0, 1.0), circle(0.0, 2.0, 1.0)],
        ),
        (
            "tangentiale Bögen",
            Difference,
            circle(0.0, 0.0, 1.0),
            circle(0.0, 2.0, 1.0),
            vec![circle(0.0, 0.0, 1.0)],
        ),
        (
            "gemeinsamer Punkt, gerade",
            Union,
            square(0.0, 0.0, 1.0),
            square(1.0, 1.0, 1.0),
            vec![square(0.0, 0.0, 1.0), square(1.0, 1.0, 1.0)],
        ),
        (
            "gemeinsamer Punkt zweier Kreise",
            Union,
            circle(1.0, 1.0, 1.0),
            circle(3.0, 1.0, 1.0),
            vec![circle(1.0, 1.0, 1.0), circle(3.0, 1.0, 1.0)],
        ),
        (
            "gemeinsamer Punkt zweier Kreise",
            Difference,
            circle(1.0, 1.0, 1.0),
            circle(3.0, 1.0, 1.0),
            vec![circle(1.0, 1.0, 1.0)],
        ),
        (
            "Bogen durch zwei Eckpunkte",
            Union,
            square(0.0, 0.0, 2.0),
            circle(2.0, 1.0, 1.0),
            vec![vec![
                vertex(0.0, 0.0, 0.0),
                vertex(2.0, 0.0, 1.0),
                vertex(2.0, 2.0, 0.0),
                vertex(0.0, 2.0, 0.0),
            ]],
        ),
        (
            "Bogen durch zwei Eckpunkte",
            Difference,
            square(0.0, 0.0, 2.0),
            circle(2.0, 1.0, 1.0),
            vec![vec![
                vertex(0.0, 0.0, 0.0),
                vertex(2.0, 0.0, -1.0),
                vertex(2.0, 2.0, 0.0),
                vertex(0.0, 2.0, 0.0),
            ]],
        ),
        (
            "Kreis über einer Kante",
            Union,
            square(0.0, 0.0, 2.0),
            circle(1.0, 2.0, 0.5),
            vec![vec![
                vertex(0.0, 0.0, 0.0),
                vertex(2.0, 0.0, 0.0),
                vertex(2.0, 2.0, 0.0),
                vertex(1.5, 2.0, 1.0),
                vertex(0.5, 2.0, 0.0),
                vertex(0.0, 2.0, 0.0),
            ]],
        ),
        (
            "Kreis über einer Kante",
            Difference,
            square(0.0, 0.0, 2.0),
            circle(1.0, 2.0, 0.5),
            vec![vec![
                vertex(0.0, 0.0, 0.0),
                vertex(2.0, 0.0, 0.0),
                vertex(2.0, 2.0, 0.0),
                vertex(1.5, 2.0, -1.0),
                vertex(0.5, 2.0, 0.0),
                vertex(0.0, 2.0, 0.0),
            ]],
        ),
        (
            "deckungsgleiche Kante, gerade an einem Halbkreis",
            Union,
            square(0.0, 0.0, 2.0),
            vec![vertex(2.0, 0.0, 1.0), vertex(2.0, 2.0, 0.0)],
            vec![vec![
                vertex(0.0, 0.0, 0.0),
                vertex(2.0, 0.0, 1.0),
                vertex(2.0, 2.0, 0.0),
                vertex(0.0, 2.0, 0.0),
            ]],
        ),
        (
            "deckungsgleiche Kante, gerade an einem Halbkreis",
            Difference,
            square(0.0, 0.0, 2.0),
            vec![vertex(2.0, 0.0, 1.0), vertex(2.0, 2.0, 0.0)],
            vec![square(0.0, 0.0, 2.0)],
        ),
        (
            "deckungsgleicher Bogen",
            Union,
            circle(1.0, 1.0, 1.0),
            vec![vertex(0.0, 1.0, 1.0), vertex(2.0, 1.0, 0.0)],
            vec![circle(1.0, 1.0, 1.0)],
        ),
        (
            "deckungsgleicher Bogen",
            Difference,
            circle(1.0, 1.0, 1.0),
            vec![vertex(0.0, 1.0, 1.0), vertex(2.0, 1.0, 0.0)],
            vec![vec![vertex(0.0, 1.0, 0.0), vertex(2.0, 1.0, 1.0)]],
        ),
        (
            "deckungsgleiche Kreise mit anderen Punkten",
            Union,
            circle(1.0, 1.0, 1.0),
            vec![vertex(1.0, 0.0, 1.0), vertex(1.0, 2.0, 1.0)],
            vec![circle(1.0, 1.0, 1.0)],
        ),
        (
            "deckungsgleiche Kreise mit anderen Punkten",
            Difference,
            circle(1.0, 1.0, 1.0),
            vec![vertex(1.0, 0.0, 1.0), vertex(1.0, 2.0, 1.0)],
            vec![],
        ),
        (
            "überlappende Kreise",
            Union,
            circle(1.0, 1.0, 1.0),
            circle(2.0, 1.0, 1.0),
            vec![vec![
                vertex(1.5, lune_bottom, THIRD),
                vertex(3.0, 1.0, THIRD),
                vertex(1.5, lune_top, THIRD),
                vertex(0.0, 1.0, THIRD),
            ]],
        ),
        (
            "überlappende Kreise",
            Difference,
            circle(1.0, 1.0, 1.0),
            circle(2.0, 1.0, 1.0),
            vec![vec![
                vertex(1.5, lune_bottom, -THIRD),
                vertex(1.5, lune_top, THIRD),
                vertex(0.0, 1.0, THIRD),
            ]],
        ),
    ]
}

#[test]
fn union_and_difference_cut_arcs_exactly_in_the_special_cases() {
    for (case, operation, a, b, expected) in special_cases() {
        let (name, rings) = match operation {
            Operation::Union => ("Vereinigung", union(&a, &b)),
            Operation::Difference => ("Differenz", difference(&a, &b)),
        };
        assert_rings(&format!("{name}, {case}"), &rings, &expected);
    }
}

// Mengen der Decke (#318): Fläche und erste Momente eines Rings, Umfang.

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-9,
        "{actual} should be {expected}"
    );
}

#[test]
fn the_moments_of_a_square_are_its_area_and_the_area_times_its_centre() {
    // 2 × 2 m from (1, 3): area 4, centre (2, 4), moments 8 and 16.
    let [area, x, y] = moments(&square(1.0, 3.0, 2.0));
    close(area, 4.0);
    close(x, 8.0);
    close(y, 16.0);
}

#[test]
fn the_moments_of_a_circle_and_of_a_half_circle_count_the_arcs_exactly() {
    // Radius 1 round (3, 2): area pi, moments 3 pi and 2 pi.
    let [area, x, y] = moments(&circle(3.0, 2.0, 1.0));
    close(area, std::f64::consts::PI);
    close(x, 3.0 * std::f64::consts::PI);
    close(y, 2.0 * std::f64::consts::PI);
    // The half circle above the chord from (-1, 0) to (1, 0), the arc counter-clockwise
    // back: area pi / 2, its centre 4 / (3 pi) above the chord.
    let half = vec![vertex(1.0, 0.0, 1.0), vertex(-1.0, 0.0, 0.0)];
    let [area, x, y] = moments(&half);
    close(area, std::f64::consts::PI / 2.0);
    close(x, 0.0);
    close(y, 2.0 / 3.0);
}

#[test]
fn the_moments_of_a_ring_turned_round_are_negative_and_of_a_hole_they_cancel() {
    let [area, x, _] = moments(&straight(&[[0.0, 0.0], [0.0, 1.0], [1.0, 1.0], [1.0, 0.0]]));
    close(area, -1.0);
    close(x, -0.5);
}

#[test]
fn the_perimeter_counts_the_length_of_arcs() {
    close(perimeter(&square(0.0, 0.0, 2.0)), 8.0);
    close(
        perimeter(&circle(0.0, 0.0, 1.5)),
        3.0 * std::f64::consts::PI,
    );
}
