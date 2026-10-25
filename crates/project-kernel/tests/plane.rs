//! The 2D math in plan (`project_kernel::plane`) that the kernel and the geometry share:
//! crossings of lines and circles, decided by the one tolerance `plane::TOLERANCE`.

use project_kernel::plane::{
    Circle, Line, TOLERANCE, circle_crossings, line_circle_crossings, line_crossing, line_shares,
};

#[test]
fn two_lines_that_are_not_parallel_cross_where_both_run() {
    let a = Line::through([0.0, 0.0], [4.0, 0.0]);
    let b = Line::through([1.0, -2.0], [1.0, 3.0]);
    assert_eq!(line_crossing(a, b), Some([1.0, 0.0]));
}

#[test]
fn the_shares_of_a_crossing_count_the_directions_from_each_point() {
    let a = Line::through([0.0, 0.0], [4.0, 0.0]);
    let b = Line::through([1.0, -2.0], [1.0, 3.0]);
    assert_eq!(line_shares(a, b), Some([0.25, 0.4]));
}

#[test]
fn parallel_lines_do_not_cross() {
    let a = Line::through([0.0, 0.0], [4.0, 0.0]);
    let along = Line::through([1.0, 1.0], [3.0, 1.0]);
    let against = Line::through([3.0, 1.0], [1.0, 1.0]);
    let on_it = Line::through([5.0, 0.0], [6.0, 0.0]);
    for b in [along, against, on_it] {
        assert_eq!(line_crossing(a, b), None);
        assert_eq!(line_shares(a, b), None);
    }
}

#[test]
fn nearly_parallel_lines_cross_above_the_tolerance_whatever_their_lengths() {
    let a = Line::through([0.0, 0.0], [1.0, 0.0]);
    // The sine of the angle is 2e-9, short or long: they cross far away, at x = 5e8.
    for length in [1.0, 1000.0] {
        let b = Line {
            point: [0.0, 1.0],
            direction: [length, -2e-9 * length],
        };
        let [x, y] = line_crossing(a, b).expect("crosses");
        assert!((x - 5e8).abs() < 1.0, "{x}");
        assert_eq!(y, 0.0);
    }
}

#[test]
fn at_and_below_the_tolerance_nearly_parallel_lines_count_as_parallel() {
    let a = Line::through([0.0, 0.0], [1.0, 0.0]);
    for sine in [TOLERANCE, 0.5 * TOLERANCE] {
        for length in [1.0, 1000.0] {
            let b = Line {
                point: [0.0, 1.0],
                direction: [length, sine * length],
            };
            assert_eq!(line_crossing(a, b), None, "sine {sine}, length {length}");
        }
    }
}

#[test]
fn a_line_without_length_or_with_a_number_that_is_not_finite_crosses_nowhere() {
    let a = Line::through([0.0, 0.0], [4.0, 0.0]);
    let point = Line::through([1.0, 1.0], [1.0, 1.0]);
    let nan = Line::through([1.0, f64::NAN], [1.0, 3.0]);
    let nan_direction = Line::through([1.0, -1.0], [f64::NAN, 3.0]);
    let infinite = Line::through([1.0, -1.0], [1.0, f64::INFINITY]);
    for b in [point, nan, nan_direction, infinite] {
        assert_eq!(line_crossing(a, b), None, "{b:?}");
        assert_eq!(line_crossing(b, a), None, "{b:?}");
    }
}

#[test]
fn a_line_through_a_circle_crosses_it_twice_in_its_direction() {
    let circle = Circle {
        centre: [1.0, 1.0],
        radius: 2.0,
    };
    let forwards = Line::through([-5.0, 1.0], [0.0, 1.0]);
    let backwards = Line::through([0.0, 1.0], [-5.0, 1.0]);
    assert_eq!(
        line_circle_crossings(forwards, circle),
        Some([[-1.0, 1.0], [3.0, 1.0]])
    );
    assert_eq!(
        line_circle_crossings(backwards, circle),
        Some([[3.0, 1.0], [-1.0, 1.0]])
    );
}

#[test]
fn a_line_touching_a_circle_or_missing_it_by_the_tolerance_meets_it_once() {
    let circle = Circle {
        centre: [0.0, 0.0],
        radius: 2.0,
    };
    let touching = Line::through([-3.0, 2.0], [3.0, 2.0]);
    assert_eq!(
        line_circle_crossings(touching, circle),
        Some([[0.0, 2.0], [0.0, 2.0]])
    );
    // 1e-12 m beside the circle: the half chord squared is -4e-12, within the tolerance.
    let beside = Line::through([-3.0, 2.0 + 1e-12], [3.0, 2.0 + 1e-12]);
    assert_eq!(
        line_circle_crossings(beside, circle),
        Some([[0.0, 2.0 + 1e-12], [0.0, 2.0 + 1e-12]])
    );
}

#[test]
fn a_line_beside_a_circle_without_length_or_not_finite_does_not_cross_it() {
    let circle = Circle {
        centre: [0.0, 0.0],
        radius: 2.0,
    };
    let beside = Line::through([-3.0, 2.1], [3.0, 2.1]);
    let point = Line::through([0.0, 0.0], [0.0, 0.0]);
    let nan = Line::through([f64::NAN, 0.0], [3.0, 0.0]);
    for line in [beside, point, nan] {
        assert_eq!(line_circle_crossings(line, circle), None, "{line:?}");
    }
    let nan_circle = Circle {
        centre: [0.0, 0.0],
        radius: f64::NAN,
    };
    let across = Line::through([-3.0, 0.0], [3.0, 0.0]);
    assert_eq!(line_circle_crossings(across, nan_circle), None);
}

#[test]
fn two_circles_cross_twice_the_one_left_of_the_way_between_their_centres_first() {
    let a = Circle {
        centre: [0.0, 0.0],
        radius: 5.0,
    };
    let b = Circle {
        centre: [8.0, 0.0],
        radius: 5.0,
    };
    assert_eq!(circle_crossings(a, b), Some([[4.0, 3.0], [4.0, -3.0]]));
    assert_eq!(circle_crossings(b, a), Some([[4.0, -3.0], [4.0, 3.0]]));
}

#[test]
fn touching_circles_meet_once_and_apart_concentric_or_not_finite_ones_not_at_all() {
    let unit = |x: f64| Circle {
        centre: [x, 0.0],
        radius: 1.0,
    };
    assert_eq!(
        circle_crossings(unit(0.0), unit(2.0)),
        Some([[1.0, 0.0], [1.0, 0.0]])
    );
    assert_eq!(circle_crossings(unit(0.0), unit(2.5)), None);
    let around = Circle {
        centre: [0.0, 0.0],
        radius: 3.0,
    };
    assert_eq!(circle_crossings(unit(0.0), around), None);
    assert_eq!(circle_crossings(unit(0.0), unit(f64::NAN)), None);
}
