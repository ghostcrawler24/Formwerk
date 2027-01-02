//! The state and the derived model after a change, made from those before it and the changed
//! Project Records (#631), at Seam A (ADR 0001): both are what loading the project and
//! deriving all of it give, for every fixture project and long random sequences of changes,
//! and only the components a change concerns are derived again. The Change Summary since a state
//! some changes before, of which only the records that differ are compared (#629), is the one of
//! comparing every entity.

use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::path::Path;

use project_kernel::{
    DerivedModel, OpeningCorner, ProjectSnapshot, summarize_checked_change,
    summarize_project_change, validate_project,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/every_dependency.rs"]
mod every_dependency;
#[path = "../examples/generate_project/generator.rs"]
mod generator;
#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
#[path = "../../../tests/support/random_changes.rs"]
mod random_changes;
use project_fixture::ProjectFixture;
use random_changes::{
    Random, Texts, anew, change, changed, has_doubled_ids, ids, projects_in, texts_in, texts_of,
};

/// `state` has the records of `expected`, everything read from them and the same lookups.
#[track_caller]
fn assert_same_state(state: &ProjectSnapshot, expected: &ProjectSnapshot, change: &str) {
    assert!(state.has_records_of(expected), "the records after {change}");
    for (record, other) in state.records().iter().zip(expected.records()) {
        assert_eq!(record.json(), other.json(), "after {change}");
    }
    assert_eq!(state.project_metadata(), expected.project_metadata());
    assert_eq!(state.storeys(), expected.storeys(), "after {change}");
    assert_eq!(state.assets(), expected.assets(), "after {change}");
    assert_eq!(state.objects(), expected.objects(), "after {change}");
    assert_eq!(state.views(), expected.views(), "after {change}");
    assert_eq!(state.annotation_objects(), expected.annotation_objects());
    assert_eq!(state.view_overrides(), expected.view_overrides());
    assert_eq!(state.provenance_logs(), expected.provenance_logs());
    assert_eq!(state.cad_attributes(), expected.cad_attributes());
    assert_eq!(state.comment_threads(), expected.comment_threads());
    assert_eq!(state.notes(), expected.notes());
    assert_eq!(state.index(), expected.index(), "after {change}");
    for entity in expected.index().entities() {
        let id = entity.id();
        assert_eq!(state.first_storey(id), expected.first_storey(id));
        assert_eq!(state.first_object(id), expected.first_object(id));
        assert_eq!(state.last_object(id), expected.last_object(id));
        assert_eq!(state.cad_attribute(id), expected.cad_attribute(id));
        let hosted: Vec<_> = state.objects_hosted_by([id]).collect();
        let expected: Vec<_> = expected.objects_hosted_by([id]).collect();
        assert_eq!(hosted, expected, "hosted by {id} after {change}");
    }
}

/// The components of `model` by ID and cache key; of a corner window with that of its second
/// leg.
fn keys(model: &DerivedModel) -> BTreeSet<(String, String)> {
    let legs = model
        .openings()
        .iter()
        .filter_map(|opening| opening.corner().and_then(OpeningCorner::leg));
    (model.walls().iter().map(|wall| wall.metadata()))
        .chain(model.slabs().iter().map(|slab| slab.metadata()))
        .chain(model.stairs().iter().map(|stair| stair.metadata()))
        .chain(model.openings().iter().map(|opening| opening.metadata()))
        .chain(legs.map(|leg| leg.metadata()))
        .map(|metadata| {
            let id = metadata.project_entity_id().to_string();
            (id, metadata.cache_key().to_string())
        })
        .collect()
}

/// What the sequences of [`assert_like_all_of_it`] derived after the changes between two states
/// without a doubled ID, for which nothing is taken over: the components again, and all there
/// were.
#[derive(Debug, Default)]
struct Counted {
    changes: usize,
    again: usize,
    all: usize,
    with_doubled_ids: usize,
}

/// Runs `sequences` sequences of `steps` random changes of the project `original`: after each
/// the state and its derived model made from those before are the ones made of all records.
fn assert_like_all_of_it(
    name: &str,
    original: &Texts,
    [sequences, steps]: [usize; 2],
    counted: &mut Counted,
) {
    let ids = ids(original);
    for sequence in 0..sequences {
        let mut random = Random(0x631 + sequence as u64 * 7919);
        let mut texts = original.clone();
        let mut state = anew(&texts);
        let mut model = DerivedModel::of(&state);
        let mut history = Vec::new();
        // The last commit, as it were: every few steps the state then.
        let mut committed = anew(&texts);
        let mut committed_report = OnceCell::new();
        for step in 0..steps {
            for _ in 0..=random.below(2) {
                history.push(change(&mut random, &mut texts, original, &ids));
            }
            let change = format!("{name}, sequence {sequence}: {history:#?}");
            let after = changed(&state, &texts);
            let expected = anew(&texts);
            assert_same_state(&after, &expected, &change);
            let report = validate_project(&after);
            let (summary, _) =
                summarize_checked_change(&committed, &committed_report, &after, &report);
            assert_eq!(
                summary,
                summarize_project_change(&committed, &expected),
                "since the last commit after {change}"
            );
            if step % 7 == 6 {
                committed = after.clone();
                committed_report = OnceCell::new();
            }

            let derived = model.after(&state, &after);
            let all = DerivedModel::of(&expected);
            assert!(
                derived.model() == &all,
                "another model than all of it derived after {change}\n{:?}",
                keys(derived.model())
                    .symmetric_difference(&keys(&all))
                    .collect::<Vec<_>>()
            );
            // What is new or has another key was derived.
            let before = keys(&model);
            for (id, _) in keys(&all).difference(&before) {
                assert!(
                    derived.components().contains(id),
                    "{id} is as before after {change}"
                );
            }
            if has_doubled_ids(&state) || has_doubled_ids(&after) {
                counted.with_doubled_ids += 1;
            } else {
                counted.changes += 1;
                counted.again += derived.components().len();
                counted.all += all.walls().len()
                    + all.slabs().len()
                    + all.stairs().len()
                    + all.openings().len();
            }
            model = derived.into_model();
            state = after;
        }
    }
}

/// The texts of [`every_dependency::with_chains`] with walls that cross in a third.
fn every_dependency() -> Texts {
    texts_of(&every_dependency::with_crossing(
        &every_dependency::with_chains(),
    ))
}

#[test]
fn random_changes_of_every_fixture_project_give_the_model_of_deriving_all_of_it() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut projects = Vec::new();
    projects_in(&fixtures, &mut projects);
    projects.sort();
    assert!(projects.len() > 20, "{} projects", projects.len());

    for project in &projects {
        let name = project.strip_prefix(&fixtures).unwrap().to_string_lossy();
        assert_like_all_of_it(&name, &texts_in(project), [2, 20], &mut Counted::default());
    }
}

#[test]
fn random_changes_of_a_project_with_every_dependency_give_the_model_of_deriving_all_of_it() {
    let mut counted = Counted::default();
    assert_like_all_of_it(
        "every dependency",
        &every_dependency(),
        [60, 30],
        &mut counted,
    );
    // Otherwise it would hold for deriving all of it each time.
    assert!(
        counted.again > 0 && counted.again < counted.all / 2,
        "{counted:?}"
    );
}

#[test]
fn random_changes_of_a_building_derive_few_of_its_components_again() {
    let fixture = ProjectFixture::empty_folder("Gebaeude");
    generator::generate(fixture.path(), generator::MIN_ELEMENTS).expect("it is generated");
    let mut counted = Counted::default();
    assert_like_all_of_it("building", &texts_in(fixture.path()), [4, 25], &mut counted);
    assert!(
        counted.again > 0 && counted.again < counted.all / 4,
        "{counted:?}"
    );
}

/// The IDs of the components derived again after `change` of the project with every
/// dependency.
fn derived_after(change: impl FnOnce(&mut every_dependency::Records)) -> Vec<String> {
    derived_after_in(every_dependency::records(), change)
}

/// The same for the project with the Project Records `records`.
fn derived_after_in(
    mut records: every_dependency::Records,
    change: impl FnOnce(&mut every_dependency::Records),
) -> Vec<String> {
    let before = anew(&texts_of(&records));
    change(&mut records);
    let after = changed(&before, &texts_of(&records));
    let derived = DerivedModel::of(&before).after(&before, &after);
    assert!(derived.model() == &DerivedModel::of(&after));
    let mut components = derived.components().to_vec();
    components.sort();
    components
}

#[test]
fn moving_a_wall_derives_only_it_and_what_follows_its_shape_again() {
    // By itself on its Storey.
    assert_eq!(
        derived_after(|records| {
            records.get_mut("objects/wall-004/object.json").unwrap()["placement"]["axis"] =
                json!([[50.0, 1.0, 3.0], [54.0, 1.0, 3.0]]);
        }),
        ["wall-004"]
    );
    // In a corner with `wall-002`; what `wall-002` is joined to at its other end, `wall-001`
    // with `window-002` over the corner, does not follow it (#633).
    assert_eq!(
        derived_after(|records| {
            records.get_mut("objects/wall-003/object.json").unwrap()["placement"]["axis"] =
                json!([[6.0, 4.0, 0.0], [12.0, 5.0, 0.0]]);
        }),
        ["wall-002", "wall-003"]
    );
    assert_eq!(derived_after(|_| {}), Vec::<String>::new());
}

/// Two walls that end on the body of a third are cut against each other where they overlap in it
/// (#209), and neither names the other.
#[test]
fn a_wall_that_comes_to_cross_another_in_a_third_or_leaves_it_derives_the_other_again() {
    let records = every_dependency::with_crossing(&every_dependency::records());
    let move_to = |x: f64| {
        move |records: &mut every_dependency::Records| {
            records.get_mut("objects/wall-013/object.json").unwrap()["placement"]["axis"] =
                json!([[x, 47.0, 0.0], [x, 50.0, 0.0]]);
        }
    };
    let mut crossing = records.clone();
    move_to(3.0)(&mut crossing);

    let all_four = ["wall-010", "wall-011", "wall-012", "wall-013"];
    assert_eq!(derived_after_in(records, move_to(3.0)), all_four);
    assert_eq!(derived_after_in(crossing, move_to(8.0)), all_four);
}

#[test]
fn a_change_of_the_project_settings_a_material_or_an_assembly_derives_what_depends_on_it() {
    // Only a pocket door reads the clearance, and its wall has the hole.
    assert_eq!(
        derived_after(|records| {
            records.get_mut("project.json").unwrap()["settings"] =
                json!({ "pocketClearance": 0.02 });
        }),
        ["door-001", "wall-001"]
    );
    // `material-002` is that of `wall-002` and of the slabs; `wall-001` meets `slab-001`.
    let of_material = derived_after(|records| {
        records.get_mut("cad/building-materials.json").unwrap()["entries"][1]["priority"] =
            json!(700);
    });
    assert!(!of_material.contains(&"wall-004".to_string()));
    for id in ["slab-001", "slab-002", "wall-001", "wall-002", "wall-003"] {
        assert!(
            of_material.contains(&id.to_string()),
            "{id}: {of_material:?}"
        );
    }
    let of_assembly = derived_after(|records| {
        records.get_mut("cad/assemblies.json").unwrap()["entries"][0]["layers"][0]["thickness"] =
            json!(0.5);
    });
    for id in ["wall-003", "wall-004", "slab-002"] {
        assert!(
            !of_assembly.contains(&id.to_string()),
            "{id}: {of_assembly:?}"
        );
    }
    assert!(of_assembly.contains(&"wall-001".to_string()));
    // Nothing refers to it.
    assert_eq!(
        derived_after(|records| {
            records.get_mut("cad/building-materials.json").unwrap()["entries"][3]["priority"] =
                json!(700);
        }),
        Vec::<String>::new()
    );
}

/// Each promoted detail shapes its window or door, and with it the wall (#643); of the corner
/// window also the wall of its second leg.
#[test]
fn a_change_of_a_promoted_detail_derives_its_opening_and_the_walls_around_it() {
    let records = every_dependency::with_chains();
    let of = |path: &'static str, change: fn(&mut Value)| {
        derived_after_in(records.clone(), move |records| {
            change(records.get_mut(path).unwrap());
        })
    };
    assert_eq!(
        of("objects/wall-001/part-001.json", |part| {
            part["parameters"]["sillExterior"]["projection"] = json!(0.07);
        }),
        ["wall-001", "window-001"]
    );
    assert_eq!(
        of("objects/wall-001/part-002.json", |part| {
            part["parameters"]["frame"]["depth"] = json!(0.1);
        }),
        ["wall-001", "wall-002", "window-002"]
    );
    assert_eq!(
        of("objects/wall-001/part-003.json", |part| {
            part["parameters"]["leaf"]["thickness"] = json!(0.06);
        }),
        ["door-001", "wall-001"]
    );
    // What sits in a detail shapes nothing.
    for path in [
        "objects/wall-001/freeform-002.json",
        "objects/wall-001/generic-002.json",
    ] {
        assert_eq!(
            of(path, |nested| nested["name"] = json!("Griff")),
            Vec::<String>::new()
        );
    }
}

/// No record of an opening or a wall names the `part` in it, so only a search finds a new one.
/// The search of the wall finds it too, so whoever names the wall comes along, as with a new
/// opening; the walls apart do not.
#[test]
fn a_detail_that_is_promoted_taken_back_or_moved_derives_its_opening_and_the_walls_around_it() {
    let records = every_dependency::with_chains();
    let [first, second] = ["part-001", "part-002"].map(|id| format!("objects/wall-001/{id}.json"));
    let mut without = records.clone();
    let (sill, frame) = (
        without.remove(&first).unwrap(),
        without.remove(&second).unwrap(),
    );
    let add = |path: &str, part: &Value| {
        let (path, part) = (path.to_string(), part.clone());
        derived_after_in(without.clone(), move |records| {
            records.insert(path, part);
        })
    };
    let assert_derived = |derived: Vec<String>, around: &[&str]| {
        for id in around {
            assert!(derived.contains(&id.to_string()), "{id}: {derived:?}");
        }
        for id in ["wall-004", "slab-002"] {
            assert!(!derived.contains(&id.to_string()), "{id}: {derived:?}");
        }
    };
    let of_corner_window = ["wall-001", "wall-002", "window-002"];
    assert_derived(add(&first, &sill), &["wall-001", "window-001"]);
    assert_derived(add(&second, &frame), &of_corner_window);
    assert_derived(
        derived_after_in(records.clone(), |records| {
            records.remove(&second);
        }),
        &of_corner_window,
    );
    assert_derived(
        derived_after_in(records, |records| {
            records.get_mut(&first).unwrap()["references"]["hostRef"] = json!("window-002");
        }),
        &["wall-001", "wall-002", "window-001", "window-002"],
    );
}

/// A window in a slab or a stair is a Validation Error, but it is in the cache key like in that of
/// a wall (#640), and nothing but its own record names the two together. So they are derived again
/// when it comes into them, by another host or as a new record, also through a component between.
#[test]
fn an_opening_that_comes_into_a_slab_or_a_stair_or_leaves_it_derives_it_again() {
    const WINDOW: &str = "objects/wall-001/window-001.json";
    for host in ["slab-002", "stair-001"] {
        let hosted_by = |id: &'static str| {
            move |records: &mut every_dependency::Records| {
                records.get_mut(WINDOW).unwrap()["references"]["hostRef"] = json!(id);
            }
        };
        let mut inside = every_dependency::records();
        hosted_by(host)(&mut inside);
        let window = inside[WINDOW].clone();
        let mut without = inside.clone();
        without.remove(WINDOW);
        let mut nested = window.clone();
        nested["id"] = json!("window-003");
        nested["references"]["hostRef"] = json!("window-001");

        for (what, derived) in [
            ("moved in", derived_after(hosted_by(host))),
            (
                "moved out",
                derived_after_in(inside.clone(), hosted_by("wall-001")),
            ),
            (
                "new",
                derived_after_in(without, |records| {
                    records.insert(WINDOW.to_string(), window.clone());
                }),
            ),
            (
                "new in the window in it",
                derived_after_in(inside.clone(), |records| {
                    records.insert("objects/wall-001/window-003.json".to_string(), nested);
                }),
            ),
            (
                "deleted",
                derived_after_in(inside, |records| {
                    records.remove(WINDOW);
                }),
            ),
        ] {
            assert!(
                derived.contains(&host.to_string()),
                "{what}, {host}: {derived:?}"
            );
        }
    }
}

const STAIR: &str = "objects/stair-001/object.json";

/// A stair (#603) reaches from its Base Storey to its Top Storey, and nothing meets it.
#[test]
fn a_stair_is_derived_again_with_its_storeys_and_materials_and_with_nothing_else() {
    let mut on_other_storeys = every_dependency::records();
    let storeys = on_other_storeys.get_mut("storeys.json").unwrap()["storeys"]
        .as_array_mut()
        .unwrap();
    // With a height of its own, `storey-upper` stays as it is when `storey-top` moves.
    storeys[1]["height"] = json!(3.0);
    storeys.push(json!({ "id": "storey-top", "name": "DG", "elevation": 6.0 }));
    let references = &mut on_other_storeys.get_mut(STAIR).unwrap()["references"];
    *references = json!({ "baseStorey": "storey-upper", "topStorey": "storey-top" });
    assert_eq!(
        derived_after_in(on_other_storeys, |records| {
            records.get_mut("storeys.json").unwrap()["storeys"][2]["elevation"] = json!(5.8);
        }),
        ["stair-001"]
    );
    assert_eq!(
        derived_after(|records| {
            records.get_mut(STAIR).unwrap()["placement"]["walkingLine"] =
                json!([[20.0, 1.0], [24.2, 1.0]]);
        }),
        ["stair-001"]
    );
    // The Surface of `material-002`, that of its treads.
    let of_surface = derived_after(|records| {
        records.get_mut("cad/building-materials.json").unwrap()["entries"][1]["surfaceRef"] =
            json!("surface-009");
    });
    assert!(
        of_surface.contains(&"stair-001".to_string()),
        "{of_surface:?}"
    );
    let of_wall = derived_after(|records| {
        records.get_mut("objects/wall-001/object.json").unwrap()["placement"]["axis"] =
            json!([[0.0, 0.5, 0.0], [6.0, 0.0, 0.0]]);
    });
    assert!(!of_wall.contains(&"stair-001".to_string()), "{of_wall:?}");
}

/// The record of a winder stair may still name the Building Material of a landing. The stair has
/// none, so it depends on no Surface of it, as its cache key says.
#[test]
fn a_stair_does_not_depend_on_the_material_of_a_part_it_does_not_have() {
    let mut records = every_dependency::records();
    let parameters = &mut records.get_mut(STAIR).unwrap()["parameters"];
    parameters["form"] = json!("winder");
    parameters["landing"] = json!({ "materialRef": "material-009" });

    let derived = derived_after_in(records, |records| {
        records.get_mut("cad/building-materials.json").unwrap()["entries"][3]["surfaceRef"] =
            json!("surface-001");
    });

    assert_eq!(derived, Vec::<String>::new());
}

/// Only walls are left out of it.
#[test]
fn a_model_with_some_walls_left_out_keeps_its_stairs() {
    let model = DerivedModel::of(&anew(&every_dependency()));

    let some = model.with_walls(|wall| wall.entity_id() != "wall-004");

    assert_eq!(some.stairs().len(), 1);
    assert_eq!(some.stairs(), model.stairs());
}

#[test]
fn an_entity_a_reference_led_nowhere_to_is_noticed_when_it_comes() {
    let mut records = every_dependency::records();
    let types = records.remove("cad/window-types.json").unwrap();
    let before = anew(&texts_of(&records));
    records.insert("cad/window-types.json".to_string(), types);
    let after = changed(&before, &texts_of(&records));

    let derived = DerivedModel::of(&before).after(&before, &after);

    assert!(derived.model() == &DerivedModel::of(&after));
    let mut components = derived.components().to_vec();
    components.sort();
    assert_eq!(components, ["wall-001", "window-001"]);
}

/// A model of only some walls belongs to no state, so nothing is taken from it.
#[test]
fn after_a_model_with_some_walls_left_out_all_is_derived() {
    let state = anew(&every_dependency());
    let some = DerivedModel::of(&state).with_walls(|wall| wall.entity_id() != "wall-004");

    let derived = some.after(&state, &state);

    assert!(derived.model() == &DerivedModel::of(&state));
}
