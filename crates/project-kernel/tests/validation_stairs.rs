//! Validation Errors of the stair (`stair`, #603) at Seam A (ADR 0001): what is wrong with its
//! record is one sentence at its file.

use project_kernel::{ValidationSeverity, load_project, validate_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const STAIR: &str = include_str!("../../../fixtures/valid-stair/objects/stair-001/object.json");
const STOREYS: &str = include_str!("../../../fixtures/valid-stair/storeys.json");

/// The Validation Errors of the project with `stair-001` as `change` leaves its record.
fn errors(change: impl FnOnce(&mut Value)) -> Vec<String> {
    let mut stair: Value = serde_json::from_str(STAIR).unwrap();
    change(&mut stair);
    let fixture = ProjectFixture::empty_project();
    fixture.write("storeys.json", STOREYS);
    fixture.write("objects/stair-001/object.json", stair.to_string());
    let snapshot = load_project(fixture.path()).expect("the project loads");
    validate_project(&snapshot)
        .diagnostics_of(ValidationSeverity::Error)
        .map(|diagnostic| {
            assert_eq!(diagnostic.project_entity_id(), Some("stair-001"));
            diagnostic.message().to_string()
        })
        .collect()
}

/// The errors with `parameters.<key>` set to `value`, a key with dots in its objects.
fn with(key: &str, value: Value) -> Vec<String> {
    errors(|stair| {
        let mut place = &mut stair["parameters"];
        for key in key.split('.') {
            place = &mut place[key];
        }
        *place = value;
    })
}

#[test]
fn a_stair_with_only_its_place_is_valid() {
    let errors = errors(|stair| {
        stair.as_object_mut().unwrap().remove("parameters");
    });
    assert!(errors.is_empty(), "{errors:?}");
}

#[test]
fn the_walking_line_needs_two_points_apart() {
    let with_line = |line: Value| errors(|stair| stair["placement"]["walkingLine"] = line);
    let needed = "stair stair-001 placement.walkingLine must have at least two points [x, y]";
    assert_eq!(with_line(json!([[1.0, 2.0]])), [needed]);
    assert_eq!(with_line(json!([[1.0, 2.0], [4.0]])), [needed]);
    assert_eq!(with_line(Value::Null), [needed]);
    assert_eq!(
        errors(|stair| {
            stair.as_object_mut().unwrap().remove("placement");
        }),
        [needed]
    );
    assert_eq!(
        with_line(json!([[1.0, 2.0], [1.0, 2.0]])),
        ["stair stair-001 placement.walkingLine point 2 must not lie on the point before it"]
    );
}

#[test]
fn the_top_storey_lies_above_the_base_storey() {
    let above = "stair stair-001 must have a Top Storey above its Base Storey";
    let with_storeys = |base: &str, top: &str| {
        errors(|stair| {
            stair["references"] = json!({ "baseStorey": base, "topStorey": top });
        })
    };
    assert_eq!(with_storeys("storey-ground", "storey-ground"), [above]);
    assert_eq!(with_storeys("storey-upper", "storey-ground"), [above]);
    assert_eq!(
        errors(|stair| {
            stair["references"]
                .as_object_mut()
                .unwrap()
                .remove("topStorey");
        }),
        ["stair stair-001 must declare references.topStorey"]
    );
    // The offsets can take all of the height away.
    assert_eq!(
        with("baseOffset", json!(2.8)),
        ["stair stair-001 must end above its beginning, but its total height is 0 m"]
    );
}

#[test]
fn a_value_outside_its_bounds_or_of_another_kind_is_an_error() {
    for (key, value, message) in [
        (
            "width",
            json!(0.0),
            "parameters.width must be greater than zero",
        ),
        (
            "width",
            json!(-1.0),
            "parameters.width must be greater than zero",
        ),
        (
            "width",
            json!("breit"),
            "parameters.width must be a finite number",
        ),
        (
            "topOffset",
            json!("oben"),
            "parameters.topOffset must be a finite number",
        ),
        (
            "targetRiser",
            json!(0.0),
            "parameters.targetRiser must be greater than zero",
        ),
        (
            "tread.nosing",
            json!(-0.01),
            "parameters.tread.nosing must be of at least 0",
        ),
        (
            "riserCountOverride",
            json!(1),
            "parameters.riserCountOverride must be of at least 2",
        ),
        (
            "riserCountOverride",
            json!(15.5),
            "parameters.riserCountOverride must be a whole number",
        ),
        (
            "goingOverride",
            json!(0.0),
            "parameters.goingOverride must be greater than zero",
        ),
        (
            "construction",
            json!("holm"),
            "parameters.construction must be one of solid, stringer",
        ),
        (
            "handrail.enabled",
            json!("ja"),
            "parameters.handrail.enabled must be true or false",
        ),
        (
            "tread.materialRef",
            json!("material-404"),
            "parameters.tread.materialRef references missing Building Material material-404",
        ),
        (
            "handrail.profileRef",
            json!("profile-001"),
            "parameters.handrail.profileRef references missing Profile profile-001",
        ),
        (
            "form",
            json!("wendel"),
            "parameters.form must be one of landing, winder, spiral",
        ),
    ] {
        assert_eq!(with(key, value), [format!("stair stair-001 {message}")]);
    }
}

#[test]
fn an_override_the_stair_cannot_have_is_an_error() {
    assert_eq!(
        errors(|stair| {
            stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]]);
            stair["parameters"]["riserCountOverride"] = json!(2);
        }),
        ["stair stair-001 parameters.riserCountOverride must be at least 3 with its landings"]
    );
    assert_eq!(
        errors(|stair| {
            stair["parameters"]["riserMode"] = json!("stepRule");
            stair["parameters"]["goingOverride"] = json!(0.63);
        }),
        [
            "stair stair-001 parameters.goingOverride must be less than parameters.stepRule, which is two risers and one going"
        ]
    );
}

#[test]
fn a_step_thicker_than_its_riser_or_its_going_is_an_error() {
    // Risers of 0.175 m and a going of 0.28 m.
    assert_eq!(
        with("tread.thickness", json!(0.175)),
        [
            "stair stair-001 parameters.tread.thickness must be less than the riser height of 0.175 m"
        ]
    );
    assert_eq!(
        with("riser.thickness", json!(0.3)),
        ["stair stair-001 parameters.riser.thickness must be less than the going of 0.28 m"]
    );
    assert!(with("tread.thickness", json!(0.17)).is_empty());
    let open = errors(|stair| {
        stair["parameters"]["riser"] = json!({ "closed": false, "thickness": 0.3 });
    });
    assert!(open.is_empty(), "open risers have no thickness: {open:?}");
}

#[test]
fn stringers_that_leave_no_width_for_the_steps_are_an_error() {
    let with_stringer = |construction: &str, side: &str, thickness: f64| {
        errors(|stair| {
            stair["parameters"]["construction"] = json!(construction);
            stair["parameters"]["stringer"] = json!({ "side": side, "thickness": thickness });
        })
    };
    // The stair is 1 m wide.
    assert_eq!(
        with_stringer("stringer", "both", 0.5),
        ["stair stair-001 parameters.stringer.thickness must be less than the half width of 0.5 m"]
    );
    assert_eq!(
        with_stringer("stringer", "left", 1.0),
        ["stair stair-001 parameters.stringer.thickness must be less than the width of 1 m"]
    );
    assert!(with_stringer("stringer", "both", 0.49).is_empty());
    assert!(with_stringer("stringer", "right", 0.5).is_empty());
    assert!(with_stringer("solid", "both", 0.5).is_empty());
}

#[test]
fn a_handrail_without_room_in_the_width_is_an_error() {
    let with_handrail = |enabled: bool, side: &str, offset: f64| {
        errors(|stair| {
            stair["parameters"]["handrail"] =
                json!({ "enabled": enabled, "side": side, "wallOffset": offset });
        })
    };
    // The stair is 1 m wide, the handrail 0.042 m.
    assert_eq!(
        with_handrail(true, "both", 0.458),
        [
            "stair stair-001 parameters.handrail.wallOffset must be less than the half width without the handrail of 0.458 m"
        ]
    );
    assert_eq!(
        with_handrail(true, "right", 0.958),
        [
            "stair stair-001 parameters.handrail.wallOffset must be less than the width without the handrail of 0.958 m"
        ]
    );
    assert!(with_handrail(true, "both", 0.45).is_empty());
    assert!(with_handrail(true, "left", 0.95).is_empty());
    assert!(with_handrail(true, "both", 0.0).is_empty());
    assert!(with_handrail(false, "both", 0.6).is_empty());
}

#[test]
fn a_handrail_on_the_steps_or_stringers_is_an_error() {
    let with_height = |height: f64, change: &dyn Fn(&mut Value)| {
        errors(|stair| {
            stair["parameters"]["handrail"] = json!({ "enabled": true, "height": height });
            change(&mut stair["parameters"]);
        })
    };
    let needed = |height: &str, below: &str| {
        [format!(
            "stair stair-001 parameters.handrail.height must be at least {height} m to clear the {below}"
        )]
    };
    // Upright it is 0.042 × √(1 + 0.625²) = 0.049528 m thick.
    assert_eq!(with_height(0.049, &|_| {}), needed("0.05", "steps"));
    assert!(with_height(0.05, &|_| {}).is_empty());
    // Stringers of 0.3 m reach 0.053762 m above the front edges of the steps (see `stair_body.rs`
    // of the geometry), but only below a handrail that is as close to the edge.
    let stringers = |offset: f64, side: &'static str| {
        move |parameters: &mut Value| {
            parameters["construction"] = json!("stringer");
            parameters["stringer"] = json!({ "side": side });
            parameters["handrail"]["side"] = json!("left");
            parameters["handrail"]["wallOffset"] = json!(offset);
        }
    };
    assert_eq!(
        with_height(0.1, &stringers(0.02, "both")),
        needed("0.104", "stringers")
    );
    assert!(with_height(0.104, &stringers(0.02, "both")).is_empty());
    assert!(with_height(0.1, &stringers(0.05, "both")).is_empty());
    assert!(with_height(0.1, &stringers(0.02, "right")).is_empty());
    // At an inner corner the post of the stringer ends 0.175 + 0.01875 m higher.
    let round_a_corner = errors(|stair| {
        stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [2.46, 0.0], [2.46, 2.46]]);
        stair["parameters"]["handrail"] = json!({ "enabled": true, "height": 0.29 });
        stringers(0.02, "both")(&mut stair["parameters"]);
    });
    assert_eq!(round_a_corner, needed("0.298", "stringers"));
}

#[test]
fn a_walking_line_without_room_for_its_landings_is_an_error() {
    let with_line = |line: Value| errors(|stair| stair["placement"]["walkingLine"] = line);
    assert_eq!(
        with_line(json!([[0.0, 0.0], [0.4, 0.0], [0.4, 3.0]])),
        [
            "stair stair-001 placement.walkingLine is too short after point 1 for the landings of its width"
        ]
    );
    assert_eq!(
        with("landing.length", json!(0.5)),
        Vec::<String>::new(),
        "a straight stair has no landing"
    );
    assert_eq!(
        errors(|stair| {
            stair["placement"]["walkingLine"] = json!([[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]]);
            stair["parameters"]["landing"] = json!({ "length": 0.5 });
        }),
        [
            "stair stair-001 parameters.landing.length must be at least 1 m for the turns of its Walking Line"
        ]
    );
}

#[test]
fn a_walking_line_without_room_for_its_winders_is_an_error() {
    let with_line = |line: Value| {
        errors(|stair| {
            stair["placement"]["walkingLine"] = line;
            stair["parameters"]["form"] = json!("winder");
        })
    };
    assert!(with_line(json!([[0.0, 0.0], [2.5, 0.0], [2.5, 2.5]])).is_empty());
    assert_eq!(
        with_line(json!([[0.0, 0.0], [0.7, 0.0], [0.7, 4.0]])),
        [
            "stair stair-001 placement.walkingLine must be at least 0.735 m long after point 1 for the winders at its turns"
        ]
    );
    assert_eq!(
        with_line(json!([[0.0, 0.0], [0.7, 0.0], [0.7, 0.7]])),
        [
            "stair stair-001 must have a going of more than 0.1 m, which its winders keep on their narrow side, but has 0.093333333 m"
        ]
    );
}

#[test]
fn a_spiral_stair_that_cannot_be_built_is_an_error() {
    let with_spiral = |line: Value, parameters: Value| {
        errors(|stair| {
            stair["placement"]["walkingLine"] = line;
            stair["parameters"] = parameters;
            stair["parameters"]["form"] = json!("spiral");
        })
    };
    let round = || json!([[0.0, 0.0], [0.0, 0.7]]);
    let first = |errors: Vec<String>, start: &str| {
        let [error] = errors.as_slice() else {
            panic!("one error: {errors:?}");
        };
        let start = format!("stair stair-001 {start}");
        assert!(error.starts_with(&start), "{error} is not {start}");
    };
    assert!(with_spiral(round(), json!({})).is_empty());
    first(
        with_spiral(json!([[0.0, 0.0], [3.0, 0.0], [3.0, 3.0]]), json!({})),
        "placement.walkingLine of a spiral stair must have exactly two points",
    );
    first(
        with_spiral(round(), json!({ "spiral": { "angle": 0.0 } })),
        "parameters.spiral.angle must be greater than zero",
    );
    // The handrail on the left stands beside the column.
    let rail = |side: &str, offset: f64, angle: f64| {
        json!({
            "handrail": { "enabled": true, "side": side, "wallOffset": offset },
            "spiral": { "angle": angle }
        })
    };
    first(
        with_spiral(round(), rail("left", 0.0, 360.0)),
        "parameters.handrail.wallOffset must be at least 0.01 m to clear the column",
    );
    assert!(with_spiral(round(), rail("right", 0.0, 360.0)).is_empty());
    // A riser of 0.175 m every 80 degrees: 0.788 m a turn, less than the handrail needs.
    first(
        with_spiral(round(), rail("both", 0.05, 1200.0)),
        "parameters.spiral.angle leaves 0.788 m of height for a full turn, but the stair itself takes up 1.473 m",
    );
    assert!(with_spiral(round(), rail("both", 0.05, 540.0)).is_empty());
}
