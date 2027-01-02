//! The validation after a change, made from that before it (#632), at Seam A (ADR 0001): it is
//! what validating all of the project gives, in the same order, for every fixture project, the
//! invalid ones too, and long random sequences of changes, and only the 3D Objects a change
//! concerns are checked again. A search that no reference in a record names has a test of its
//! own.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use project_kernel::{
    ChangeSource, ChangeStatus, IdRandom, IdScheme, ProjectChange, ProjectSnapshot,
    RecordReplacement, ValidationDiagnostic, ValidationReport, check_change,
    check_change_with_report, validate_project,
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
use every_dependency::Records;
use project_fixture::ProjectFixture;
use random_changes::{
    Random, Texts, anew, change, changed, has_doubled_ids, ids, projects_in, texts_in, texts_of,
};

/// What the sequences of [`assert_like_all_of_it`] checked: the 3D Objects again and all there
/// were, and the changes to or from a state with a doubled ID or with Validation Errors.
#[derive(Debug, Default)]
struct Counted {
    again: usize,
    all: usize,
    with_doubled_ids: usize,
    with_errors: usize,
    blocked: usize,
}

/// The report `after` is exactly that of validating all of `state`.
#[track_caller]
fn assert_like_validating_all(after: &ValidationReport, state: &ProjectSnapshot, change: &str) {
    let all = validate_project(state);
    assert_eq!(
        after.diagnostics(),
        all.diagnostics(),
        "the diagnostics after {change}"
    );
}

/// Runs `sequences` sequences of `steps` random changes of the project `original`: after each
/// the validation made from the one before, and that made from an earlier one, are the ones of
/// the whole project, and so is what the check of a change says.
fn assert_like_all_of_it(
    name: &str,
    original: &Texts,
    [sequences, steps]: [usize; 2],
    counted: &mut Counted,
) {
    let ids = ids(original);
    for sequence in 0..sequences {
        let mut random = Random(0x632 + sequence as u64 * 7919);
        let mut texts = original.clone();
        let mut state = anew(&texts);
        let mut report = validate_project(&state);
        let mut earlier = report.clone();
        let mut history = Vec::new();
        for step in 0..steps {
            for _ in 0..=random.below(2) {
                history.push(change(&mut random, &mut texts, original, &ids));
            }
            let mut after = changed(&state, &texts);
            // As the open project has it, which alone finds a Branch ID on `main`.
            if random.below(3) == 0 {
                history.push("being *Main*".to_string());
                after = after.with_id_scheme(IdScheme::Main);
            }
            let said = format!("{name}, sequence {sequence}: {history:#?}");
            let next = report.after(&after);
            assert_like_validating_all(&next, &after, &said);
            assert_like_validating_all(&earlier.after(&after), &after, &said);
            assert_same_check(
                &mut random,
                &after,
                &texts,
                original,
                &ids,
                &earlier,
                counted,
            );

            counted.again += next.checked_objects().count();
            counted.all += after.objects().len();
            counted.with_doubled_ids +=
                usize::from(has_doubled_ids(&state) || has_doubled_ids(&after));
            counted.with_errors += usize::from(!next.is_success());
            if step % 5 == 0 {
                earlier = report;
            }
            report = next;
            state = after;
        }
    }
}

/// The check of a random change on `state`, the project `texts`, gives the same with the
/// validation `known` of an earlier state as without it: „Löschen“, which any Validation Error
/// blocks, or „Records ersetzen“, which only a new one does.
fn assert_same_check(
    random: &mut Random,
    state: &ProjectSnapshot,
    texts: &Texts,
    original: &Texts,
    ids: &[String],
    known: &ValidationReport,
    counted: &mut Counted,
) {
    let next = if random.below(2) == 0 {
        ProjectChange::DeleteObjects(vec![random.of(ids).clone()])
    } else {
        let mut then = texts.clone();
        change(random, &mut then, original, ids);
        let replacements = then
            .iter()
            .filter(|(path, text)| texts.get(*path).is_some_and(|before| before != *text))
            .map(|(path, text)| RecordReplacement {
                path: PathBuf::from(path),
                text: text.clone(),
            });
        ProjectChange::ReplaceRecords(replacements.collect())
    };
    let checked = check_change_with_report(state, Some(known), &next, &ChangeSource::User);
    let expected = check_change(state, &next, &ChangeSource::User);
    match (checked, expected) {
        (Ok(checked), Ok(expected)) => {
            assert_eq!(checked.outcome(), expected.outcome(), "{next:?}");
            assert_eq!(
                checked.validations().count,
                expected.validations().count,
                "{next:?}"
            );
            counted.blocked += usize::from(checked.outcome().status() == ChangeStatus::Blocked);
        }
        (Err(error), Err(expected)) => assert_eq!(error.to_string(), expected.to_string()),
        (checked, expected) => panic!("{checked:?} instead of {expected:?} for {next:?}"),
    }
}

/// The texts of the project with every dependency, chains of hosts and walls that cross in a
/// third.
fn every_dependency() -> Texts {
    texts_of(&every_dependency::with_crossing(
        &every_dependency::with_chains(),
    ))
}

#[test]
fn random_changes_of_every_fixture_project_give_the_report_of_validating_all_of_it() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures");
    let mut projects = Vec::new();
    projects_in(&fixtures, &mut projects);
    projects.sort();
    assert!(projects.len() > 20, "{} projects", projects.len());

    let mut counted = Counted::default();
    for project in &projects {
        let name = project.strip_prefix(&fixtures).unwrap().to_string_lossy();
        assert_like_all_of_it(&name, &texts_in(project), [2, 20], &mut counted);
    }
    assert!(
        counted.with_doubled_ids > 0 && counted.with_errors > 0 && counted.blocked > 0,
        "{counted:?}"
    );
}

#[test]
fn random_changes_of_a_project_with_every_dependency_give_the_report_of_validating_all_of_it() {
    let mut counted = Counted::default();
    let texts = every_dependency();
    assert_like_all_of_it("every dependency", &texts, [60, 30], &mut counted);
    assert!(
        counted.with_doubled_ids > 0 && counted.with_errors > 0 && counted.blocked > 0,
        "{counted:?}"
    );
    // Otherwise it would hold for checking all of it each time.
    assert!(
        counted.again > 0 && counted.again < counted.all / 2,
        "{counted:?}"
    );
}

#[test]
fn random_changes_of_a_building_check_few_of_its_objects_again() {
    let fixture = ProjectFixture::empty_folder("Gebaeude");
    generator::generate(fixture.path(), generator::MIN_ELEMENTS).expect("it is generated");
    let mut counted = Counted::default();
    assert_like_all_of_it("building", &texts_in(fixture.path()), [4, 25], &mut counted);
    assert!(
        counted.again > 0 && counted.again < counted.all / 4,
        "{counted:?}"
    );
}

/// The IDs in the paths of `paths`, e.g. `wall-001` and `window-001`.
fn names<'p>(paths: impl Iterator<Item = &'p Path>) -> Vec<String> {
    paths
        .map(|path| {
            let name = match path.file_stem().unwrap().to_str().unwrap() {
                "object" => path.parent().unwrap().file_name().unwrap(),
                name => name.as_ref(),
            };
            name.to_str().unwrap().to_string()
        })
        .collect()
}

/// What `change` of the project `records` does to its validation.
struct Followed {
    /// The 3D Objects checked again, by the name of their file.
    again: Vec<String>,
    /// Those whose diagnostics are others now though their record is the same.
    without_a_change: Vec<String>,
}

fn after_change_of(mut records: Records, change: impl FnOnce(&mut Records)) -> Followed {
    let before = anew(&texts_of(&records));
    change(&mut records);
    let after = changed(&before, &texts_of(&records));
    follow(&before, &after)
}

fn follow(before: &ProjectSnapshot, after: &ProjectSnapshot) -> Followed {
    let report = validate_project(before);
    let next = report.after(after);
    assert_like_validating_all(&next, after, "the change");
    let of = |report: &ValidationReport, path: &Path| -> Vec<ValidationDiagnostic> {
        (report.diagnostics().iter())
            .filter(|diagnostic| diagnostic.path() == Some(path))
            .cloned()
            .collect()
    };
    let without_a_change = after
        .objects()
        .iter()
        .map(|object| object.record_path())
        .filter(|path| {
            let texts = [before, after].map(|state| state.record(path).map(|record| record.text()));
            texts[0] == texts[1] && of(&report, path) != of(&next, path)
        });
    Followed {
        without_a_change: names(without_a_change),
        again: names(next.checked_objects()),
    }
}

/// The project with every dependency after `change`: the check of `id` says something else then,
/// though its own record is the same.
#[track_caller]
fn assert_concerns(id: &str, records: Records, change: impl FnOnce(&mut Records)) {
    let followed = after_change_of(records, change);
    assert!(
        followed.without_a_change.contains(&id.to_string()),
        "the change says nothing else about {id}, only about {:?}",
        followed.without_a_change
    );
}

/// `records` with the window `id` in the wall `host`, `parameters` over those of `window-001`.
fn with_window(mut records: Records, id: &str, host: &str, parameters: Value) -> Records {
    let mut window = records["objects/wall-001/window-001.json"].clone();
    window["id"] = json!(id);
    window["references"] = json!({ "hostRef": host });
    let fields = window["parameters"].as_object_mut().unwrap();
    fields.extend(parameters.as_object().unwrap().clone());
    records.insert(format!("objects/{host}/{id}.json"), window);
    records
}

fn opening(center: f64, width: f64, height: f64) -> Value {
    json!({ "centerDistanceAlongHost": center, "width": width, "height": height })
}

fn parameters<'r>(records: &'r mut Records, path: &str) -> &'r mut Value {
    &mut records.get_mut(path).unwrap()["parameters"]
}

const WALL_1: &str = "objects/wall-001/object.json";
const WALL_2: &str = "objects/wall-002/object.json";
const WINDOW_1: &str = "objects/wall-001/window-001.json";
const WINDOW_2: &str = "objects/wall-001/window-002.json";

#[test]
fn a_change_of_one_wall_checks_only_what_looks_at_it() {
    let nothing = after_change_of(every_dependency::records(), |_| {});
    assert_eq!(nothing.again, Vec::<String>::new());
    // By itself on its Storey.
    let alone = after_change_of(every_dependency::records(), |records| {
        parameters(records, "objects/wall-004/object.json")["height"] = json!(2.6);
    });
    assert_eq!(alone.again, ["wall-004"]);
}

const STAIR: &str = "objects/stair-001/object.json";

/// A stair (#603) is wrong when its Top Storey no longer lies above its Base Storey or a Building
/// Material it names is gone, and looks at no other component.
#[test]
fn a_stair_is_checked_again_with_its_storeys_and_materials_and_with_nothing_else() {
    assert_concerns("stair-001", every_dependency::records(), |records| {
        records.get_mut("storeys.json").unwrap()["storeys"][1]["elevation"] = json!(-1.0);
    });
    assert_concerns("stair-001", every_dependency::records(), |records| {
        let materials = &mut records.get_mut("cad/building-materials.json").unwrap()["entries"];
        materials.as_array_mut().unwrap().remove(1);
    });
    let moved = after_change_of(every_dependency::records(), |records| {
        records.get_mut(STAIR).unwrap()["placement"]["walkingLine"] =
            json!([[20.0, 1.0], [24.2, 1.0]]);
    });
    assert_eq!(moved.again, ["stair-001"]);
    let wall = after_change_of(every_dependency::records(), |records| {
        parameters(records, WALL_2)["height"] = json!(2.6);
    });
    assert!(
        !wall.again.contains(&"stair-001".to_string()),
        "{:?}",
        wall.again
    );
}

/// No opening names the others in its wall; the one with the larger ID reports the overlap.
#[test]
fn an_opening_that_comes_over_another_in_its_wall_is_noticed_by_the_other() {
    assert_concerns("window-002", every_dependency::records(), |records| {
        parameters(records, WINDOW_1)["opening"] = opening(5.4, 1.0, 1.25);
    });
    assert_concerns("window-002", every_dependency::records(), |records| {
        *records = with_window(
            records.clone(),
            "window-000",
            "wall-001",
            json!({ "opening": opening(5.4, 1.0, 1.25) }),
        );
    });
    // From another wall into this one.
    let elsewhere = with_window(
        every_dependency::records(),
        "window-000",
        "wall-003",
        json!({ "opening": opening(5.4, 0.5, 1.25) }),
    );
    assert_concerns("window-002", elsewhere, |records| {
        records.get_mut("objects/wall-003/window-000.json").unwrap()["references"]["hostRef"] =
            json!("wall-001");
    });
}

/// Nor does a pocket door name the openings its pocket must not reach.
#[test]
fn an_opening_that_comes_over_the_pocket_of_a_door_is_noticed_by_the_door() {
    let [left, right] = [1.6, 3.4].map(|center| {
        let followed = after_change_of(every_dependency::records(), |records| {
            *records = with_window(
                records.clone(),
                "window-003",
                "wall-001",
                json!({ "opening": opening(center, 0.2, 1.25) }),
            );
        });
        followed.without_a_change.contains(&"door-001".to_string())
    });
    assert!(left != right, "the pocket is on one side: {left}, {right}");
}

/// The leg of a corner window lies in the wall round the corner, and only its host names that.
#[test]
fn the_leg_of_a_corner_window_is_noticed_by_the_openings_of_the_wall_round_the_corner() {
    let records = with_window(
        every_dependency::records(),
        "window-003",
        "wall-002",
        json!({ "opening": opening(0.6, 0.5, 1.25) }),
    );
    assert_concerns("window-003", records.clone(), |records| {
        let window = parameters(records, WINDOW_2).as_object_mut().unwrap();
        window.remove("corner");
    });
    assert_concerns("window-003", records.clone(), |records| {
        records.remove(WINDOW_2);
    });
    // One that comes was no answer of the search before.
    let mut without = records;
    let window = without.remove(WINDOW_2).unwrap();
    assert_concerns("window-003", without, |records| {
        records.insert(WINDOW_2.to_string(), window);
    });
}

/// Two corner windows whose legs meet in the wall between their walls: two connections away.
#[test]
fn the_leg_of_a_corner_window_is_noticed_by_that_from_the_other_end_of_its_wall() {
    let corner = |leg: f64| json!({ "end": "start", "legWidth": leg, "post": { "width": 0.1 } });
    let records = with_window(
        every_dependency::records(),
        "window-000",
        "wall-003",
        json!({ "opening": opening(0.5, 1.0, 1.25), "exteriorSide": "right", "corner": corner(0.8) }),
    );
    const OTHER: &str = "objects/wall-003/window-000.json";
    assert_concerns("window-002", records.clone(), |records| {
        parameters(records, OTHER)["corner"] = corner(3.9);
    });
    let mut without = records;
    let mut window = without.remove(OTHER).unwrap();
    window["parameters"]["corner"] = corner(3.9);
    assert_concerns("window-002", without, |records| {
        records.insert(OTHER.to_string(), window);
    });
}

/// An opening measured from the top of the slab below it does not name the slab: here the
/// window over the door reports that the door, risen with the slab, reaches into it.
#[test]
fn a_slab_below_an_opening_is_noticed_when_it_rises_comes_or_goes() {
    let over_the_door = with_window(
        every_dependency::records(),
        "window-003",
        "wall-001",
        json!({ "opening": opening(2.5, 0.5, 0.3), "sillHeight": 2.4 }),
    );
    const SLAB: &str = "objects/slab-001/object.json";
    let mut risen = over_the_door.clone();
    parameters(&mut risen, SLAB)["baseOffset"] = json!(0.8);
    let mut without = over_the_door.clone();
    without.remove(SLAB);

    assert_concerns("window-003", over_the_door, |records| {
        *records = risen.clone();
    });
    assert_concerns("window-003", without, |records| *records = risen.clone());
    assert_concerns("window-003", risen.clone(), |records| {
        records.remove(SLAB);
    });
    // On another Storey it is below no opening of this one.
    assert_concerns("window-003", risen, |records| {
        records.get_mut(SLAB).unwrap()["references"]["baseStorey"] = json!("storey-upper");
    });
}

#[test]
fn a_connected_wall_that_leaves_the_corner_or_goes_is_noticed() {
    // The first of the two reports ends that do not meet, a butting wall that it misses the
    // body of the other.
    assert_concerns("wall-001", every_dependency::records(), |records| {
        records.get_mut(WALL_2).unwrap()["placement"]["axis"] =
            json!([[7.0, 0.0, 0.0], [6.0, 4.0, 0.0]]);
    });
    let crossing = every_dependency::with_crossing(&every_dependency::records());
    assert_concerns("wall-011", crossing, |records| {
        records.get_mut("objects/wall-010/object.json").unwrap()["placement"]["axis"] =
            json!([[0.0, 51.0, 0.0], [10.0, 51.0, 0.0]]);
    });
    assert_concerns("wall-001", every_dependency::records(), |records| {
        records.remove(WALL_2);
    });
}

/// Of two 3D Objects with one ID the checks take the last, or the first: a second one that comes
/// or goes changes what the ID leads to.
#[test]
fn a_second_object_with_the_id_of_a_host_is_noticed() {
    let mut doubled = every_dependency::records();
    let mut slab = doubled["objects/slab-002/object.json"].clone();
    slab["id"] = json!("wall-001");
    doubled.insert("objects/zzz/object.json".to_string(), slab);

    assert_concerns("window-001", every_dependency::records(), |records| {
        *records = doubled.clone();
    });
    assert_concerns("window-001", doubled.clone(), |records| {
        records.remove("objects/zzz/object.json");
    });
    assert_concerns("window-001", doubled, |records| {
        records.get_mut("objects/zzz/object.json").unwrap()["id"] = json!("slab-009");
    });
}

const PART_FRAME: &str = "objects/wall-001/part-002.json";
const IN_STAIR: &str = "objects/stair-001/freeform-003.json";

/// What sits deep in a chain of hosts (ADR 0022) names only its own host, but its check asks for
/// all of the chain: whether it is a circle and in the folder of which Block its record belongs.
#[test]
fn a_change_anywhere_in_a_chain_of_hosts_is_noticed_by_what_sits_deep_in_it() {
    let host = |records: &mut Records, path: &str, id: &str| {
        records.get_mut(path).unwrap()["references"]["hostRef"] = json!(id);
    };
    let chains = every_dependency::with_chains;
    // `generic-002` in `freeform-002` in `part-002` in `window-002`, now of another wall.
    for id in ["part-002", "freeform-002", "generic-002"] {
        assert_concerns(id, chains(), |records| host(records, WINDOW_2, "wall-003"));
    }
    // A circle that closes, at the frame three hosts below the wall, and opens again.
    let mut circle = chains();
    host(&mut circle, PART_FRAME, "generic-002");
    for id in ["freeform-002", "generic-002"] {
        assert_concerns(id, chains(), |records| *records = circle.clone());
        assert_concerns(id, circle.clone(), |records| {
            host(records, PART_FRAME, "window-002");
        });
    }
}

/// A stair hosts like every other component (ADR 0022).
#[test]
fn what_sits_in_a_stair_notices_when_the_stair_goes_or_stands_in_another_component() {
    assert_concerns("freeform-003", every_dependency::with_chains(), |records| {
        records.remove(STAIR);
    });
    for id in ["freeform-003", "generic-003"] {
        assert_concerns(id, every_dependency::with_chains(), |records| {
            records.get_mut(STAIR).unwrap()["references"]["hostRef"] = json!("wall-002");
        });
    }
    assert_concerns("generic-003", every_dependency::with_chains(), |records| {
        records.get_mut(IN_STAIR).unwrap()["references"]["hostRef"] = json!("wall-001");
    });
    let wall = after_change_of(every_dependency::with_chains(), |records| {
        parameters(records, WALL_2)["height"] = json!(2.6);
    });
    for id in ["freeform-003", "generic-003"] {
        assert!(!wall.again.contains(&id.to_string()), "{:?}", wall.again);
    }
}

/// A promoted detail (#643) is wrong with what its host, the type of that and the other details
/// in the host say, and its host with what the detail says.
#[test]
fn a_promoted_detail_and_its_host_notice_changes_of_each_other() {
    let chains = every_dependency::with_chains;
    // The same detail a second time: the one with the larger ID reports it.
    let mut second = chains();
    let mut part = second[PART_FRAME].clone();
    part["id"] = json!("part-000");
    second.insert("objects/wall-001/part-000.json".to_string(), part);
    assert_concerns("part-002", chains(), |records| *records = second.clone());
    assert_concerns("part-002", second.clone(), |records| {
        records.remove("objects/wall-001/part-000.json");
    });
    assert_concerns("part-002", second, |records| {
        parameters(records, "objects/wall-001/part-000.json")["part"] = json!("glazing");
    });
    // The host has the values of the detail as well.
    assert_concerns("part-002", chains(), |records| {
        parameters(records, WINDOW_2)["frame"] = json!({ "width": 0.07 });
    });
    // With its type the host is an empty opening now, without a frame.
    let mut typed = chains();
    typed.get_mut(WINDOW_2).unwrap()["references"]["typeRef"] = json!("window-type-009");
    assert_concerns("part-002", typed, |records| {
        records.get_mut("cad/window-types.json").unwrap()["entries"][1]["values"] =
            json!({ "windowKind": "empty" });
    });
    // A Building Material the detail names is gone.
    assert_concerns("part-002", chains(), |records| {
        let materials = &mut records.get_mut("cad/building-materials.json").unwrap()["entries"];
        materials.as_array_mut().unwrap().remove(2);
    });
    // The wall is too thin for the pocket of the door with that leaf.
    assert_concerns("door-001", chains(), |records| {
        parameters(records, "objects/wall-001/part-003.json")["leaf"]["thickness"] = json!(0.5);
    });
}

#[test]
fn an_entity_a_reference_led_nowhere_to_is_noticed_when_it_comes() {
    for (path, id) in [
        ("cad/window-types.json", "window-001"),
        ("cad/door-types.json", "door-001"),
        ("cad/assemblies.json", "wall-001"),
        ("cad/building-materials.json", "wall-002"),
        ("cad/layers.json", "slab-002"),
        ("assets/asset-001/asset.json", "generic-001"),
        ("storeys.json", "freeform-001"),
        (WALL_1, "window-001"),
    ] {
        let mut records = every_dependency::records();
        let record = records.remove(path).unwrap();
        assert_concerns(id, records, |records| {
            records.insert(path.to_string(), record);
        });
    }
}

#[test]
fn a_change_of_a_type_an_assembly_the_settings_or_a_storey_is_noticed() {
    let records = every_dependency::records;
    // The wall is too thin for the pocket of the door.
    assert_concerns("door-001", records(), |records| {
        records.get_mut("cad/door-types.json").unwrap()["entries"][0]["values"]["leaf"]["thickness"] =
            json!(0.5);
    });
    assert_concerns("door-001", records(), |records| {
        records.get_mut("cad/assemblies.json").unwrap()["entries"][0]["layers"][0]["thickness"] =
            json!(0.05);
    });
    assert_concerns("door-001", records(), |records| {
        records.get_mut("project.json").unwrap()["settings"] = json!({ "pocketClearance": 0.3 });
    });
    assert_concerns("door-001", records(), |records| {
        records.get_mut("project.json").unwrap()["settings"] =
            json!({ "minimumDoorClearWidth": 1.5 });
    });
    // The Top Storey of the wall lies below its foot.
    assert_concerns("wall-001", records(), |records| {
        records.get_mut("storeys.json").unwrap()["storeys"][1]["elevation"] = json!(-3.0);
    });
}

/// The same records on `main` instead of nowhere: a Branch ID is an error then (#544).
#[test]
fn another_id_scheme_of_the_same_records_is_noticed() {
    let mut records = every_dependency::records();
    let mut wall = records["objects/wall-004/object.json"].clone();
    wall["id"] = json!("wall~DV-m23ynw");
    records.insert("objects/wall~DV-m23ynw/object.json".to_string(), wall);
    let state = anew(&texts_of(&records));
    let main = state.clone().with_id_scheme(IdScheme::Main);
    let branch = IdScheme::branch("DV", IdRandom::seeded(1)).expect("a Branch Code");
    let branch = state.with_id_scheme(branch);

    for (before, after) in [(&branch, &main), (&main, &branch)] {
        let followed = follow(before, after);
        let expected = BTreeSet::from(["wall~DV-m23ynw".to_string()]);
        assert_eq!(BTreeSet::from_iter(followed.without_a_change), expected);
    }
}
