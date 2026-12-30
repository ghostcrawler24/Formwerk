//! The state and the derived model after a change, made from those before it and the changed
//! Project Records (#631), at Seam A (ADR 0001): both are what loading the project and
//! deriving all of it give, for every fixture project and long random sequences of changes,
//! and only the components a change concerns are derived again.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use project_kernel::{DerivedModel, OpeningCorner, ProjectSnapshot, load_project};
use serde_json::{Value, json};

#[path = "../../../tests/support/every_dependency.rs"]
mod every_dependency;
#[path = "../examples/generate_project/generator.rs"]
mod generator;
#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

/// The texts of the Project Records of a state by their path.
type Texts = BTreeMap<String, String>;

/// The folder of the states made in memory; it does not exist.
const FOLDER: &str = "Musterhaus";

/// The state of `texts` with nothing of a state before it.
fn anew(texts: &Texts) -> ProjectSnapshot {
    let texts: Vec<_> = texts
        .iter()
        .map(|(path, text)| (PathBuf::from(path), Some(text.clone())))
        .collect();
    ProjectSnapshot::empty(FOLDER).as_loaded_from(FOLDER, &texts)
}

/// The state of `texts` made from the state `before` and the records that differ.
fn changed(before: &ProjectSnapshot, texts: &Texts) -> ProjectSnapshot {
    let gone = before
        .records()
        .iter()
        .map(|record| record.relative_path())
        .filter(|path| !texts.contains_key(path.to_str().unwrap()))
        .map(|path| (path.to_path_buf(), None));
    let written = texts
        .iter()
        .filter(|(path, text)| {
            before.record(path).map(|record| record.text()) != Some(text.as_str())
        })
        .map(|(path, text)| (PathBuf::from(path), Some(text.clone())));
    let changes: Vec<_> = gone.chain(written).collect();
    before.as_loaded_from(FOLDER, &changes)
}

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
        .chain(model.openings().iter().map(|opening| opening.metadata()))
        .chain(legs.map(|leg| leg.metadata()))
        .map(|metadata| {
            let id = metadata.project_entity_id().to_string();
            (id, metadata.cache_key().to_string())
        })
        .collect()
}

/// Pseudo-random numbers, the same in every run (xorshift64*).
struct Random(u64);

impl Random {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 33) as usize % end
    }

    fn of<'t, T>(&mut self, items: &'t [T]) -> &'t T {
        &items[self.below(items.len())]
    }
}

/// The strings of `json` that `is_wanted`, or its numbers, to change one of them.
fn leaves<'j>(json: &'j mut Value, is_wanted: &dyn Fn(&Value) -> bool) -> Vec<&'j mut Value> {
    match json {
        Value::Array(items) => items
            .iter_mut()
            .flat_map(|item| leaves(item, is_wanted))
            .collect(),
        Value::Object(fields) => fields
            .iter_mut()
            .flat_map(|(_, field)| leaves(field, is_wanted))
            .collect(),
        leaf if is_wanted(leaf) => vec![leaf],
        _ => Vec::new(),
    }
}

/// Every ID in `texts`, of an object, a Storey, an entry or the project, and one nothing has.
fn ids(texts: &Texts) -> Vec<String> {
    let mut ids = BTreeSet::from(["nothing-001".to_string()]);
    for json in texts
        .values()
        .filter_map(|text| serde_json::from_str::<Value>(text).ok())
    {
        let entries = ["entries", "storeys"]
            .into_iter()
            .filter_map(|key| json[key].as_array())
            .flatten();
        ids.extend(
            entries
                .chain([&json])
                .filter_map(|entity| Some(entity["id"].as_str()?.to_string())),
        );
    }
    ids.into_iter().collect()
}

/// Changes something at random in the project `texts`, which began as `original`, and says
/// what. The IDs are those of `original`, so that a reference also leads to what was deleted.
fn change(random: &mut Random, texts: &mut Texts, original: &Texts, ids: &[String]) -> String {
    let paths: Vec<String> = texts.keys().cloned().collect();
    let objects: Vec<String> = paths
        .iter()
        .filter(|path| path.starts_with("objects/"))
        .cloned()
        .collect();
    let some_path = |random: &mut Random| {
        if objects.is_empty() || random.below(3) == 0 {
            random.of(&paths).clone()
        } else {
            random.of(&objects).clone()
        }
    };
    let kind = random.below(16);
    match kind {
        // A record goes.
        0 if !objects.is_empty() => {
            let path = random.of(&objects);
            texts.remove(path);
            return format!("deleting {path}");
        }
        // One comes back, or is again as it was.
        1 | 2 => {
            let all: Vec<&String> = original.keys().collect();
            let path = *random.of(&all);
            texts.insert(path.clone(), original[path].clone());
            return format!("restoring {path}");
        }
        // A copy of a component, sometimes with the same ID, before or after the others.
        3 if !objects.is_empty() => {
            let from = random.of(&objects);
            let Ok(mut json) = serde_json::from_str::<Value>(&texts[from]) else {
                return "nothing".to_string();
            };
            let number = random.below(4);
            if random.below(3) > 0 {
                let kind = json["type"].as_str().unwrap_or("other").to_string();
                json["id"] = json!(format!("{kind}-90{number}"));
            }
            let folder = random.of(&["aaa", "wall-001", "zzz"]);
            let to = format!("objects/{folder}/copy-{number}.json");
            texts.insert(to.clone(), json.to_string());
            return format!("copying {from} to {to}");
        }
        // A file that is no JSON any more.
        4 if random.below(3) == 0 => {
            let path = some_path(random);
            texts.insert(path.clone(), "{".to_string());
            return format!("breaking {path}");
        }
        _ => {}
    }
    let path = some_path(random);
    let Ok(mut json) = serde_json::from_str::<Value>(&texts[&path]) else {
        return "nothing".to_string();
    };
    let what = match kind {
        // Another number, e.g. a coordinate, a thickness, an elevation.
        5..=8 => {
            let by = *random.of(&[-1.0, -0.3, 0.05, 0.1, 0.5, 2.0]);
            let mut numbers = leaves(&mut json, &Value::is_f64);
            if numbers.is_empty() {
                return "nothing".to_string();
            }
            let at = random.below(numbers.len());
            let number = numbers[at].as_f64().unwrap() + by;
            *numbers[at] = json!(number);
            format!("number {at} by {by}")
        }
        // A reference that leads elsewhere, or another ID.
        9..=11 => {
            let is_id = |leaf: &Value| {
                let text = leaf.as_str();
                text.is_some_and(|text| ids.iter().any(|id| id == text))
            };
            let mut references = leaves(&mut json, &is_id);
            if references.is_empty() {
                return "nothing".to_string();
            }
            let at = random.below(references.len());
            let id = random.of(ids);
            *references[at] = json!(id);
            format!("reference {at} to {id}")
        }
        // An entry of a list goes, or the first one comes last.
        12 => {
            let Some(entries) = ["entries", "storeys"]
                .into_iter()
                .find(|key| json[*key].as_array().is_some_and(|list| !list.is_empty()))
                .and_then(|key| json[key].as_array_mut())
            else {
                return "nothing".to_string();
            };
            let entry = entries.remove(random.below(entries.len()));
            if random.below(2) == 0 {
                entries.push(entry);
            }
            "an entry".to_string()
        }
        // A field gets a value that brings another component or entry into play.
        _ => {
            let id = random.of(ids).clone();
            let end = *random.of(&["start", "end"]);
            let other = *random.of(&["start", "end", "body"]);
            let (field, value) = match random.below(15) {
                0 | 1 => ("/parameters/heightReference", json!("slabTop")),
                2 => (
                    "/parameters/corner",
                    json!({ "end": end, "legWidth": 0.8, "post": null }),
                ),
                3 | 4 => (
                    "/references/connections",
                    json!({ end: [{ "wallRef": id, "end": other }] }),
                ),
                5 => ("/references/typeRef", json!(id)),
                6 => ("/references/hostRef", json!(id)),
                7 => ("/references/topStorey", json!(id)),
                8 => ("/parameters/materialRef", json!(id)),
                9 => ("/parameters/assemblyRef", json!(id)),
                10 => (
                    "/settings",
                    json!({ "pocketClearance": random.below(5) as f64 / 100.0 }),
                ),
                // Another detail, also one its host does not have, and a role its kind has not.
                11 => (
                    "/parameters/part",
                    json!(random.of(&["frame", "glazing", "sill-exterior", "leaf"])),
                ),
                12 => ("/role", json!(random.of(&["block", "subblock"]))),
                13 => ("/entries/0/visible", json!(random.below(2) == 0)),
                _ => ("/entries/0/intersectionGroup", json!(random.below(3))),
            };
            let (parent, key) = field.rsplit_once('/').unwrap();
            match json.pointer_mut(parent).and_then(Value::as_object_mut) {
                Some(parent) => parent.insert(key.to_string(), value.clone()),
                None => return "nothing".to_string(),
            };
            format!("{field} = {value}")
        }
    };
    texts.insert(path.clone(), json.to_string());
    format!("{what} in {path}")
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

/// Whether two 3D Objects of `state` have the same ID.
fn has_doubled_ids(state: &ProjectSnapshot) -> bool {
    let ids: BTreeSet<&str> = state.objects().iter().map(|object| object.id()).collect();
    ids.len() < state.objects().len()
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
        for _ in 0..steps {
            for _ in 0..=random.below(2) {
                history.push(change(&mut random, &mut texts, original, &ids));
            }
            let change = format!("{name}, sequence {sequence}: {history:#?}");
            let after = changed(&state, &texts);
            let expected = anew(&texts);
            assert_same_state(&after, &expected, &change);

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
                counted.all += all.walls().len() + all.slabs().len() + all.openings().len();
            }
            model = derived.into_model();
            state = after;
        }
    }
}

/// The texts of the project in `folder`.
fn texts_in(folder: &Path) -> Texts {
    load_project(folder)
        .unwrap()
        .records()
        .iter()
        .map(|record| {
            let path = record.relative_path().to_str().unwrap();
            (path.to_string(), record.text().to_string())
        })
        .collect()
}

/// Every folder with a `project.json` in `folder` and the folders below it.
fn projects_in(folder: &Path, projects: &mut Vec<PathBuf>) {
    if folder.join("project.json").is_file() {
        projects.push(folder.to_path_buf());
        return;
    }
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            projects_in(&path, projects);
        }
    }
}

/// The texts of `records`.
fn texts_of(records: &every_dependency::Records) -> Texts {
    records
        .iter()
        .map(|(path, json)| (path.clone(), json.to_string()))
        .collect()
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
    // In a corner with `wall-002`, in which the second leg of `window-002` of `wall-001` lies.
    assert_eq!(
        derived_after(|records| {
            records.get_mut("objects/wall-003/object.json").unwrap()["placement"]["axis"] =
                json!([[6.0, 4.0, 0.0], [12.0, 5.0, 0.0]]);
        }),
        ["wall-001", "wall-002", "wall-003", "window-002"]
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
