//! The Saved Views (#578) at Seam A: `saved-views/saved-view-001.json` with a name, `viewRef`,
//! a scale, a region, references to combinations and `display.style`. Validation reports what
//! does not fit, the Generated View Geometry takes its style from them, they go with their
//! Storey, and the merge takes them per field. „Saved View anlegen“ (#580) writes one,
//! „Saved View speichern“ (#581) changes only what was set, and one is renamed, duplicated and
//! deleted by its ID (#582). Instead of naming a combination it may have own values (#594).

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use project_kernel::{
    CadAttributeEdit, CadAttributeKind, ChangeOperation, ChangeStatus, DisplayStyle, EntityKind,
    MergeAnswer, MergeInfo, MergeItemKind, MergePart, MergeSession, NewSavedView, ParameterSetting,
    ParameterState, ParameterValue, ProjectChange, ProjectSnapshot, SavedViewCombination,
    SavedViewEdit, SavedViewSetting, StoreyEntry, ValidationSeverity, ViewRegion, apply_change,
    cad_attribute_usages, create_project, derive_project_outputs, load_project,
    summarize_project_change, validate_project, write_merge_outcome,
};
use serde_json::{Value, json};

#[path = "../../../tests/support/project_fixture.rs"]
mod project_fixture;
use project_fixture::ProjectFixture;

const SAVED_VIEW: &str = "saved-views/saved-view-001.json";

#[test]
fn a_saved_view_is_loaded_with_its_scale_region_combinations_and_style() {
    let project = load_fixture("valid-saved-views");

    assert_eq!(diagnostics(&project), NONE);
    let [first, second] = project.saved_views() else {
        panic!("two Saved Views expected, got {:?}", project.saved_views());
    };
    assert_eq!(
        (first.id(), first.name(), first.view_reference()),
        ("saved-view-001", "Umbau 1:50", Some("view-001"))
    );
    assert_eq!(first.scale(), 50.0);
    assert_eq!(
        first.region(),
        Some(ViewRegion {
            center: [2.0, 0.5],
            width: 6.0
        })
    );
    let settings = first.settings();
    let combination = settings.applied(&project, CadAttributeKind::LayerCombination);
    assert_eq!(combination.unwrap()["name"], "Umbau");
    assert_eq!(settings.combination(CadAttributeKind::PenSet), None);
    assert_eq!(first.display_style(), Some("wireframe"));

    assert_eq!((second.name(), second.scale()), ("Übersicht", 200.0));
    assert_eq!((second.region(), second.display_style()), (None, None));
    assert_eq!(
        project
            .saved_views_of("view-001")
            .map(|saved_view| saved_view.id())
            .collect::<Vec<_>>(),
        ["saved-view-001", "saved-view-002"]
    );
    let entry = project.index().entity("saved-view-001").unwrap();
    assert_eq!(entry.kind(), EntityKind::SavedView);
    assert_eq!(entry.view_reference(), Some("view-001"));
}

#[test]
fn another_id_than_the_file_an_unknown_view_and_a_scale_of_zero_are_errors() {
    assert_eq!(
        diagnostics(&load_fixture("invalid-saved-views")),
        [
            "error saved-views/saved-view-001.json: \
             Saved View id saved-view-009 must match its stable record filename",
            "error saved-views/saved-view-002.json: \
             Saved View saved-view-002 references missing View view-009",
            "error saved-views/saved-view-003.json: \
             Saved View saved-view-003 scale must be a number above 0, e.g. 50 for 1:50",
        ]
    );
}

#[test]
fn a_missing_combination_is_a_warning_and_the_standard_counts() {
    let project = load_fixture("saved-view-missing-combinations");

    assert_eq!(
        diagnostics(&project),
        [
            "warning saved-views/saved-view-001.json: Saved View saved-view-001 \
             references missing Pen Set pen-set-009; the standard counts",
            "warning saved-views/saved-view-001.json: Saved View saved-view-001 \
             references missing Layer Combination layer-combination-009; the standard counts",
        ]
    );
    assert!(validate_project(&project).is_success());
    let settings = project.saved_views()[0].settings();
    assert_eq!(
        settings.combination(CadAttributeKind::LayerCombination),
        Some("layer-combination-009")
    );
    assert_eq!(
        settings.applied(&project, CadAttributeKind::LayerCombination),
        None
    );
}

#[test]
fn every_other_field_that_cannot_be_read_is_an_error() {
    for (field, value, message) in [
        ("name", json!(" "), "must have a name"),
        (
            "scale",
            json!(-50),
            "scale must be a number above 0, e.g. 50 for 1:50",
        ),
        (
            "scale",
            json!("1:50"),
            "scale must be a number above 0, e.g. 50 for 1:50",
        ),
        ("viewRef", json!(null), "must name its View in viewRef"),
        // A Storey is no View.
        (
            "viewRef",
            json!("storey-ground"),
            "references missing View storey-ground",
        ),
        (
            "region",
            json!({"center": [1.0, 2.0], "width": 0}),
            "region must have a center [x, y] and a width above 0",
        ),
        (
            "region",
            json!({"center": [1.0], "width": 3}),
            "region must have a center [x, y] and a width above 0",
        ),
        (
            "penSetRef",
            json!(3),
            "penSetRef must be the ID of a Pen Set",
        ),
        (
            "display",
            json!({"style": "shaded"}),
            "display.style must be hiddenLine or wireframe",
        ),
    ] {
        let fixture = new_project();
        write_saved_view(&fixture, "saved-view-001", "Umbau", field, value);

        assert_eq!(
            diagnostics(&load(&fixture)),
            [format!(
                "error {SAVED_VIEW}: Saved View saved-view-001 {message}"
            )]
        );
    }
}

#[test]
fn an_id_used_twice_and_one_of_another_kind_are_errors() {
    let fixture = new_project();
    fixture.write(
        "saved-views/view-001.json",
        r#"{"id":"view-001","recordSchemaVersion":1,"type":"savedView","name":"X","viewRef":"view-001","scale":50}"#,
    );

    let messages = diagnostics(&load(&fixture));

    for expected in [
        "Saved View id view-001 must begin with saved-view-",
        "Project Entity ID view-001 is already used by views/view-001/view.json",
    ] {
        assert!(
            messages
                .iter()
                .any(|message| message.replace('\\', "/").ends_with(expected)),
            "{expected:?} missing in {messages:#?}"
        );
    }
}

#[test]
fn the_generated_view_geometry_has_the_style_of_each_saved_view() {
    let geometry = |project: &ProjectSnapshot| {
        derive_project_outputs(project)
            .generated_view_geometry()
            .iter()
            .map(|geometry| {
                (
                    geometry.entity_id().to_string(),
                    geometry.view_id().to_string(),
                    geometry.display_style().to_string(),
                    geometry.object_references().to_vec(),
                )
            })
            .collect::<Vec<_>>()
    };
    let row = |entity: &str, view: &str, style: &str, objects: &[&str]| {
        (
            entity.to_string(),
            view.to_string(),
            style.to_string(),
            objects.iter().map(|id| id.to_string()).collect::<Vec<_>>(),
        )
    };

    assert_eq!(
        geometry(&load_fixture("valid-saved-views")),
        [
            row("saved-view-001", "view-001", "wireframe", &["wall-001"]),
            row("saved-view-002", "view-001", "hiddenLine", &["wall-001"]),
        ]
    );

    let fixture = new_project();
    assert_eq!(
        geometry(&load(&fixture)),
        [row("view-001", "view-001", "hiddenLine", &[])],
        "a View without a Saved View"
    );

    // The format from before says the style in the View, until a Saved View says another.
    fixture.write(
        "views/view-old/view.json",
        r#"{"id":"view-old","recordSchemaVersion":1,"type":"view","viewType":"plan","display":{"style":"wireframe"}}"#,
    );
    assert_eq!(
        geometry(&load(&fixture))[1],
        row("view-old", "view-old", "wireframe", &[])
    );
    write_saved_view(
        &fixture,
        "saved-view-001",
        "Alt",
        "viewRef",
        json!("view-old"),
    );
    assert_eq!(
        geometry(&load(&fixture))[1],
        row("saved-view-001", "view-old", "wireframe", &[])
    );
    let mut record = saved_view_json("saved-view-001", "Alt", 50);
    record["viewRef"] = json!("view-old");
    record["display"] = json!({"style": "hiddenLine"});
    fixture.write(SAVED_VIEW, record.to_string());
    assert_eq!(
        geometry(&load(&fixture))[1],
        row("saved-view-001", "view-old", "hiddenLine", &[])
    );
}

#[test]
fn a_changed_saved_view_changes_only_the_cache_key_of_its_own_geometry() {
    let fixture = new_project();
    write_saved_view(&fixture, "saved-view-001", "A", "scale", json!(50));
    write_saved_view(&fixture, "saved-view-002", "B", "scale", json!(100));
    let keys = |fixture: &ProjectFixture| {
        derive_project_outputs(&load(fixture))
            .generated_view_geometry()
            .iter()
            .map(|geometry| geometry.metadata().cache_key().to_string())
            .collect::<Vec<_>>()
    };
    let before = keys(&fixture);

    write_saved_view(
        &fixture,
        "saved-view-001",
        "A",
        "display",
        json!({"style": "wireframe"}),
    );
    let after = keys(&fixture);

    assert_eq!((before.len(), after.len()), (2, 2));
    assert_ne!(before[0], after[0]);
    assert_eq!(before[1], after[1]);
}

#[test]
fn a_deleted_storey_takes_the_saved_views_of_its_view_along_and_undo_brings_them_back() {
    let fixture = new_project();
    let upper = StoreyEntry {
        id: None,
        name: "Obergeschoss".to_string(),
        elevation: 3.0,
        height: 3.0,
    };
    let added = ProjectChange::ChangeStoreys(vec![ground(), upper]);
    apply_change(fixture.path(), &added).unwrap();
    write_saved_view(&fixture, "saved-view-001", "Unten", "scale", json!(50));
    write_saved_view(
        &fixture,
        "saved-view-002",
        "Oben",
        "viewRef",
        json!("view-002"),
    );
    let before = files(&fixture);

    let outcome = apply_change(
        fixture.path(),
        &ProjectChange::ChangeStoreys(vec![ground()]),
    )
    .unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let project = load(&fixture);
    assert_eq!(names(&project), ["Unten"]);
    assert_eq!(diagnostics(&project), NONE);
    assert_eq!(
        json_of(&fixture, "id-counters.json")["counters"]["saved-view"],
        json!(2),
        "its ID never comes back"
    );
    assert!(
        outcome
            .entries()
            .iter()
            .any(|entry| entry.entity_id() == "saved-view-002"
                && entry.operation() == ChangeOperation::Deleted)
    );

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn the_change_summary_names_the_saved_view_and_its_changed_field() {
    let fixture = new_project();
    let without = load(&fixture);
    write_saved_view(&fixture, "saved-view-001", "Umbau 1:50", "scale", json!(50));
    let before = load(&fixture);
    write_saved_view(&fixture, "saved-view-001", "Umbau 1:50", "scale", json!(20));
    let after = load(&fixture);

    let updated = summarize_project_change(&before, &after);
    let [entry] = updated.entries() else {
        panic!("one entry expected, got {:?}", updated.entries());
    };
    assert_eq!(entry.entity_kind(), EntityKind::SavedView);
    assert_eq!(entry.record_name(), Some("Umbau 1:50"));
    assert_eq!(
        entry.summary(),
        "Updated Saved View saved-view-001 in View view-001"
    );
    let [scale] = entry.parameter_changes() else {
        panic!("one parameter expected");
    };
    assert_eq!(
        (scale.path(), scale.before(), scale.after()),
        (
            "scale",
            &ParameterState::Set(json!(50)),
            &ParameterState::Set(json!(20))
        )
    );

    let deleted = summarize_project_change(&after, &without);
    assert_eq!(deleted.entries()[0].record_name(), Some("Umbau 1:50"));
}

#[test]
fn a_new_saved_view_on_each_branch_and_different_fields_of_one_merge_without_a_contradiction() {
    let base = new_project();
    write_saved_view(&base, "saved-view-001", "Umbau 1:50", "scale", json!(50));
    let (main, branch) = (copy_of(&base), copy_of(&base));
    write_saved_view(&main, "saved-view-001", "Umbau 1:20", "scale", json!(50));
    write_saved_view(&main, "saved-view-002", "Main", "scale", json!(100));
    write_saved_view(&branch, "saved-view-001", "Umbau 1:50", "scale", json!(20));
    write_saved_view(
        &branch,
        "saved-view~DV-02smkj",
        "Variante",
        "scale",
        json!(200),
    );

    let mut session = start(&base, &main, &branch);
    assert_eq!(
        session.part("saved-view-001"),
        Some(MergePart::SavedView {
            name: "Umbau 1:20".to_string()
        })
    );
    session.keep_all();
    session.take_all_without_conflict();
    let state = session.state();
    let result = state.result().expect("no contradiction is open");
    assert!(result.report().is_success());
    let outcome = session
        .finish_into_main("2026-12-29T10:00:00Z", "a1a1", &BTreeMap::new())
        .unwrap();
    write_merge_outcome(main.path(), &outcome).unwrap();

    let merged = load(&main);
    assert_eq!(diagnostics(&merged), NONE);
    assert_eq!(names(&merged), ["Umbau 1:20", "Main", "Variante"]);
    assert_eq!(merged.saved_views()[0].scale(), 20.0);
    let arrived = json_of(&main, "saved-views/saved-view-003.json");
    assert_eq!(
        (&arrived["id"], &arrived["branchId"]),
        (&json!("saved-view-003"), &json!("saved-view~DV-02smkj"))
    );
}

#[test]
fn the_same_field_changed_on_both_branches_is_a_contradiction() {
    let base = new_project();
    write_saved_view(&base, "saved-view-001", "Umbau", "scale", json!(50));
    let (main, branch) = (copy_of(&base), copy_of(&base));
    write_saved_view(&main, "saved-view-001", "Umbau", "scale", json!(20));
    write_saved_view(&branch, "saved-view-001", "Umbau", "scale", json!(100));

    let mut session = start(&base, &main, &branch);
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert!(state.result().is_none(), "the contradiction is open");
    let conflicts = state.step2()[0]
        .conflicts()
        .iter()
        .map(|conflict| conflict.path())
        .collect::<Vec<_>>();
    assert_eq!(conflicts, ["scale"]);
}

#[test]
fn a_storey_deleted_in_one_branch_shows_the_saved_view_the_other_added() {
    let base = new_project();
    let upper = StoreyEntry {
        id: None,
        name: "Obergeschoss".to_string(),
        elevation: 3.0,
        height: 3.0,
    };
    apply_change(
        base.path(),
        &ProjectChange::ChangeStoreys(vec![ground(), upper]),
    )
    .unwrap();
    let (main, branch) = (copy_of(&base), copy_of(&base));
    apply_change(main.path(), &ProjectChange::ChangeStoreys(vec![ground()])).unwrap();
    write_saved_view(
        &branch,
        "saved-view-001",
        "Oben",
        "viewRef",
        json!("view-002"),
    );

    let mut session = start(&base, &main, &branch);
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    let result = state.result().expect("no contradiction is open");
    let messages = result
        .report()
        .diagnostics_of(ValidationSeverity::Error)
        .map(|error| error.message().to_string())
        .collect::<Vec<_>>();
    assert_eq!(
        messages,
        ["Saved View saved-view-001 references missing View view-002"]
    );
}

#[test]
fn creating_a_saved_view_writes_its_file_and_the_counter_and_undo_takes_it_back() {
    let fixture = new_project();
    let before = files(&fixture);
    let every_file = fixture.files();

    let outcome = apply_change(fixture.path(), &create("view-001", "Umbau 1:50", 50.0)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["saved-view-001"]);
    let changed = fixture
        .files()
        .into_iter()
        .filter(|file| !every_file.contains(file))
        .map(|(path, _)| path)
        .collect::<BTreeSet<_>>();
    assert_eq!(
        changed,
        BTreeSet::from(["id-counters.json".to_string(), SAVED_VIEW.to_string()])
    );
    assert_eq!(
        json_of(&fixture, SAVED_VIEW),
        json!({
            "id": "saved-view-001",
            "recordSchemaVersion": 1,
            "type": "savedView",
            "name": "Umbau 1:50",
            "viewRef": "view-001",
            "scale": 50
        })
    );
    let project = load(&fixture);
    assert_eq!(diagnostics(&project), NONE);
    let [saved_view] = project.saved_views() else {
        panic!("one Saved View expected, got {:?}", project.saved_views());
    };
    assert_eq!(
        (
            saved_view.name(),
            saved_view.view_reference(),
            saved_view.scale()
        ),
        ("Umbau 1:50", Some("view-001"), 50.0)
    );

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn a_view_takes_any_number_of_saved_views_and_a_scale_between_the_usual_ones() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();

    apply_change(fixture.path(), &create("view-001", "Umbau", 12.5)).unwrap();

    let project = load(&fixture);
    assert_eq!(names(&project), ["Umbau", "Umbau"]);
    assert_eq!(project.saved_views()[1].scale(), 12.5);
    assert_eq!(
        json_of(&fixture, "saved-views/saved-view-002.json")["scale"],
        json!(12.5)
    );
}

#[test]
fn a_saved_view_without_a_name_a_view_or_a_scale_above_0_is_an_invalid_change() {
    let fixture = new_project();
    let before = files(&fixture);

    for (change, reason) in [
        (create("view-001", "  ", 50.0), "a Saved View needs a name"),
        (create("view-009", "Umbau", 50.0), "view-009 is no View"),
        (
            create("storey-ground", "Umbau", 50.0),
            "storey-ground is no View",
        ),
        (
            create("view-001", "Umbau", 0.0),
            "the scale of a Saved View must be a number above 0",
        ),
        (
            create("view-001", "Umbau", f64::NAN),
            "the scale of a Saved View must be a number above 0",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();
        assert_eq!(error.to_string(), format!("invalid change: {reason}"));
    }
    assert_eq!(files(&fixture), before);
}

#[test]
fn saving_a_saved_view_writes_only_what_was_set_and_undo_brings_the_old_file_back() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    let mut record = json_of(&fixture, SAVED_VIEW);
    record["penSetRef"] = json!("pen-set-001");
    fixture.write(SAVED_VIEW, record.to_string());
    let before = files(&fixture);
    let every_file = fixture.files();

    let outcome = apply_change(fixture.path(), &save("saved-view-001", 20.0)).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    record["scale"] = json!(20);
    assert_eq!(json_of(&fixture, SAVED_VIEW), record);
    let changed = fixture
        .files()
        .into_iter()
        .filter(|file| !every_file.contains(file))
        .map(|(path, _)| path)
        .collect::<Vec<_>>();
    assert_eq!(changed, [SAVED_VIEW]);

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn saving_an_unknown_saved_view_a_scale_of_0_or_nothing_new_is_an_invalid_change() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    let before = files(&fixture);

    for (change, reason) in [
        (
            save("saved-view-009", 20.0),
            "saved-view-009 is no Saved View",
        ),
        (save("view-001", 20.0), "view-001 is no Saved View"),
        (
            save("saved-view-001", 0.0),
            "the scale of a Saved View must be a number above 0",
        ),
        (
            save("saved-view-001", 50.0),
            "nothing of saved-view-001 is unsaved",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();
        assert_eq!(error.to_string(), format!("invalid change: {reason}"));
    }
    assert_eq!(files(&fixture), before);
}

#[test]
fn a_combination_is_set_and_taken_away_again_by_its_field_and_a_new_saved_view_takes_one_along() {
    let fixture = new_project();
    let pen_set = |id: Option<&str>| {
        SavedViewSetting::Combination(CadAttributeKind::PenSet, id.map(str::to_string))
    };
    let created = ProjectChange::CreateSavedView(NewSavedView {
        view_id: "view-001".to_string(),
        name: "Umbau".to_string(),
        scale: 50.0,
        settings: vec![pen_set(Some("pen-set-002"))],
    });
    assert_eq!(
        apply_change(fixture.path(), &created).unwrap().status(),
        ChangeStatus::Accepted
    );
    assert_eq!(json_of(&fixture, SAVED_VIEW)["penSetRef"], "pen-set-002");
    let edit = |settings: Vec<SavedViewSetting>| {
        ProjectChange::ChangeSavedView(SavedViewEdit {
            id: "saved-view-001".to_string(),
            settings,
        })
    };

    // Everything set goes into the file at once.
    apply_change(
        fixture.path(),
        &edit(vec![
            SavedViewSetting::Scale(20.0),
            pen_set(Some("pen-set-004")),
        ]),
    )
    .unwrap();
    let record = json_of(&fixture, SAVED_VIEW);
    assert_eq!(record["scale"], 20);
    assert_eq!(record["penSetRef"], "pen-set-004");
    assert_eq!(
        load(&fixture).saved_views()[0]
            .settings()
            .combination(CadAttributeKind::PenSet),
        Some("pen-set-004")
    );

    // Without one the standard counts: the field goes.
    apply_change(fixture.path(), &edit(vec![pen_set(None)])).unwrap();
    assert_eq!(json_of(&fixture, SAVED_VIEW).get("penSetRef"), None);

    for (setting, reason) in [
        (
            pen_set(Some("pen-set-999")),
            "pen-set-999 is no Pen Set".to_string(),
        ),
        (
            pen_set(Some("layer-001")),
            "layer-001 is no Pen Set".to_string(),
        ),
        (
            SavedViewSetting::Combination(CadAttributeKind::Layer, Some("layer-001".to_string())),
            format!("a Saved View names no {}", CadAttributeKind::Layer.label()),
        ),
    ] {
        let error = apply_change(fixture.path(), &edit(vec![setting])).unwrap_err();
        assert_eq!(error.to_string(), format!("invalid change: {reason}"));
    }
}

#[test]
fn a_region_is_set_and_taken_away_again_and_a_new_saved_view_takes_one_along() {
    let fixture = new_project();
    let region = |x: f64, y: f64, width: f64| {
        SavedViewSetting::Region(Some(ViewRegion {
            center: [x, y],
            width,
        }))
    };
    let created = ProjectChange::CreateSavedView(NewSavedView {
        view_id: "view-001".to_string(),
        name: "Bad".to_string(),
        scale: 50.0,
        settings: vec![region(2.0, 1.5, 6.0)],
    });
    apply_change(fixture.path(), &created).unwrap();
    assert_eq!(
        json_of(&fixture, SAVED_VIEW)["region"],
        json!({"center": [2.0, 1.5], "width": 6.0})
    );
    let edit = |setting: SavedViewSetting| {
        ProjectChange::ChangeSavedView(SavedViewEdit {
            id: "saved-view-001".to_string(),
            settings: vec![setting],
        })
    };

    apply_change(fixture.path(), &edit(region(-3.25, 0.125, 12.5))).unwrap();

    let project = load(&fixture);
    assert_eq!(diagnostics(&project), NONE);
    let expected = Some(ViewRegion {
        center: [-3.25, 0.125],
        width: 12.5,
    });
    assert_eq!(project.saved_views()[0].region(), expected);
    assert_eq!(project.saved_views()[0].settings().region, expected);
    let before = files(&fixture);
    for refused in [
        region(0.0, 0.0, 0.0),
        region(0.0, 0.0, -4.0),
        region(0.0, 0.0, f64::NAN),
        region(f64::INFINITY, 0.0, 4.0),
    ] {
        let error = apply_change(fixture.path(), &edit(refused)).unwrap_err();
        assert_eq!(
            error.to_string(),
            "invalid change: the region of a Saved View must have a center and a width above 0"
        );
    }
    let same = apply_change(fixture.path(), &edit(region(-3.25, 0.125, 12.5))).unwrap_err();
    assert_eq!(
        same.to_string(),
        "invalid change: nothing of saved-view-001 is unsaved"
    );
    assert_eq!(files(&fixture), before);

    // Without one the whole View shows: the field goes.
    apply_change(fixture.path(), &edit(SavedViewSetting::Region(None))).unwrap();
    assert_eq!(json_of(&fixture, SAVED_VIEW).get("region"), None);
    assert_eq!(load(&fixture).saved_views()[0].region(), None);
}

/// A region is never merged to one half of it: taken away in one branch and changed in the other,
/// it is one contradiction.
#[test]
fn a_region_taken_away_in_one_branch_and_changed_in_the_other_is_one_contradiction() {
    let base = new_project();
    let region = |width: f64| json!({"center": [2.0, 1.0], "width": width});
    write_saved_view(&base, "saved-view-001", "Bad", "region", region(6.0));
    let (main, branch) = (copy_of(&base), copy_of(&base));
    write_saved_view(&main, "saved-view-001", "Bad", "scale", json!(50));
    write_saved_view(&branch, "saved-view-001", "Bad", "region", region(9.0));

    let mut session = start(&base, &main, &branch);
    session.keep_all();
    session.take_all_without_conflict();

    let state = session.state();
    assert!(state.result().is_none(), "the contradiction is open");
    let conflicts = state.step2()[0]
        .conflicts()
        .iter()
        .map(|conflict| conflict.path())
        .collect::<Vec<_>>();
    assert_eq!(conflicts, ["region"]);
}

#[test]
fn renaming_changes_only_the_name_and_undo_brings_the_old_file_back() {
    let fixture = new_project();
    let mut record = rich_saved_view(&fixture);
    let before = files(&fixture);

    let outcome = apply_change(fixture.path(), &rename("saved-view-001", "Bad")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    record["name"] = json!("Bad");
    assert_eq!(json_of(&fixture, SAVED_VIEW), record);
    let [entry] = outcome.entries() else {
        panic!("one entry expected, got {:?}", outcome.entries());
    };
    assert_eq!(
        (entry.entity_id(), entry.operation()),
        ("saved-view-001", ChangeOperation::Updated)
    );

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn a_copy_has_every_field_of_the_original_but_its_id_its_branch_id_and_its_name() {
    let fixture = new_project();
    let mut record = rich_saved_view(&fixture);
    let before = files(&fixture);

    let outcome = apply_change(fixture.path(), &duplicate("saved-view-001")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    assert_eq!(outcome.new_entity_ids(), ["saved-view-002"]);
    assert_eq!(json_of(&fixture, SAVED_VIEW), record, "the original stays");
    record["id"] = json!("saved-view-002");
    record["name"] = json!("Umbau Kopie");
    record.as_object_mut().unwrap().remove("branchId");
    assert_eq!(json_of(&fixture, "saved-views/saved-view-002.json"), record);
    assert_eq!(diagnostics(&load(&fixture)), NONE);

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn a_copy_gets_the_first_free_name_also_a_copy_of_a_copy() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    for id in ["saved-view-001", "saved-view-001", "saved-view-002"] {
        apply_change(fixture.path(), &duplicate(id)).unwrap();
    }
    assert_eq!(
        names(&load(&fixture)),
        ["Umbau", "Umbau Kopie", "Umbau Kopie 2", "Umbau Kopie 3"]
    );

    // The name freed is given again; only „Kopie“ and a number at the end count.
    apply_change(fixture.path(), &delete("saved-view-002")).unwrap();
    apply_change(fixture.path(), &duplicate("saved-view-004")).unwrap();
    apply_change(fixture.path(), &create("view-001", "Plan Kopie Nord", 50.0)).unwrap();
    apply_change(fixture.path(), &duplicate("saved-view-006")).unwrap();
    assert_eq!(
        names(&load(&fixture))[3..],
        ["Umbau Kopie", "Plan Kopie Nord", "Plan Kopie Nord Kopie"]
    );
}

#[test]
fn deleting_removes_only_the_file_never_gives_the_id_out_again_and_undo_brings_it_back() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    // Written by hand, so the counter is behind.
    write_saved_view(&fixture, "saved-view-004", "Von Hand", "scale", json!(20));
    let before = files(&fixture);

    let outcome = apply_change(fixture.path(), &delete("saved-view-004")).unwrap();

    assert_eq!(outcome.status(), ChangeStatus::Accepted);
    let project = load(&fixture);
    assert_eq!(names(&project), ["Umbau"]);
    assert_eq!(diagnostics(&project), NONE);
    assert_eq!(project.views().len(), 1, "its View stays");
    let next = apply_change(fixture.path(), &duplicate("saved-view-001")).unwrap();
    assert_eq!(next.new_entity_ids(), ["saved-view-005"]);
    apply_change(fixture.path(), next.undo().unwrap()).unwrap();

    apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
    assert_eq!(files(&fixture), before);
}

#[test]
fn one_whose_view_is_missing_can_be_renamed_and_deleted_but_not_duplicated() {
    let fixture = new_project();
    write_saved_view(
        &fixture,
        "saved-view-001",
        "Alt",
        "viewRef",
        json!("view-009"),
    );

    let error = apply_change(fixture.path(), &duplicate("saved-view-001")).unwrap_err();
    assert_eq!(
        error.to_string(),
        "invalid change: the View of saved-view-001 is missing"
    );
    for change in [rename("saved-view-001", "Älter"), delete("saved-view-001")] {
        let outcome = apply_change(fixture.path(), &change).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted, "{change:?}");
    }

    assert_eq!(diagnostics(&load(&fixture)), NONE);
}

#[test]
fn a_view_no_name_and_the_same_name_are_an_invalid_change() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    let before = files(&fixture);

    for (change, reason) in [
        (rename("view-001", "Bad"), "view-001 is no Saved View"),
        (duplicate("view-001"), "view-001 is no Saved View"),
        (delete("view-001"), "view-001 is no Saved View"),
        (rename("saved-view-001", " "), "a Saved View needs a name"),
        (
            rename("saved-view-001", "Umbau"),
            "saved-view-001 has this name already",
        ),
    ] {
        let error = apply_change(fixture.path(), &change).unwrap_err();
        assert_eq!(error.to_string(), format!("invalid change: {reason}"));
    }
    assert_eq!(files(&fixture), before);
}

#[test]
fn deleted_on_one_branch_and_unchanged_on_the_other_it_is_gone_after_the_merge() {
    let base = new_project();
    write_saved_view(&base, "saved-view-001", "Umbau", "scale", json!(50));
    let (main, branch) = (copy_of(&base), copy_of(&base));
    apply_change(branch.path(), &delete("saved-view-001")).unwrap();

    let mut session = start(&base, &main, &branch);
    session.take_all_without_conflict();
    let outcome = session
        .finish_into_main("2026-12-30T10:00:00Z", "a1a1", &BTreeMap::new())
        .unwrap();
    write_merge_outcome(main.path(), &outcome).unwrap();

    let merged = load(&main);
    assert_eq!(names(&merged), NONE);
    assert_eq!(diagnostics(&merged), NONE);
}

#[test]
fn renamed_on_one_branch_and_deleted_on_the_other_is_one_question_as_for_every_record() {
    // Which side deletes it, and the names left after „übernehmen“ and after „nicht übernehmen“.
    let cases: [(bool, &str, MergeItemKind, [&[&str]; 2]); 2] = [
        (
            false,
            "del:saved-view-001",
            MergeItemKind::Deleted,
            [&[], &["Bad"]],
        ),
        (
            true,
            "res:saved-view-001",
            MergeItemKind::Restore,
            [&["Bad"], &[]],
        ),
    ];
    for (main_deletes, key, kind, [taken, skipped]) in cases {
        for (answer, left) in [(MergeAnswer::Take, taken), (MergeAnswer::Skip, skipped)] {
            let base = new_project();
            write_saved_view(&base, "saved-view-001", "Umbau", "scale", json!(50));
            let (main, branch) = (copy_of(&base), copy_of(&base));
            let (deletes, renames) = if main_deletes {
                (&main, &branch)
            } else {
                (&branch, &main)
            };
            apply_change(deletes.path(), &delete("saved-view-001")).unwrap();
            apply_change(renames.path(), &rename("saved-view-001", "Bad")).unwrap();

            let mut session = start(&base, &main, &branch);
            session.keep_all();
            session.take_all_without_conflict();

            let state = session.state();
            let [item] = state.step2() else {
                panic!("{key}: one question expected, got {:?}", state.step2());
            };
            assert_eq!((item.key(), item.kind()), (key, kind));
            assert!(state.result().is_none(), "{key}: the question stays open");

            session.answer(key, answer).unwrap();
            let outcome = session
                .finish_into_main("2026-12-30T10:00:00Z", "a1a1", &BTreeMap::new())
                .unwrap();
            write_merge_outcome(main.path(), &outcome).unwrap();

            let merged = load(&main);
            assert_eq!(names(&merged), left, "{key} {answer:?}");
            assert_eq!(diagnostics(&merged), NONE);
        }
    }
}

/// Writes „Umbau“ as [`SAVED_VIEW`] with every field, as it is after a merge into `main`.
fn rich_saved_view(fixture: &ProjectFixture) -> Value {
    let mut record = saved_view_json("saved-view-001", "Umbau", 50);
    record["branchId"] = json!("saved-view~DV-02smkj");
    record["region"] = json!({"center": [4.0, 3.0], "width": 12.0});
    record["penSetRef"] = json!("pen-set-001");
    // Own values go over too (#594).
    record["modelViewOptions"] = json!({"hatches": false});
    record["overrideRules"] = json!([]);
    record["display"] = json!({"style": "wireframe"});
    fixture.write(SAVED_VIEW, record.to_string());
    record
}

fn rename(id: &str, name: &str) -> ProjectChange {
    ProjectChange::RenameSavedView {
        id: id.to_string(),
        name: name.to_string(),
    }
}

fn duplicate(id: &str) -> ProjectChange {
    ProjectChange::DuplicateSavedView(id.to_string())
}

fn delete(id: &str) -> ProjectChange {
    ProjectChange::DeleteSavedView(id.to_string())
}

/// Umbau-Filter, Modellansichtsoptionen, Override-Regeln and style (#593).
#[test]
fn filter_options_rules_and_style_are_set_by_their_fields_and_the_others_stay() {
    let fixture = new_project();
    let rules = |ids: &[&str]| {
        SavedViewSetting::OverrideRules(ids.iter().map(|id| id.to_string()).collect())
    };
    let named = |kind, id: &str| SavedViewSetting::Combination(kind, Some(id.to_string()));
    for name in ["Grau", "Schwarz"] {
        create_rule(&fixture, name);
    }
    let created = ProjectChange::CreateSavedView(NewSavedView {
        view_id: "view-001".to_string(),
        name: "Umbau 1:50".to_string(),
        scale: 50.0,
        settings: vec![
            named(CadAttributeKind::RenovationFilter, "renovation-filter-002"),
            named(CadAttributeKind::ModelViewOptions, "model-view-options-002"),
            // Named twice, a rule counts where it stands first.
            rules(&[
                "override-rule-002",
                "override-rule-001",
                "override-rule-002",
            ]),
            SavedViewSetting::Style(DisplayStyle::Wireframe),
        ],
    });
    apply_change(fixture.path(), &created).unwrap();
    let mut record = json_of(&fixture, SAVED_VIEW);
    assert_eq!(record["renovationFilterRef"], "renovation-filter-002");
    assert_eq!(record["modelViewOptionsRef"], "model-view-options-002");
    let ordered = ["override-rule-002", "override-rule-001"];
    assert_eq!(record["overrideRuleRefs"], json!(ordered));
    assert_eq!(record["display"], json!({ "style": "wireframe" }));
    let project = load(&fixture);
    assert_eq!(diagnostics(&project), NONE);
    let settings = project.saved_views()[0].settings();
    assert_eq!(settings.override_rules, ordered);
    assert_eq!(settings.style, DisplayStyle::Wireframe);
    let usages = cad_attribute_usages(&project);
    for id in [
        "renovation-filter-002",
        "model-view-options-002",
        "override-rule-001",
        "override-rule-002",
    ] {
        assert_eq!(usages.get(id), Some(&1), "{id}");
    }

    // The style is one field of `display`; what else stands there stays.
    record["display"]["note"] = json!("von Hand");
    fixture.write(SAVED_VIEW, record.to_string());
    let edit = |settings: Vec<SavedViewSetting>| {
        ProjectChange::ChangeSavedView(SavedViewEdit {
            id: "saved-view-001".to_string(),
            settings,
        })
    };
    let standard = [
        SavedViewSetting::Style(DisplayStyle::HiddenLine),
        rules(&[]),
        SavedViewSetting::Combination(CadAttributeKind::RenovationFilter, None),
    ];
    apply_change(fixture.path(), &edit(standard.to_vec())).unwrap();
    let after = json_of(&fixture, SAVED_VIEW);
    assert_eq!(
        after["display"],
        json!({ "style": "hiddenLine", "note": "von Hand" })
    );
    assert_eq!(after.get("overrideRuleRefs"), None);
    assert_eq!(after.get("renovationFilterRef"), None);
    assert_eq!(after["modelViewOptionsRef"], "model-view-options-002");

    let error = apply_change(fixture.path(), &edit(vec![rules(&["override-rule-009"])]))
        .unwrap_err()
        .to_string();
    assert_eq!(
        error,
        "invalid change: override-rule-009 is no Override Rule"
    );
}

#[test]
fn a_missing_rule_is_a_warning_and_a_list_that_is_none_an_error() {
    let fixture = new_project();
    let refs = "overrideRuleRefs";
    let missing = json!(["override-rule-009"]);
    write_saved_view(&fixture, "saved-view-001", "Umbau", refs, missing);
    let none = json!("override-rule-001");
    write_saved_view(&fixture, "saved-view-002", "Umbau", refs, none);

    let found = diagnostics(&load(&fixture));

    assert_eq!(
        found,
        [
            "warning saved-views/saved-view-001.json: Saved View saved-view-001 references \
             missing Override Rule override-rule-009; it is drawn without it",
            "error saved-views/saved-view-002.json: Saved View saved-view-002 overrideRuleRefs \
             must be a list of the IDs of Override Rule",
        ]
    );
}

/// A project from before the Umbau-Filters has the supplied ones without their file.
#[test]
fn a_supplied_filter_can_be_chosen_in_a_project_without_the_file() {
    let fixture = new_project();
    std::fs::remove_file(fixture.path().join("cad/renovation-filters.json")).unwrap();
    let filter = SavedViewSetting::Combination(
        CadAttributeKind::RenovationFilter,
        Some("renovation-filter-002".to_string()),
    );

    assert!(filter.check(&load(&fixture)).is_ok());
}

/// Saves the Override-Regel `name` for the walls, with their Criteria Set.
fn create_rule(fixture: &ProjectFixture, name: &str) {
    let text = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    };
    let criterion = vec![
        text("field", "type"),
        text("operator", "is"),
        text("value", "wall"),
    ];
    let set = CadAttributeEdit::Create {
        kind: CadAttributeKind::CriteriaSet,
        settings: vec![
            text("name", name),
            ParameterSetting {
                key: "criteria".to_string(),
                value: Some(ParameterValue::Rows(vec![criterion])),
            },
        ],
    };
    let rule = CadAttributeEdit::Create {
        kind: CadAttributeKind::OverrideRule,
        settings: vec![
            text("name", name),
            text("criteriaSetRef", "criteria-001"),
            text("color", "#999999"),
        ],
    };
    for edit in [set, rule] {
        let change = ProjectChange::ChangeCadAttributes(vec![edit]);
        let outcome = apply_change(fixture.path(), &change).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted);
    }
}

fn save(id: &str, scale: f64) -> ProjectChange {
    ProjectChange::ChangeSavedView(SavedViewEdit {
        id: id.to_string(),
        settings: vec![SavedViewSetting::Scale(scale)],
    })
}

fn create(view_id: &str, name: &str, scale: f64) -> ProjectChange {
    ProjectChange::CreateSavedView(NewSavedView {
        view_id: view_id.to_string(),
        name: name.to_string(),
        scale,
        settings: Vec::new(),
    })
}

const NONE: [&str; 0] = [];

/// So an entry a Saved View names cannot be deleted in the editor of the attributes (#583).
#[test]
fn the_combinations_of_the_saved_views_count_as_uses_of_every_kind() {
    let fixture = new_project();
    for id in ["saved-view-001", "saved-view-002"] {
        write_saved_view(&fixture, id, "Umbau", "penSetRef", json!("pen-set-002"));
    }
    write_saved_view(
        &fixture,
        "saved-view-003",
        "Möbel",
        "layerCombinationRef",
        json!("layer-combination-001"),
    );

    let usages = cad_attribute_usages(&load(&fixture));

    assert_eq!(usages.get("pen-set-001"), None);
    assert_eq!(usages.get("pen-set-002"), Some(&2));
    assert_eq!(usages.get("layer-combination-001"), Some(&1));
}

/// Own values (#594) of every kind have the rules of an entry of the kind, without its name.
#[test]
fn a_reference_and_own_values_of_the_same_and_own_values_no_entry_could_have_are_errors() {
    let fixture = new_project();
    let mut record = saved_view_json("saved-view-001", "Umbau", 50);
    for (reference, own, values) in [
        ("penSetRef", "penSet", json!({"pens": []})),
        ("layerCombinationRef", "layerCombination", json!([])),
        (
            "renovationFilterRef",
            "renovationFilter",
            json!({"demolish": {"visible": "nein"}}),
        ),
        ("modelViewOptionsRef", "modelViewOptions", json!({})),
    ] {
        record[own] = values;
        if own == "modelViewOptions" {
            record[reference] = json!("model-view-options-001");
        }
    }
    record["overrideRuleRefs"] = json!([]);
    record["overrideRules"] = json!([{"name": "Rot", "height": 3}]);
    fixture.write(SAVED_VIEW, record.to_string());

    let found = diagnostics(&load(&fixture));

    let at = |field: &str| {
        let start = format!("error {SAVED_VIEW}: Saved View saved-view-001 {field}");
        found.iter().any(|line| line.starts_with(&start))
    };
    for field in [
        "must have either modelViewOptionsRef or modelViewOptions, not both",
        "must have either overrideRuleRefs or overrideRules, not both",
        "layerCombination must be an object",
        "penSet ",
        "renovationFilter ",
        "overrideRules 1 height is no field of a rule",
    ] {
        assert!(at(field), "{field}: {found:#?}");
    }
    assert!(!at("must have either penSetRef"), "{found:#?}");
}

#[test]
fn own_values_start_with_those_shown_and_become_a_combination_in_one_step_each() {
    let fixture = new_project();
    create_rule(&fixture, "Grau");
    let named = |kind, id: &str| SavedViewSetting::Combination(kind, Some(id.to_string()));
    let created = ProjectChange::CreateSavedView(NewSavedView {
        view_id: "view-001".to_string(),
        name: "Umbau".to_string(),
        scale: 50.0,
        settings: vec![
            named(CadAttributeKind::RenovationFilter, "renovation-filter-002"),
            SavedViewSetting::OverrideRules(vec!["override-rule-001".to_string()]),
        ],
    });
    apply_change(fixture.path(), &created).unwrap();
    let before = files(&fixture);
    let without = |path: &str, index: usize, fields: &[&str]| {
        let mut entry = json_of(&fixture, path)["entries"][index].clone();
        for field in fields {
            entry.as_object_mut().unwrap().remove(*field);
        }
        entry
    };

    for (kind, reference, own, values) in [
        (
            CadAttributeKind::PenSet,
            "penSetRef",
            "penSet",
            without("cad/pen-sets.json", 0, &["id", "name"]),
        ),
        (
            CadAttributeKind::RenovationFilter,
            "renovationFilterRef",
            "renovationFilter",
            without("cad/renovation-filters.json", 1, &["id", "name"]),
        ),
        (
            CadAttributeKind::ModelViewOptions,
            "modelViewOptionsRef",
            "modelViewOptions",
            without("cad/model-view-options.json", 0, &["id", "name"]),
        ),
        (
            CadAttributeKind::OverrideRule,
            "overrideRuleRefs",
            "overrideRules",
            json!([without("cad/override-rules.json", 0, &["id"])]),
        ),
    ] {
        let project = load(&fixture);
        let settings = project.saved_views()[0].settings();
        let made_own = settings.made_own(&project, kind).unwrap();
        let outcome = apply_change(fixture.path(), &edit(made_own)).unwrap();
        assert_eq!(outcome.status(), ChangeStatus::Accepted, "{own}");
        let record = json_of(&fixture, SAVED_VIEW);
        assert_eq!(record[own], values, "{own}");
        assert_eq!(record.get(reference), None, "{own}");
        let project = load(&fixture);
        assert_eq!(diagnostics(&project), NONE);
        let settings = project.saved_views()[0].settings();
        let again = settings.made_own(&project, kind).unwrap_err().to_string();
        assert!(again.contains("has own values of the"), "{again}");

        let combination = ProjectChange::SaveAsCombination(SavedViewCombination {
            id: "saved-view-001".to_string(),
            kind,
            values: settings.own_values(kind).unwrap().clone(),
            names: vec!["Nur hier".to_string()],
        });
        let saved = apply_change(fixture.path(), &combination).unwrap();
        assert_eq!(saved.status(), ChangeStatus::Accepted, "{own}");
        let [id] = saved.new_entity_ids() else {
            panic!("{own}: one new entry expected, got {saved:?}");
        };
        let record = json_of(&fixture, SAVED_VIEW);
        assert_eq!(record.get(own), None, "{own}");
        let names = if kind == CadAttributeKind::OverrideRule {
            json!([id])
        } else {
            json!(id)
        };
        assert_eq!(record[reference], names, "{own}");
        let project = load(&fixture);
        assert_eq!(diagnostics(&project), NONE);
        let entry = project
            .cad_attributes()
            .iter()
            .find(|entry| entry.id() == id)
            .unwrap();
        assert_eq!((entry.kind(), entry.name()), (kind, "Nur hier"));

        apply_change(fixture.path(), saved.undo().unwrap()).unwrap();
        assert_eq!(json_of(&fixture, SAVED_VIEW)[own], values, "{own}");
        apply_change(fixture.path(), outcome.undo().unwrap()).unwrap();
        assert_eq!(files(&fixture), before, "{own}");
    }
}

/// Without a Layer Combination the Layers count as the project has them.
#[test]
fn an_own_layer_combination_starts_with_the_layers_of_the_project() {
    let fixture = new_project();
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    let project = load(&fixture);
    let layers = CadAttributeKind::LayerCombination;

    let settings = project.saved_views()[0].settings();
    let own = settings.made_own(&project, layers).unwrap();
    apply_change(fixture.path(), &edit(own)).unwrap();

    let project = load(&fixture);
    assert_eq!(diagnostics(&project), NONE);
    let record = json_of(&fixture, SAVED_VIEW);
    let of_project = project
        .cad_attributes()
        .iter()
        .filter(|entry| entry.kind() == CadAttributeKind::Layer)
        .count();
    let rows = record["layerCombination"]["layers"].as_array().unwrap();
    assert_eq!(rows.len(), of_project);
}

#[test]
fn own_values_are_edited_by_the_parameters_of_their_kind_and_count_as_uses() {
    let fixture = new_project();
    create_rule(&fixture, "Grau");
    apply_change(fixture.path(), &create("view-001", "Umbau", 50.0)).unwrap();
    let text = |key: &str, value: &str| ParameterSetting {
        key: key.to_string(),
        value: Some(ParameterValue::Text(value.to_string())),
    };
    let hidden = vec![ParameterSetting {
        key: "existing.visible".to_string(),
        value: Some(ParameterValue::Switch(false)),
    }];
    let filter = CadAttributeKind::RenovationFilter;
    let rules = CadAttributeKind::OverrideRule;

    let project = load(&fixture);
    let settings = project.saved_views()[0].settings();
    assert_eq!(
        settings
            .edited_own(filter, std::slice::from_ref(&hidden))
            .unwrap_err()
            .to_string(),
        "invalid change: the Saved View has no own values of the Umbau-Filter"
            .replace("Umbau-Filter", filter.label())
    );
    let settings = settings
        .with(&settings.made_own(&project, filter).unwrap())
        .with(&settings.made_own(&project, rules).unwrap());

    let edited = settings.edited_own(filter, &[hidden]).unwrap();
    let SavedViewSetting::Own(_, values) = &edited else {
        panic!("own values expected, got {edited:?}");
    };
    assert_eq!(values["existing"]["visible"], json!(false));
    assert_eq!(
        values["demolish"],
        settings.own_values(filter).unwrap()["demolish"]
    );
    for entries in [
        vec![],
        vec![vec![text("name", "Bad")]],
        vec![vec![text("height", "3")]],
    ] {
        assert!(
            settings.edited_own(filter, &entries).is_err(),
            "{entries:?}"
        );
    }

    let rule = vec![
        text("name", "Schwarz"),
        text("criteriaSetRef", "criteria-001"),
    ];
    let edited = settings.edited_own(rules, &[rule]).unwrap();
    apply_change(fixture.path(), &edit(edited)).unwrap();
    let project = load(&fixture);
    assert_eq!(
        project.saved_views()[0]
            .settings()
            .applied_rules(&project)
            .len(),
        1
    );
    // The rule of the project and the own one, so that the Criteria Set cannot be deleted.
    assert_eq!(cad_attribute_usages(&project).get("criteria-001"), Some(&2));
    let two_names = ProjectChange::SaveAsCombination(SavedViewCombination {
        id: "saved-view-001".to_string(),
        kind: rules,
        values: json!([{"name": "Schwarz"}]),
        names: vec!["Eins".to_string(), "Zwei".to_string()],
    });
    assert!(apply_change(fixture.path(), &two_names).is_err());
}

/// The merge brings own values along and never gives a Saved View with both.
#[test]
fn own_values_of_a_branch_come_along_and_against_another_reference_are_one_contradiction() {
    let base = new_project();
    let field = "renovationFilterRef";
    let filter = |number: u32| json!(format!("renovation-filter-00{number}"));
    write_saved_view(&base, "saved-view-001", "Umbau", field, filter(2));
    let own = json!({"demolish": {"visible": false}});
    for (main_changes, answer) in [
        (false, None),
        (true, Some(MergeAnswer::Incoming)),
        (true, Some(MergeAnswer::Target)),
    ] {
        let (main, branch) = (copy_of(&base), copy_of(&base));
        write_saved_view(
            &branch,
            "saved-view-001",
            "Umbau",
            "renovationFilter",
            own.clone(),
        );
        if main_changes {
            write_saved_view(&main, "saved-view-001", "Umbau", field, filter(3));
        }

        let mut session = start(&base, &main, &branch);
        session.keep_all();
        session.take_all_without_conflict();
        let state = session.state();
        let conflicts = state.step2()[0]
            .conflicts()
            .iter()
            .map(|conflict| conflict.path().to_string())
            .collect::<Vec<_>>();
        match answer {
            None => assert_eq!(conflicts, NONE),
            Some(answer) => {
                assert_eq!(conflicts, [field]);
                let key = format!("{}|{field}", state.step2()[0].key());
                session.answer(&key, answer).unwrap();
            }
        }
        let outcome = session
            .finish_into_main("2026-12-30T10:00:00Z", "a1a1", &BTreeMap::new())
            .unwrap();
        write_merge_outcome(main.path(), &outcome).unwrap();

        let record = json_of(&main, SAVED_VIEW);
        if answer == Some(MergeAnswer::Target) {
            assert_eq!(record[field], filter(3));
            assert_eq!(record.get("renovationFilter"), None);
        } else {
            assert_eq!(record["renovationFilter"], own);
            assert_eq!(record.get(field), None);
        }
        assert_eq!(diagnostics(&load(&main)), NONE);
    }
}

fn edit(setting: SavedViewSetting) -> ProjectChange {
    ProjectChange::ChangeSavedView(SavedViewEdit {
        id: "saved-view-001".to_string(),
        settings: vec![setting],
    })
}

fn new_project() -> ProjectFixture {
    let fixture = ProjectFixture::empty_folder("Musterhaus");
    create_project(fixture.path()).unwrap();
    fixture
}

fn ground() -> StoreyEntry {
    StoreyEntry {
        id: Some("storey-ground".to_string()),
        name: "Erdgeschoss".to_string(),
        elevation: 0.0,
        height: 3.0,
    }
}

fn saved_view_json(id: &str, name: &str, scale: u32) -> Value {
    json!({
        "id": id,
        "recordSchemaVersion": 1,
        "type": "savedView",
        "name": name,
        "viewRef": "view-001",
        "scale": scale,
    })
}

/// Writes the Saved View `id` of `view-001` in 1:50 with `value` in `field`.
fn write_saved_view(fixture: &ProjectFixture, id: &str, name: &str, field: &str, value: Value) {
    let mut record = saved_view_json(id, name, 50);
    record[field] = value;
    fixture.write(&format!("saved-views/{id}.json"), record.to_string());
}

fn load(fixture: &ProjectFixture) -> ProjectSnapshot {
    load_project(fixture.path()).unwrap()
}

fn load_fixture(name: &str) -> ProjectSnapshot {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures")
        .join(name);
    load_project(path).unwrap()
}

fn names(project: &ProjectSnapshot) -> Vec<&str> {
    project
        .saved_views()
        .iter()
        .map(|saved_view| saved_view.name())
        .collect()
}

/// Severity, path and message of every diagnostic.
fn diagnostics(project: &ProjectSnapshot) -> Vec<String> {
    validate_project(project)
        .diagnostics()
        .iter()
        .map(|diagnostic| {
            let severity = match diagnostic.severity() {
                ValidationSeverity::Error => "error",
                ValidationSeverity::Warning => "warning",
            };
            let path = diagnostic.path().map_or(String::new(), |path| {
                path.to_string_lossy().replace('\\', "/")
            });
            format!("{severity} {path}: {}", diagnostic.message())
        })
        .collect()
}

/// Every file but `id-counters.json`, whose counters Rückgängig keeps (ADR 0005).
fn files(fixture: &ProjectFixture) -> Vec<(String, String)> {
    fixture
        .files()
        .into_iter()
        .filter(|(path, _)| path != "id-counters.json")
        .collect()
}

fn json_of(fixture: &ProjectFixture, path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixture.path().join(path)).unwrap()).unwrap()
}

fn copy_of(fixture: &ProjectFixture) -> ProjectFixture {
    let copy = ProjectFixture::empty_folder("Musterhaus");
    for (path, text) in fixture.files() {
        copy.write(&path, text);
    }
    copy
}

fn start(base: &ProjectFixture, main: &ProjectFixture, branch: &ProjectFixture) -> MergeSession {
    MergeSession::start(
        load(base),
        load(main),
        load(branch),
        MergeInfo {
            target: "main".to_string(),
            source: "variante".to_string(),
            base_commit: "b".repeat(40),
            target_commit: "t".repeat(40),
            source_commit: "s".repeat(40),
        },
    )
    .unwrap()
}
