//! The migration of the projects from before the Views (#579) at Seam A (ADR 0001): with
//! `fixtures/valid-two-storeys/`, which has neither Views nor the files of the Umbau-Filters and
//! Modellansichtsoptionen, and Views in the old format (`viewType` `plan`) written beside it. The
//! branches of a project are states in folders of their own here; the commits are at Seam B
//! (`application-orchestrator/tests/view_migration.rs`).

use std::path::Path;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangedRecord, MergeInfo, MergeSession, ParameterSetting,
    ParameterValue, ProjectChange, ProjectSnapshot, StoreyEntry, ValidationSeverity, ViewIds,
    apply_change, load_project, migrate_views, migrate_views_in_folder, needs_view_migration,
    renovation_filters, validate_project, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const FILTERS: &str = "cad/renovation-filters.json";
const OPTIONS: &str = "cad/model-view-options.json";
const COUNTERS: &str = "id-counters.json";
const GROUND: &str = "views/view-001/view.json";
const UPPER: &str = "views/view-002/view.json";

#[test]
fn every_storey_gets_its_view_and_the_project_the_supplied_entries() {
    let project = old_project();
    assert!(needs_view_migration(&load(&project)));

    let renamed = migrate_main(&project);

    assert_eq!(renamed, NONE);
    assert_eq!(
        text(&project, GROUND).as_deref(),
        Some(
            r#"{
  "id": "view-001",
  "recordSchemaVersion": 1,
  "type": "view",
  "viewType": "floorPlan",
  "name": "Ground Storey",
  "storeyRef": "storey-ground"
}
"#
        )
    );
    assert_eq!(json_of(&project, UPPER)["storeyRef"], "storey-upper");
    let filters = json_of(&project, FILTERS)["entries"].clone();
    assert_eq!(filters.as_array().unwrap().len(), 10);
    assert_eq!(filters[0]["id"], "renovation-filter-001");
    assert_eq!(
        filters[0]["demolish"],
        json!({ "visible": true }),
        "drawn as before"
    );
    assert_eq!(filters[1]["demolish"]["color"], "#ffcc00");
    assert_eq!(filters[9]["name"], "Alle · SIA-Farben");
    assert_eq!(
        ids_of(&project, OPTIONS),
        ["model-view-options-001", "model-view-options-002"]
    );
    let counters = json_of(&project, COUNTERS)["counters"].clone();
    assert_eq!(counters["view"], 2);
    assert_eq!(counters["renovation-filter"], 10);
    assert_eq!(counters["model-view-options"], 2);
    assert_eq!(errors(&project), NONE);
}

#[test]
fn a_migrated_project_needs_nothing_more() {
    let project = old_project();
    migrate_main(&project);
    let state = load(&project);

    assert!(!needs_view_migration(&state));
    assert_eq!(
        migrate_views(&state, &ViewIds::of(&[&state], &[]), None).1,
        []
    );
    assert!(migrate_views_in_folder(&state).unwrap().is_none());
}

/// `dependencies.storeyRefs` becomes `storeyRef`, `display` a Saved View; the View keeps its ID,
/// its name, its other fields, its Annotation Object and its View Override.
#[test]
fn a_view_in_the_old_format_becomes_the_floor_plan_and_its_display_a_saved_view() {
    let project = old_project();
    write_old_view(&project, "view-ground-plan", "storey-ground", "wireframe");

    let renamed = migrate_main(&project);

    assert_eq!(renamed, NONE);
    assert_eq!(
        json_of(&project, "views/view-ground-plan/view.json"),
        json!({
            "id": "view-ground-plan", "recordSchemaVersion": 1, "type": "view",
            "name": "Plan view-ground-plan", "viewType": "floorPlan",
            "storeyRef": "storey-ground",
            "dependencies": { "objectRefs": ["wall-001"] }, "blatt": "A3"
        })
    );
    assert_eq!(
        text(&project, "saved-views/saved-view-ground-plan.json").as_deref(),
        Some(
            r#"{
  "id": "saved-view-ground-plan",
  "recordSchemaVersion": 1,
  "type": "savedView",
  "name": "Plan view-ground-plan",
  "viewRef": "view-ground-plan",
  "scale": 100,
  "display": {
    "style": "wireframe"
  }
}
"#
        )
    );
    assert!(
        text(
            &project,
            &annotation("view-ground-plan", "view-ground-plan")
        )
        .is_some()
    );
    assert_eq!(json_of(&project, GROUND)["storeyRef"], "storey-upper");
    assert!(!needs_view_migration(&load(&project)));
    assert_eq!(errors(&project), NONE);
}

/// An earlier Formwerk took any `style`. One no View is drawn in is left out, so that the standard
/// counts; the rest of `display` stays, and without any there is no Saved View.
#[test]
fn a_style_no_view_is_drawn_in_becomes_the_standard() {
    let project = old_project();
    write_old_view(&project, "view-ground-plan", "storey-ground", "shaded");
    write_old_view(&project, "view-upper-plan", "storey-upper", "shaded");
    let path = "views/view-upper-plan/view.json";
    let mut upper = json_of(&project, path);
    upper["display"]["hinweis"] = json!("Kunde");
    project.write(path, upper.to_string());

    migrate_main(&project);

    assert_eq!(
        text(&project, "saved-views/saved-view-ground-plan.json"),
        None
    );
    assert_eq!(
        json_of(&project, "saved-views/saved-view-upper-plan.json")["display"],
        json!({ "hinweis": "Kunde" })
    );
    assert!(!needs_view_migration(&load(&project)));
    assert_eq!(errors(&project), NONE);
}

/// `lineWeight` of a View Override was never drawn and is a Validation Error now (#591): `heavy`
/// becomes the pen of that weight, but not over a pen the override names; any other goes.
#[test]
fn the_line_weight_of_an_old_view_override_becomes_a_pen() {
    let project = old_project();
    project.write(
        "cad/pen-sets.json",
        include_str!("../../../fixtures/valid-multilayer-joints/cad/pen-sets.json"),
    );
    write_old_view(&project, "view-ground-plan", "storey-ground", "wireframe");
    write_old_view(&project, "view-upper-plan", "storey-upper", "wireframe");
    let ground = "views/view-ground-plan/overrides/override-view-ground-plan.json";
    let upper = "views/view-upper-plan/overrides/override-view-upper-plan.json";
    let with_parameters = |path: &str, parameters: Value| {
        let mut json = json_of(&project, path);
        json["parameters"] = parameters;
        project.write(path, json.to_string());
    };
    let cases = [
        (json!({ "lineWeight": "heavy" }), json!({ "pen": 4 })),
        (
            json!({ "lineWeight": "heavy", "pen": 2 }),
            json!({ "pen": 2 }),
        ),
        (
            json!({ "lineWeight": "light", "color": "#ff0000" }),
            json!({ "color": "#ff0000" }),
        ),
    ];
    for (before, after) in cases {
        with_parameters(ground, before.clone());
        with_parameters(upper, before.clone());
        assert!(needs_view_migration(&load(&project)), "{before}");

        migrate_main(&project);

        assert_eq!(json_of(&project, ground)["parameters"], after);
        assert_eq!(json_of(&project, upper)["parameters"], after);
        assert!(!needs_view_migration(&load(&project)), "{before}");
        assert_eq!(errors(&project), NONE);
    }
}

/// The first View of a Storey becomes its floor plan; the others stay, but for their `display`.
#[test]
fn a_second_old_view_and_one_without_a_storey_lose_nothing() {
    let project = old_project();
    write_old_view(&project, "view-a", "storey-ground", "hiddenLine");
    write_old_view(&project, "view-b", "storey-ground", "wireframe");
    write_old_view(&project, "view-c", "storey-gone", "wireframe");

    migrate_main(&project);

    let state = load(&project);
    assert_eq!(
        state.floor_plan_view("storey-ground").unwrap().id(),
        "view-a"
    );
    for id in ["view-b", "view-c"] {
        let view = json_of(&project, &format!("views/{id}/view.json"));
        assert_eq!(view["viewType"], "plan", "{id}");
        assert!(view["dependencies"]["storeyRefs"].is_array(), "{id}");
        assert!(view.get("display").is_none(), "{id}");
        let saved = json_of(&project, &format!("saved-views/saved-{id}.json"));
        assert_eq!(saved["display"], json!({ "style": "wireframe" }));
        assert_eq!(saved["viewRef"], id);
    }
    assert!(!needs_view_migration(&state));
}

/// `main` gives the View of a Storey its ID: the old one of the branch moves there with its
/// Annotation Object and its View Override, and one that has the ID already makes room.
#[test]
fn an_old_view_of_a_branch_takes_the_id_main_has() {
    let main = old_project();
    let branch = copy_of(&main);
    write_old_view(&branch, "view-002", "storey-ground", "wireframe");
    write_old_view(&branch, "view-001", "storey-upper", "hiddenLine");

    let renamed = migrate_branch(&main, &branch, "DV");

    assert_eq!(renamed, ["view-001 → view-002", "view-002 → view-001"]);
    assert_eq!(json_of(&branch, GROUND)["storeyRef"], "storey-ground");
    assert_eq!(json_of(&branch, GROUND)["name"], "Plan view-002");
    assert_eq!(json_of(&branch, UPPER)["name"], "Plan view-001");
    let note = json_of(&branch, &annotation("view-001", "view-002"));
    assert_eq!(note["references"]["viewRef"], "view-001");
    assert_eq!(note["parameters"]["text"], "Plan view-002");
    let path = "views/view-001/overrides/override-view-002.json";
    assert_eq!(json_of(&branch, path)["references"]["viewRef"], "view-001");
    let state = load(&branch);
    let saved: Vec<_> = state
        .saved_views()
        .iter()
        .map(|saved| (saved.view_reference().unwrap(), saved.display_style()))
        .collect();
    assert_eq!(saved.len(), 2);
    assert!(saved.contains(&("view-001", Some("wireframe"))));
    assert!(saved.contains(&("view-002", Some("hiddenLine"))));
    assert_eq!(errors(&branch), NONE);
}

#[test]
fn a_storey_of_main_has_its_view_in_every_branch_and_one_of_a_branch_a_branch_id() {
    let main = old_project();
    let branch = copy_of(&main);
    change_storeys(&branch, |storeys| {
        storeys.remove(0);
        storeys.push(json!({ "id": "storey~DV-7f3k9q", "name": "Dach", "elevation": 6.0 }));
        storeys.push(json!({ "id": "storey-attic", "name": "Estrich", "elevation": 9.0 }));
    });
    let other = copy_of(&branch);
    let states = [load(&main), load(&branch), load(&other)];
    let [main_state, dv, ab] = &states;
    let ids = ViewIds::of(&[main_state], &[("AB", ab), ("DV", dv)]);

    // On two computers, which give the IDs each for itself.
    let again = ViewIds::of(&[main_state], &[("AB", ab), ("DV", dv)]);
    for (state, code) in [(ab, "AB"), (dv, "DV")] {
        assert_eq!(
            migrate_views(state, &ids, Some(code)),
            migrate_views(state, &again, Some(code))
        );
    }
    apply(&branch, &migrate_views(dv, &ids, Some("DV")).1);
    apply(&other, &migrate_views(ab, &ids, Some("AB")).1);

    let views = |fixture: &ProjectFixture| -> Vec<(String, String)> {
        let state = load(fixture);
        let view = |id: &str| state.floor_plan_view(id).unwrap().id().to_string();
        state
            .storeys()
            .iter()
            .map(|storey| (storey.id().to_string(), view(storey.id())))
            .collect()
    };
    let of_branch = views(&branch);
    assert_eq!(of_branch, views(&other), "the same Storeys, the same Views");
    assert_eq!(of_branch[0].1, "view-002", "as on main");
    assert_eq!(of_branch[1].1, "view~DV-7f3k9q");
    assert!(of_branch[2].1.starts_with("view~AB-"), "{of_branch:?}");
    assert_eq!(json_of(&branch, COUNTERS)["counters"]["view"], 2);
}

/// „Geschosse ändern“ in a project from before gave only the new Storey a View.
#[test]
fn a_partly_migrated_project_gets_only_what_it_lacks() {
    let project = old_project();
    let storeys = [
        ("storey-ground", "Ground Storey", 0.0),
        ("storey-upper", "Upper Storey", 3.0),
    ];
    let mut entries: Vec<StoreyEntry> = storeys
        .iter()
        .map(|(id, name, elevation)| StoreyEntry {
            id: Some(id.to_string()),
            name: name.to_string(),
            elevation: *elevation,
            height: 3.0,
        })
        .collect();
    entries.push(StoreyEntry {
        id: None,
        name: "Dach".to_string(),
        elevation: 6.0,
        height: 3.0,
    });
    apply_change(project.path(), &ProjectChange::ChangeStoreys(entries)).unwrap();
    let roof = text(&project, GROUND).unwrap();
    assert!(roof.contains("Dach"));

    migrate_main(&project);

    assert_eq!(text(&project, GROUND), Some(roof));
    assert_eq!(json_of(&project, UPPER)["storeyRef"], "storey-ground");
    assert_eq!(
        json_of(&project, "views/view-003/view.json")["storeyRef"],
        "storey-upper"
    );
    assert_eq!(errors(&project), NONE);
}

/// #587: the file an earlier change wrote has the first three filters only.
#[test]
fn the_filters_of_an_old_file_are_completed_without_touching_changed_ones() {
    let project = old_project();
    change_filter(
        &project,
        CadAttributeEdit::Change {
            id: "renovation-filter-001".to_string(),
            settings: vec![setting("name", "Mein Filter")],
        },
    );
    change_filter(
        &project,
        CadAttributeEdit::Delete {
            id: "renovation-filter-003".to_string(),
        },
    );
    change_filter(
        &project,
        CadAttributeEdit::Create {
            kind: CadAttributeKind::RenovationFilter,
            settings: vec![setting("name", "Eigener")],
        },
    );
    let before = json_of(&project, FILTERS)["entries"].clone();
    assert_eq!(before.as_array().unwrap().len(), 3);

    migrate_main(&project);

    let after = json_of(&project, FILTERS)["entries"].clone();
    assert_eq!(after[0], before[0], "a changed one");
    assert_eq!(after[1]["existing"]["color"], "#000000", "an unchanged one");
    assert_eq!(after[2], before[2], "an own one");
    assert_eq!(after.as_array().unwrap().len(), 10);
    assert_eq!(after[3]["id"], "renovation-filter-005");
    assert_eq!(after[3]["name"], "Alle · Graustufen");
    assert!(!needs_view_migration(&load(&project)));

    // One deleted afterwards does not come back.
    change_filter(
        &project,
        CadAttributeEdit::Delete {
            id: "renovation-filter-005".to_string(),
        },
    );
    assert!(!needs_view_migration(&load(&project)));
}

#[test]
fn a_file_that_cannot_be_read_stays_as_it_is() {
    let project = old_project();
    project.write(FILTERS, "{ kaputt");
    project.write(GROUND, "{ kaputt");

    migrate_main(&project);

    assert_eq!(text(&project, FILTERS).as_deref(), Some("{ kaputt"));
    assert_eq!(text(&project, GROUND).as_deref(), Some("{ kaputt"));
    assert_eq!(json_of(&project, UPPER)["storeyRef"], "storey-ground");
    let state = load(&project);
    assert_eq!(
        migrate_views(&state, &ViewIds::of(&[&state], &[]), None).1,
        []
    );
}

/// The common state is from before: what one branch renamed after the migration is a change, and
/// not a View both created.
#[test]
fn a_storey_renamed_in_a_branch_from_before_merges_with_its_view() {
    let base = old_project();
    let main = copy_of(&base);
    let branch = copy_of(&base);
    change_storeys(&branch, |storeys| storeys[0]["name"] = json!("Erdgeschoss"));
    migrate_branch(&base, &branch, "DV");
    migrate_main(&main);

    merge(&base, &main, &branch, "variante");

    assert_eq!(json_of(&main, GROUND)["name"], "Erdgeschoss");
    assert_eq!(load(&main).views().len(), 2);
    assert_eq!(errors(&main), NONE);
}

/// #586 and #588: one branch changed a supplied entry, which wrote the file; the other only
/// created the file with an entry of its own.
#[test]
fn supplied_entries_two_branches_wrote_into_a_file_of_their_own_merge() {
    for migrated in [true, false] {
        let base = old_project();
        let main = copy_of(&base);
        let branch = copy_of(&base);
        change_filter(
            &main,
            CadAttributeEdit::Change {
                id: "renovation-filter-001".to_string(),
                settings: vec![setting("name", "Alles")],
            },
        );
        change_filter(
            &main,
            CadAttributeEdit::Change {
                id: "model-view-options-002".to_string(),
                settings: vec![setting("name", "Klein")],
            },
        );
        for kind in [
            CadAttributeKind::RenovationFilter,
            CadAttributeKind::ModelViewOptions,
        ] {
            change_filter(
                &branch,
                CadAttributeEdit::Create {
                    kind,
                    settings: vec![setting("name", "Variante")],
                },
            );
            // A branch gives its own IDs.
            let path = kind.record_path();
            let id = ids_of(&branch, path).pop().unwrap();
            let own = format!("{}~DV-7f3k9q", kind.id_prefix());
            branch.write(path, text(&branch, path).unwrap().replace(&id, &own));
        }
        if migrated {
            migrate_branch(&main, &branch, "DV");
            migrate_main(&main);
        }

        merge(&base, &main, &branch, "variante");

        let names: Vec<String> = renovation_filters(&load(&main))
            .iter()
            .map(|filter| filter.name().to_string())
            .collect();
        assert_eq!(names.len(), 11, "{names:?}");
        assert_eq!(names[0], "Alles");
        assert!(names.contains(&"Variante".to_string()));
        let options = json_of(&main, OPTIONS)["entries"].clone();
        assert_eq!(options.as_array().unwrap().len(), 3);
        assert_eq!(options[1]["name"], "Klein");
    }
}

/// A branch nobody migrated comes later, e.g. by a Pull: it takes nothing away that the target
/// got, and its change of a Storey comes along.
#[test]
fn a_branch_from_before_that_arrives_later_merges_into_a_migrated_one() {
    let base = old_project();
    write_old_view(&base, "view-ground-plan", "storey-ground", "wireframe");
    let main = copy_of(&base);
    let branch = copy_of(&base);
    change_storeys(&branch, |storeys| {
        storeys[1]["name"] = json!("Obergeschoss");
        storeys.push(json!({ "id": "storey~DV-7f3k9q", "name": "Dach", "elevation": 6.0 }));
    });
    migrate_main(&main);

    merge(&base, &main, &branch, "variante");

    let state = load(&main);
    assert_eq!(json_of(&main, GROUND)["name"], "Obergeschoss");
    assert_eq!(
        state.floor_plan_view("storey-ground").unwrap().id(),
        "view-ground-plan"
    );
    assert_eq!(state.saved_views().len(), 1);
    assert_eq!(ids_of(&main, FILTERS).len(), 10);
    assert!(needs_view_migration(&state), "the new Storey is next");
    migrate_main(&main);
    assert_eq!(load(&main).views().len(), 3);
    assert_eq!(errors(&main), NONE);
}

/// What a branch deleted after the migration stays deleted, although the common state never had
/// it.
#[test]
fn a_supplied_filter_deleted_in_a_branch_stays_deleted() {
    let base = old_project();
    let main = copy_of(&base);
    let branch = copy_of(&base);
    migrate_branch(&base, &branch, "DV");
    migrate_main(&main);
    change_filter(
        &branch,
        CadAttributeEdit::Delete {
            id: "renovation-filter-009".to_string(),
        },
    );

    merge(&base, &main, &branch, "variante");

    assert_eq!(ids_of(&main, FILTERS).len(), 9);
}

/// Two computers whose `main` differed gave one Storey two Views: it keeps the one of `main`, with
/// what belongs to the other.
#[test]
fn a_storey_with_another_view_on_each_side_keeps_one() {
    let base = old_project();
    let local = copy_of(&base);
    let remote = copy_of(&base);
    change_storeys(&remote, |storeys| storeys.swap(0, 1));
    migrate_main(&local);
    migrate_main(&remote);
    write_annotation(&local, "view-001");
    assert_eq!(json_of(&local, GROUND)["storeyRef"], "storey-ground");
    assert_eq!(json_of(&remote, GROUND)["storeyRef"], "storey-upper");

    let moved = merge(&base, &local, &remote, "origin/main");

    assert_eq!(moved, ["view-001 → view-002", "view-002 → view-001"]);
    let state = load(&local);
    assert_eq!(state.views().len(), 2);
    assert_eq!(json_of(&local, GROUND)["storeyRef"], "storey-upper");
    assert_eq!(json_of(&local, UPPER)["storeyRef"], "storey-ground");
    assert_eq!(
        json_of(&local, &annotation("view-002", "view-001"))["references"]["viewRef"],
        "view-002"
    );
    assert_eq!(text(&local, &annotation("view-001", "view-001")), None);
    assert_eq!(errors(&local), NONE);
}

/// A Storey that arrived in `main` is the same in the branch that still has its Branch ID.
#[test]
fn a_storey_with_the_branch_id_of_one_in_main_gets_the_view_of_main() {
    let main = old_project();
    let branch = copy_of(&main);
    change_storeys(&main, |storeys| {
        storeys.push(json!({
            "id": "storey-003", "branchId": "storey~DV-7f3k9q", "name": "Dach", "elevation": 6.0
        }));
    });
    change_storeys(&branch, |storeys| {
        storeys.push(json!({ "id": "storey~DV-7f3k9q", "name": "Dach", "elevation": 6.0 }));
    });

    migrate_branch(&main, &branch, "DV");

    assert_eq!(
        load(&branch)
            .floor_plan_view("storey~DV-7f3k9q")
            .unwrap()
            .id(),
        "view-003"
    );
}

#[test]
fn a_project_without_a_commit_is_migrated_in_its_folder() {
    let project = old_project();

    let after = migrate_views_in_folder(&load(&project)).unwrap().unwrap();

    assert!(after.has_records_of(&load(&project)));
    assert!(!needs_view_migration(&after));
}

const NONE: [&str; 0] = [];

/// The project of `fixtures/valid-two-storeys/` with the Storeys `storey-ground` and
/// `storey-upper`, without Views.
fn old_project() -> ProjectFixture {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/valid-two-storeys");
    let project = ProjectFixture::empty_folder("Musterhaus");
    for record in load_project(folder).unwrap().records() {
        let path = record.relative_path().to_str().unwrap().replace('\\', "/");
        project.write(&path, record.text());
    }
    project
}

fn copy_of(fixture: &ProjectFixture) -> ProjectFixture {
    let copy = ProjectFixture::empty_folder("Musterhaus");
    for (path, text) in fixture.files() {
        copy.write(&path, text);
    }
    copy
}

fn load(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).unwrap()
}

/// Migrates `project` as `main`; „alt → neu“ of every View with another ID.
fn migrate_main(project: &ProjectFixture) -> Vec<String> {
    let state = load(project);
    let (renamed, records) = migrate_views(&state, &ViewIds::of(&[&state], &[]), None);
    apply(project, &records);
    arrows(renamed)
}

/// Migrates `branch` with the Branch Code `code` beside `main`, which stays as it is.
fn migrate_branch(main: &ProjectFixture, branch: &ProjectFixture, code: &str) -> Vec<String> {
    let (main, state) = (load(main), load(branch));
    let ids = ViewIds::of(&[&main], &[(code, &state)]);
    let (renamed, records) = migrate_views(&state, &ids, Some(code));
    apply(branch, &records);
    arrows(renamed)
}

fn arrows(renamed: impl IntoIterator<Item = (String, String)>) -> Vec<String> {
    renamed
        .into_iter()
        .map(|(from, to)| format!("{from} → {to}"))
        .collect()
}

fn apply(fixture: &ProjectFixture, records: &[ChangedRecord]) {
    for record in records {
        let path = record.path().to_str().unwrap().replace('\\', "/");
        match record.after() {
            Some(text) => fixture.write(&path, text),
            None => std::fs::remove_file(fixture.path().join(&path)).unwrap(),
        }
    }
}

/// Merges `incoming`, the branch `source`, into `target`, everything taken; its moved IDs.
fn merge(
    base: &ProjectFixture,
    target: &ProjectFixture,
    incoming: &ProjectFixture,
    source: &str,
) -> Vec<String> {
    let info = MergeInfo {
        target: "main".to_string(),
        source: source.to_string(),
        base_commit: "b".repeat(40),
        target_commit: "t".repeat(40),
        source_commit: "s".repeat(40),
    };
    let mut session =
        MergeSession::start_into_main(load(base), load(target), load(incoming), info).unwrap();
    session.keep_all();
    session.take_all_without_conflict();
    let state = session.state();
    assert!(state.result().is_some(), "no contradiction: {state:?}");
    let outcome = session.finish("2026-12-30T10:00:00Z", "k3f9").unwrap();
    write_merge_outcome(target.path(), &outcome).unwrap();
    session
        .moved()
        .iter()
        .map(|moved| format!("{} → {}", moved.from(), moved.to()))
        .collect()
}

/// The View `id` in the old format with `display.style` `style`, with an Annotation Object and a
/// View Override.
fn write_old_view(fixture: &ProjectFixture, id: &str, storey_id: &str, style: &str) {
    fixture.write(
        &format!("views/{id}/view.json"),
        json!({
            "id": id, "recordSchemaVersion": 1, "type": "view", "name": format!("Plan {id}"),
            "viewType": "plan",
            "dependencies": { "storeyRefs": [storey_id], "objectRefs": ["wall-001"] },
            "display": { "style": style }, "blatt": "A3"
        })
        .to_string(),
    );
    write_annotation(fixture, id);
    fixture.write(
        &format!("views/{id}/overrides/override-{id}.json"),
        json!({
            "id": format!("override-{id}"), "recordSchemaVersion": 1, "type": "viewOverride",
            "overrideType": "graphical",
            "references": { "viewRef": id, "targetObjectRef": "wall-001" },
            "parameters": { "color": "#ff0000" }
        })
        .to_string(),
    );
}

/// The path of the Annotation Object written for the View `written_for`, now under `view_id`.
fn annotation(view_id: &str, written_for: &str) -> String {
    format!("views/{view_id}/annotations/annotation-{written_for}.json")
}

fn write_annotation(fixture: &ProjectFixture, view_id: &str) {
    fixture.write(
        &annotation(view_id, view_id),
        json!({
            "id": format!("annotation-{view_id}"), "recordSchemaVersion": 1,
            "type": "annotationObject", "annotationType": "text",
            "references": { "viewRef": view_id },
            "parameters": { "text": format!("Plan {view_id}") }
        })
        .to_string(),
    );
}

fn change_storeys(fixture: &ProjectFixture, change: impl FnOnce(&mut Vec<Value>)) {
    let mut json = json_of(fixture, "storeys.json");
    change(json["storeys"].as_array_mut().unwrap());
    fixture.write("storeys.json", serde_json::to_string_pretty(&json).unwrap());
}

fn change_filter(fixture: &ProjectFixture, edit: CadAttributeEdit) {
    let change = ProjectChange::ChangeCadAttributes(vec![edit]);
    let outcome = apply_change(fixture.path(), &change).unwrap();
    assert!(!outcome.changed_records().is_empty(), "{outcome:?}");
}

fn setting(key: &str, value: &str) -> ParameterSetting {
    ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    }
}

fn text(fixture: &ProjectFixture, path: &str) -> Option<String> {
    std::fs::read_to_string(fixture.path().join(path)).ok()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&text(fixture, path).unwrap_or_else(|| panic!("{path} exists"))).unwrap()
}

/// The IDs of the entries of the CAD Attribute file `path`.
fn ids_of(fixture: &ProjectFixture, path: &str) -> Vec<String> {
    json_of(fixture, path)["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["id"].as_str().unwrap().to_string())
        .collect()
}

fn errors(fixture: &ProjectFixture) -> Vec<String> {
    validate_project(&load(fixture))
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| error.message().to_string())
        .collect()
}
