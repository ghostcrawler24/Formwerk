//! The layout of a stair (#603) at the interface body, plan and quantities build on: how the
//! Walking Line splits into runs, landings and steps. The expected values are worked out by
//! hand from the drawings in the comments.

use project_kernel::{
    SpiralTurn, StairForm, StairLayout, StairLayoutError, StairRise, StairShape, StairSpiral,
    WalkingLineSide,
};

/// A stair 1 m wide and 2.8 m high along `walking_line` with a target riser of 0.175 m, which
/// gives 16 risers.
fn shape(walking_line: &[[f64; 2]]) -> StairShape {
    StairShape {
        form: StairForm::Landing,
        walking_line: walking_line.to_vec(),
        walking_line_side: WalkingLineSide::Center,
        width: 1.0,
        base: 0.0,
        top: 2.8,
        landing_length: None,
        rise: StairRise::TargetRiser(0.175),
        riser_count: None,
        going: None,
    }
}

fn layout(shape: &StairShape) -> StairLayout {
    StairLayout::of(shape).expect("the stair has a layout")
}

/// The risers of each run.
fn risers(layout: &StairLayout) -> Vec<u32> {
    layout.runs().iter().map(|run| run.risers()).collect()
}

/// Number of risers, their height, the going and the length of the runs.
fn ratio(layout: &StairLayout) -> (u32, f64, f64, f64) {
    (
        layout.riser_count(),
        layout.riser_height(),
        layout.going(),
        layout.run_length(),
    )
}

#[test]
fn a_straight_stair_is_one_run_whose_last_riser_leads_onto_the_upper_floor() {
    let layout = layout(&shape(&[[1.0, 2.0], [5.2, 2.0]]));

    // 2.8 m in 16 risers of 0.175 m; 15 treads on 4.2 m.
    assert_eq!(ratio(&layout), (16, 0.175, 0.28, 4.2));
    assert!(layout.landings().is_empty());
    let [run] = layout.runs() else {
        panic!("one run: {:?}", layout.runs());
    };
    assert_eq!((run.first_riser(), run.risers()), (1, 16));
    assert_eq!((run.start(), run.end()), ([1.0, 2.0], [5.2, 2.0]));
    assert_eq!((run.direction(), run.length()), ([1.0, 0.0], 4.2));
    assert_eq!(run.steps().len(), 15);
    let first = &run.steps()[0];
    assert_eq!((first.number(), first.elevation()), (1, 0.175));
    // Counter-clockwise from the lower right corner.
    assert_eq!(
        first.outline(),
        &[[1.0, 1.5], [1.28, 1.5], [1.28, 2.5], [1.0, 2.5]]
    );
    let last = &run.steps()[14];
    assert_eq!((last.number(), last.elevation()), (15, 2.625));
    assert_eq!(last.outline()[1], [5.2, 1.5]);
    assert_eq!(layout.walking_line(), [[1.0, 2.0], [5.2, 2.0]]);
}

#[test]
fn the_target_riser_is_never_exceeded_and_a_whole_number_of_risers_is_no_more() {
    let count = |top: f64, target: f64| {
        let shape = StairShape {
            top,
            rise: StairRise::TargetRiser(target),
            ..shape(&[[0.0, 0.0], [4.0, 0.0]])
        };
        layout(&shape).riser_count()
    };
    assert_eq!(count(2.8, 0.175), 16);
    assert_eq!(count(2.8, 0.18), 16);
    assert_eq!(count(2.8, 0.174), 17);
    assert_eq!(count(3.0, 0.2), 15);
    // Not below two risers, one tread between them.
    assert_eq!(count(0.1, 0.2), 2);
}

#[test]
fn the_step_rule_gives_the_risers_that_come_closest_to_it() {
    let of_length = |length: f64| {
        let shape = StairShape {
            rise: StairRise::StepRule(0.63),
            ..shape(&[[0.0, 0.0], [length, 0.0]])
        };
        ratio(&layout(&shape))
    };
    // 16 risers: 2 × 0.175 + 0.28 = 0.63.
    assert_eq!(of_length(4.2), (16, 0.175, 0.28, 4.2));
    // 14 risers: 0.4 + 3.0 / 13 = 0.6308; 15 give 0.5876.
    let (count, riser, going, _) = of_length(3.0);
    assert_eq!((count, riser), (14, 0.2));
    assert!((going - 3.0 / 13.0).abs() < 1e-9);
}

#[test]
fn an_override_wins_over_target_riser_and_step_rule() {
    let line = [[0.0, 0.0], [4.2, 0.0]];
    for rise in [StairRise::TargetRiser(0.175), StairRise::StepRule(0.63)] {
        let count = StairShape {
            rise,
            riser_count: Some(15),
            ..shape(&line)
        };
        let (risers, _, going, length) = ratio(&layout(&count));
        assert_eq!((risers, going, length), (15, 0.3, 4.2));

        let both = StairShape {
            going: Some(0.25),
            ..count
        };
        // 14 treads of 0.25 m end at 3.5 m, before the drawn end.
        let layout = layout(&both);
        assert_eq!(ratio(&layout), (15, 0.186666667, 0.25, 3.5));
        assert_eq!(layout.walking_line(), [[0.0, 0.0], [3.5, 0.0]]);
    }
    // The going alone: the target riser still gives 16 risers; the step rule leaves
    // (0.63 - 0.25) / 2 = 0.19 m for a riser, 2.8 / 0.19 = 14.7.
    let going = |rise| {
        let shape = StairShape {
            rise,
            going: Some(0.25),
            ..shape(&line)
        };
        ratio(&layout(&shape))
    };
    assert_eq!(
        going(StairRise::TargetRiser(0.175)),
        (16, 0.175, 0.25, 3.75)
    );
    assert_eq!(
        going(StairRise::StepRule(0.63)),
        (15, 0.186666667, 0.25, 3.5)
    );
}

/// Two runs of 2.1 m round a corner to the left: the landing, 1 m square, takes 0.5 m of the
/// Walking Line on either side of the corner.
#[test]
fn a_corner_gets_a_landing_that_is_no_length_of_a_run() {
    let layout = layout(&shape(&[[0.0, 0.0], [2.6, 0.0], [2.6, 2.6]]));

    // 16 risers, one landing: 14 treads on 4.2 m.
    assert_eq!(ratio(&layout), (16, 0.175, 0.3, 4.2));
    assert_eq!(risers(&layout), [8, 8]);
    let [landing] = layout.landings() else {
        panic!("one landing: {:?}", layout.landings());
    };
    assert_eq!((landing.number(), landing.elevation()), (8, 1.4));
    assert_eq!(landing.path(), [[2.1, 0.0], [2.6, 0.0], [2.6, 0.5]]);
    assert_eq!(
        landing.outline(),
        [[2.1, -0.5], [3.1, -0.5], [3.1, 0.5], [2.1, 0.5]]
    );
    assert_eq!(
        landing.sides(),
        &[
            vec![[2.1, -0.5], [3.1, -0.5], [3.1, 0.5]],
            vec![[2.1, 0.5]; 3]
        ]
    );
    let upper = &layout.runs()[1];
    assert_eq!((upper.first_riser(), upper.start()), (9, [2.6, 0.5]));
    assert_eq!(upper.direction(), [0.0, 1.0]);
    assert_eq!(
        upper.steps()[0].outline(),
        &[[3.1, 0.5], [3.1, 0.8], [2.1, 0.8], [2.1, 0.5]]
    );
    assert_eq!(upper.steps()[0].number(), 9);
    assert_eq!(upper.end(), [2.6, 2.6]);
    assert_eq!(layout.walking_line(), [[0.0, 0.0], [2.6, 0.0], [2.6, 2.6]]);
}

/// The same corner to the right, with the Walking Line on either edge.
#[test]
fn the_side_of_the_walking_line_moves_the_stair_beside_it() {
    let right_hand = [[0.0, 0.0], [3.0, 0.0], [3.0, -3.0]];
    let landing = |side: WalkingLineSide| {
        let shape = StairShape {
            walking_line_side: side,
            ..shape(&right_hand)
        };
        let layout = layout(&shape);
        let [landing] = layout.landings() else {
            panic!("one landing: {:?}", layout.landings());
        };
        (landing.outline().to_vec(), layout.edge_distances())
    };
    // The left edge is the outer one: the inner corner lies 1 m before the turn.
    assert_eq!(
        landing(WalkingLineSide::Left),
        (
            vec![[2.0, -1.0], [3.0, -1.0], [3.0, 0.0], [2.0, 0.0]],
            [0.0, 1.0]
        )
    );
    // The right edge is the inner one: the landing begins at the turn itself.
    assert_eq!(
        landing(WalkingLineSide::Right),
        (
            vec![[3.0, 0.0], [4.0, 0.0], [4.0, 1.0], [3.0, 1.0]],
            [1.0, 0.0]
        )
    );
}

#[test]
fn a_longer_landing_takes_its_length_from_the_runs() {
    let line = [[0.0, 0.0], [2.6, 0.0], [2.6, 2.6]];
    let shape = StairShape {
        landing_length: Some(1.35),
        ..shape(&line)
    };
    let layout = layout(&shape);

    // 0.35 m less on either side: 14 treads on 3.5 m.
    assert_eq!(ratio(&layout), (16, 0.175, 0.25, 3.5));
    assert_eq!(
        layout.landings()[0].outline(),
        [
            [1.75, -0.5],
            [3.1, -0.5],
            [3.1, 0.85],
            [2.1, 0.85],
            [2.1, 0.5],
            [1.75, 0.5]
        ]
    );
    let short = StairShape {
        landing_length: Some(0.9),
        ..shape
    };
    assert_eq!(
        StairLayout::of(&short),
        Err(StairLayoutError::LandingTooShort(1.0))
    );
}

/// The two flights lie 0.1 m apart: no room for a run between the corners, so one half landing.
#[test]
fn a_narrow_u_shaped_stair_has_one_half_landing() {
    let layout = layout(&shape(&[[0.0, 0.0], [2.6, 0.0], [2.6, 1.1], [0.0, 1.1]]));

    assert_eq!(ratio(&layout), (16, 0.175, 0.3, 4.2));
    assert_eq!(risers(&layout), [8, 8]);
    let [landing] = layout.landings() else {
        panic!("one landing: {:?}", layout.landings());
    };
    assert_eq!(
        landing.outline(),
        [
            [2.1, -0.5],
            [3.1, -0.5],
            [3.1, 1.6],
            [2.1, 1.6],
            [2.1, 0.6],
            [2.1, 0.5]
        ]
    );
    assert_eq!(layout.runs()[1].start(), [2.1, 1.1]);
    assert_eq!(layout.runs()[1].direction(), [-1.0, 0.0]);
}

/// 1.2 m between the landings of a wide U: three runs and two landings.
#[test]
fn a_wide_u_shaped_stair_has_a_run_between_its_landings() {
    let layout = layout(&shape(&[[0.0, 0.0], [2.0, 0.0], [2.0, 2.2], [0.0, 2.2]]));

    // 16 risers, two landings: 13 treads on 1.5 + 1.2 + 1.5 m as 5, 3 and 5; the going is the
    // largest that fits all, 1.5 / 5.
    assert_eq!(risers(&layout), [6, 4, 6]);
    assert_eq!(layout.going(), 0.3);
    let numbers: Vec<u32> = layout.landings().iter().map(|l| l.number()).collect();
    assert_eq!(numbers, [6, 10]);
    // What the middle run has left over, 0.3 m, lengthens the landing after it.
    let middle = &layout.runs()[1];
    assert_eq!((middle.start(), middle.end()), ([2.0, 0.5], [2.0, 1.4]));
    assert_eq!(layout.landings()[1].path()[0], [2.0, 1.4]);
    // Antritt and Austritt stay where they are drawn.
    assert_eq!(layout.runs()[0].start(), [0.0, 0.0]);
    assert_eq!(layout.runs()[2].end(), [0.0, 2.2]);
    // Every riser once, each run after the one before.
    let steps: Vec<u32> = layout.steps().map(|step| step.number()).collect();
    assert_eq!(steps, [1, 2, 3, 4, 5, 7, 8, 9, 11, 12, 13, 14, 15]);
}

#[test]
fn with_its_own_going_the_last_run_ends_where_its_treads_end() {
    let shape = StairShape {
        going: Some(0.25),
        ..shape(&[[0.0, 0.0], [2.6, 0.0], [2.6, 2.6]])
    };
    let layout = layout(&shape);

    assert_eq!(risers(&layout), [8, 8]);
    // 7 treads end at 1.75 m; the landing begins there.
    assert_eq!(layout.landings()[0].path()[0], [1.75, 0.0]);
    assert_eq!(layout.runs()[1].start(), [2.6, 0.5]);
    assert_eq!(layout.runs()[1].end(), [2.6, 2.25]);

    // Longer than drawn: no more treads before the landing than fit.
    let long = StairShape {
        going: Some(0.35),
        ..shape
    };
    let layout = self::layout(&long);
    assert_eq!(risers(&layout), [7, 9]);
    assert_eq!(layout.runs()[1].end(), [2.6, 3.3]);
}

#[test]
fn a_point_on_a_straight_line_makes_no_landing_and_a_slanted_turn_a_wedge() {
    let straight = layout(&shape(&[[0.0, 0.0], [1.0, 0.0], [4.2, 0.0]]));
    assert_eq!(straight.runs().len(), 1);
    assert_eq!(straight.going(), 0.28);

    // 45° to the left: the inner corner lies 0.5 × tan 22.5° = 0.2071 m before the turn, the
    // outer corner as far behind it; 1 m along the outer edge.
    let slanted = layout(&shape(&[[0.0, 0.0], [3.0, 0.0], [5.0, 2.0]]));
    let [landing] = slanted.landings() else {
        panic!("one landing: {:?}", slanted.landings());
    };
    // 0.7929 m after the turn, at 45°.
    assert_eq!(landing.path()[2], [3.560660172, 0.560660172]);
    assert_eq!(landing.outline().len(), 6);
}

#[test]
fn what_cannot_be_built_says_why() {
    let line = [[0.0, 0.0], [4.2, 0.0]];
    let error = |shape: StairShape| StairLayout::of(&shape).expect_err("no layout");
    assert_eq!(error(shape(&[])), StairLayoutError::WalkingLine);
    assert_eq!(error(shape(&line[..1])), StairLayoutError::WalkingLine);
    assert_eq!(
        error(shape(&[[0.0, 0.0], [1.0, 0.0], [1.0, 0.0]])),
        StairLayoutError::SamePoint(3)
    );
    assert_eq!(
        error(shape(&[[0.0, 0.0], [4.0, 0.0], [1.0, 0.0]])),
        StairLayoutError::Reversal(2)
    );
    let of = |change: fn(&mut StairShape)| {
        let mut shape = shape(&line);
        change(&mut shape);
        error(shape)
    };
    assert_eq!(
        of(|shape| shape.width = 0.0),
        StairLayoutError::NotPositive("parameters.width")
    );
    assert_eq!(of(|shape| shape.top = 0.0), StairLayoutError::Height(0.0));
    assert_eq!(
        of(|shape| shape.riser_count = Some(1)),
        StairLayoutError::TooFewRisers(2)
    );
    assert_eq!(
        of(|shape| shape.rise = StairRise::TargetRiser(0.001)),
        StairLayoutError::TooManyRisers
    );
    assert_eq!(
        of(|shape| shape.rise = StairRise::StepRule(0.001)),
        StairLayoutError::TooManyRisers
    );
    assert_eq!(
        of(|shape| {
            shape.rise = StairRise::StepRule(0.63);
            shape.going = Some(0.63);
        }),
        StairLayoutError::GoingBeyondStepRule
    );
    // The landing needs 0.5 m of the first piece.
    assert_eq!(
        error(shape(&[[0.0, 0.0], [0.4, 0.0], [0.4, 3.0]])),
        StairLayoutError::PieceTooShort(1)
    );
    // The two flights would overlap.
    assert_eq!(
        error(shape(&[[0.0, 0.0], [3.0, 0.0], [3.0, 0.8], [0.0, 0.8]])),
        StairLayoutError::PieceTooShort(2)
    );
    assert_eq!(
        error(shape(&[[0.0, 0.0], [0.5, 0.0], [0.5, 0.5]])),
        StairLayoutError::NoRoomForTreads
    );
}

#[test]
fn a_low_stair_has_as_many_risers_as_its_landing_needs() {
    let shape = StairShape {
        top: 0.3,
        ..shape(&[[0.0, 0.0], [1.0, 0.0], [1.0, 1.0]])
    };
    // Two risers of 0.15 m would leave no tread beside the landing.
    assert_eq!(layout(&shape).riser_count(), 3);
    let two = StairShape {
        riser_count: Some(2),
        ..shape
    };
    assert_eq!(
        StairLayout::of(&two),
        Err(StairLayoutError::TooFewRisers(3))
    );
}

/// The shape of a stair with winders along `walking_line` ([`shape`]).
fn wound(walking_line: &[[f64; 2]]) -> StairShape {
    StairShape {
        form: StairForm::Winder,
        ..shape(walking_line)
    }
}

/// The going of each step along the line `offset` to the left of the Walking Line, in tenths of
/// a millimetre.
fn goings(layout: &StairLayout, offset: f64) -> Vec<i64> {
    let edge = layout.flight().expect("a wound flight").edge(offset);
    (0..edge.steps())
        .map(|step| (edge.going(step) * 10_000.0).round() as i64)
        .collect()
}

/// The area of all steps of a wound flight.
fn step_area(layout: &StairLayout) -> f64 {
    let steps = layout.flight().expect("a wound flight").steps();
    steps
        .iter()
        .map(|step| {
            let ring = step.outline();
            (0..ring.len())
                .map(|corner| {
                    let ([ax, ay], [bx, by]) = (ring[corner], ring[(corner + 1) % ring.len()]);
                    (ax * by - bx * ay) / 2.0
                })
                .sum::<f64>()
        })
        .sum()
}

#[test]
fn winders_take_the_corner_instead_of_a_landing_with_one_going_on_the_walking_line() {
    let layout = layout(&wound(&[[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]]));

    // 15 treads on the whole 5 m, round the corner.
    assert_eq!(ratio(&layout), (16, 0.175, 0.333333333, 5.0));
    assert!(layout.runs().is_empty() && layout.landings().is_empty());
    let steps = layout.flight().unwrap().steps();
    assert_eq!(steps.len(), 15);
    assert_eq!((steps[14].number(), steps[14].elevation()), (15, 2.625));
    assert_eq!(goings(&layout, 0.0), [3333; 15]);
    // On the inner side the five steps round the corner share what is left there: three keep
    // 0.1 m, the two beside them the rest.
    let inner = goings(&layout, 0.5);
    assert_eq!(inner[..5], [3333; 5]);
    assert_eq!(inner[5..10], [1833, 1000, 1000, 1000, 1833]);
    assert_eq!(inner[10..], [3333; 5]);
    // The step in the corner is alike on both sides of its diagonal.
    assert_eq!(
        steps[7].outline(),
        [
            [2.716666667, -0.5],
            [3.0, -0.5],
            [3.0, -0.216666667],
            [2.0, 0.55],
            [2.0, 0.5],
            [1.95, 0.5]
        ]
    );
    assert!((step_area(&layout) - 5.0).abs() < 1e-6);
    assert_eq!(layout.walking_line(), [[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]]);
}

#[test]
fn the_winders_of_a_u_are_one_fan_also_where_its_two_parts_touch() {
    for (between, whole) in [(1.0, 6.0), (1.2, 6.2), (3.0, 8.0)] {
        for side in [1.0, -1.0] {
            let across = side * between;
            let layout = layout(&wound(&[
                [0.0, 0.0],
                [2.5, 0.0],
                [2.5, across],
                [0.0, across],
            ]));

            // 1 m wide everywhere, so its steps cover as much as its Walking Line is long.
            let area = step_area(&layout);
            assert!((area - whole).abs() < 1e-6, "{across}: {area}");
            assert_eq!(goings(&layout, side * 0.5).iter().min(), Some(&1000));
        }
    }
}

#[test]
fn without_a_turn_winders_are_the_same_straight_stair() {
    let line = [[1.0, 2.0], [5.2, 2.0]];
    assert_eq!(layout(&wound(&line)), layout(&shape(&line)));
}

#[test]
fn without_room_for_its_winders_there_is_no_stair() {
    let error =
        |line: &[[f64; 2]]| StairLayout::of(&wound(line)).expect_err("no layout with winders");
    assert_eq!(
        error(&[[0.0, 0.0], [0.7, 0.0], [0.7, 4.0]]),
        StairLayoutError::WinderRoom {
            point: 1,
            needed: 0.735
        }
    );
    // 1.4 m for 15 treads.
    assert_eq!(
        error(&[[0.0, 0.0], [0.7, 0.0], [0.7, 0.7]]),
        StairLayoutError::WinderGoing(0.093333333)
    );
    // The two parts would overlap.
    assert_eq!(
        error(&[[0.0, 0.0], [3.0, 0.0], [3.0, 0.8], [0.0, 0.8]]),
        StairLayoutError::WinderRoom {
            point: 2,
            needed: 1.0
        }
    );
}

/// The shape of a spiral stair whose Antritt is the origin, with its centre 0.7 m further up in
/// plan, which leaves a column of 0.2 m, and `angle` degrees round it.
fn spiral(turn: SpiralTurn, angle: f64) -> StairShape {
    StairShape {
        form: StairForm::Spiral(StairSpiral { turn, angle }),
        ..shape(&[[0.0, 0.0], [0.0, 0.7]])
    }
}

/// Where a stair ends.
fn austritt(shape: &StairShape) -> [f64; 2] {
    *layout(shape).walking_line().last().unwrap()
}

#[test]
fn a_spiral_stair_climbs_round_its_column_with_the_going_on_its_walking_line() {
    let layout = layout(&spiral(SpiralTurn::Left, 360.0));

    // The arc 2 π × 0.7 m on 15 treads.
    assert_eq!(ratio(&layout), (16, 0.175, 0.293215314, 4.398229715));
    assert!(layout.runs().is_empty() && layout.landings().is_empty());
    let flight = layout.flight().unwrap();
    assert_eq!(flight.steps().len(), 15);
    // Between two polygons with 24 corners: 12 × sin 15° × (1.2² - 0.2²) m².
    assert!((step_area(&layout) - 4.34816).abs() < 1e-6);
    let column = flight.column().expect("the column");
    assert!((column.radius - 0.2).abs() < 1e-9);
    assert_eq!((column.outline.len(), column.outline[0]), (24, [0.0, 0.5]));
    // Once round, with a corner every 15 degrees.
    let line = layout.walking_line();
    assert_eq!((line.len(), line[6], line[24]), (25, [0.7, 0.7], [0.0; 2]));
}

#[test]
fn turn_and_angle_say_where_a_spiral_stair_ends_and_a_going_of_its_own_wins() {
    assert_eq!(austritt(&spiral(SpiralTurn::Left, 90.0)), [0.7, 0.7]);
    assert_eq!(austritt(&spiral(SpiralTurn::Right, 90.0)), [-0.7, 0.7]);
    assert_eq!(austritt(&spiral(SpiralTurn::Left, 450.0)), [0.7, 0.7]);
    // 15 treads a sixtieth of a turn each: a quarter.
    let shape = StairShape {
        going: Some(std::f64::consts::TAU * 0.7 / 60.0),
        ..spiral(SpiralTurn::Left, 360.0)
    };
    assert_eq!(austritt(&shape), [0.7, 0.7]);
}

#[test]
fn a_spiral_stair_that_cannot_be_built_says_what_it_needs() {
    let error = |change: &dyn Fn(&mut StairShape)| {
        let mut shape = spiral(SpiralTurn::Left, 360.0);
        change(&mut shape);
        StairLayout::of(&shape).expect_err("no layout")
    };
    let angle = |angle: f64| StairLayout::of(&spiral(SpiralTurn::Left, angle)).expect_err("none");
    assert_eq!(
        error(&|shape| shape.walking_line.push([1.0, 1.0])),
        StairLayoutError::SpiralPoints(3)
    );
    // Half the width and the least column of 0.05 m.
    assert_eq!(
        error(&|shape| shape.walking_line[1] = [0.0, 0.5]),
        StairLayoutError::SpiralRadius(0.55)
    );
    assert_eq!(
        error(&|shape| shape.walking_line[1] = [0.0, 0.0]),
        StairLayoutError::SamePoint(2)
    );
    // Two treads would be half a turn each.
    assert_eq!(
        error(&|shape| shape.riser_count = Some(3)),
        StairLayoutError::SpiralSteps(4)
    );
    assert_eq!(
        error(&|shape| shape.going = Some(2.2)),
        StairLayoutError::SpiralGoing(2.199)
    );
    // 5 mm at the column for each of 15 treads: 0.075 / 0.2 in radians.
    assert_eq!(angle(20.0), StairLayoutError::SpiralAngle(21.5));
    assert_eq!(
        angle(0.0),
        StairLayoutError::NotPositive("parameters.spiral.angle")
    );
}
