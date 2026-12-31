//! The migration of the projects from before the Views when they are opened (#579), at Seam B
//! (ADR 0001): with a temporary project folder, the real Project Kernel and real libgit2. The
//! project is `fixtures/valid-two-storeys/` with a View in the old format (`viewType` `plan`) of
//! its lower Storey. Git alone makes its branches and commits. Like `freeform_migration.rs`, this
//! test program hides the machine's Git configuration and sets the author in each repository.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Mutex;

use application_orchestrator::{
    CompareBase, DiagnosticSeverity, Orchestrator, ParameterSetting, ParameterValue,
    ProjectDiagnostic, ProjectState, PullOutcome, SwitchChoice, pull_remote,
};
use git2::build::CheckoutBuilder;
use git2::{
    BranchType, IndexAddOption, Oid, Repository, RepositoryInitOptions, StatusOptions,
    TreeWalkMode, TreeWalkResult,
};
use project_kernel::{ProjectSnapshot, ViewIds, load_project, migrate_views, needs_view_migration};
use serde_json::{Value, json};

mod support;
use support::unreadable_branch::UnreadableBranch;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, fixture_as_it_is,
    hide_machine_git_configuration, pen_set, set_author, set_test_author,
};

const MESSAGE: &str = "Grundriss-Views anlegen\n";
const OLD_VIEW: &str = "views/view-ground-plan/view.json";
const UPPER_VIEW: &str = "views/view-001/view.json";
const FILTERS: &str = "cad/renovation-filters.json";
const OPTIONS: &str = "cad/model-view-options.json";

/// Each branch gets one commit without a checkout, with the same View for the same Storey; a
/// second opening makes none.
#[test]
fn opening_an_old_project_gives_every_branch_its_views_in_one_commit() {
    let folder = old_project();
    branch_with(&folder, "variante", |folder| {
        rename_upper_storey(folder, "Obergeschoss");
        add_storey(folder, "storey~VA-7f3k9q");
    });
    let before = [tip(&folder, "main"), tip(&folder, "variante")];
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_migrated(&state, &orchestrator);
    assert_eq!(current_branch(&orchestrator), "main");
    assert_eq!(git_status(&folder), NONE);
    for (branch, before) in ["main", "variante"].iter().zip(&before) {
        assert_eq!(message_on(&folder, branch), MESSAGE, "{branch}");
        assert_eq!(
            &parent(&folder, branch),
            before,
            "{branch}: one commit after the last one"
        );
    }
    assert_eq!(
        views_on(&folder, "main"),
        map(&[
            ("storey-ground", "view-ground-plan"),
            ("storey-upper", "view-001")
        ])
    );
    assert_eq!(
        views_on(&folder, "variante"),
        map(&[
            ("storey-ground", "view-ground-plan"),
            ("storey-upper", "view-001"),
            ("storey~VA-7f3k9q", "view~VA-7f3k9q")
        ])
    );
    for path in [FILTERS, OPTIONS] {
        assert_eq!(
            file_on(&folder, "main", path),
            file_on(&folder, "variante", path),
            "the same IDs in {path}"
        );
    }

    let migrated = [tip(&folder, "main"), tip(&folder, "variante")];
    orchestrator.close_project();
    let state = open(&mut orchestrator, &folder);

    assert_migrated(&state, &orchestrator);
    assert_eq!([tip(&folder, "main"), tip(&folder, "variante")], migrated);
}

#[test]
fn after_the_migration_a_merge_leaves_one_view_per_storey() {
    let folder = old_project();
    branch_with(&folder, "variante", |folder| {
        rename_upper_storey(folder, "Obergeschoss");
        add_storey(folder, "storey~VA-7f3k9q");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    let state = merge(&mut orchestrator, "variante");

    assert_migrated(&state, &orchestrator);
    assert_eq!(
        views_on(&folder, "main"),
        map(&[
            ("storey-ground", "view-ground-plan"),
            ("storey-upper", "view-001"),
            ("storey-001", "view-002")
        ])
    );
    assert_eq!(record(&folder, UPPER_VIEW)["name"], "Obergeschoss");
    assert_eq!(state.views.len(), 3);
}

/// The old `display.style` is in a Saved View and no longer in the View.
#[test]
fn the_display_of_an_old_view_goes_into_a_saved_view() {
    let folder = old_project();
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    open(&mut orchestrator, &folder);

    let view = record(&folder, OLD_VIEW);
    assert_eq!(view["viewType"], "floorPlan");
    assert_eq!(view["storeyRef"], "storey-ground");
    assert!(view.get("display").is_none(), "{view}");
    let saved = record(&folder, "saved-views/saved-view-ground-plan.json");
    assert_eq!(saved["viewRef"], "view-ground-plan");
    assert_eq!(saved["display"], json!({ "style": "wireframe" }));
}

/// A View Override alone is enough to migrate a branch: an earlier Formwerk took `lineWeight` and
/// drew nothing with it.
#[test]
fn a_view_override_with_a_line_weight_is_migrated() {
    let folder = old_project();
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    orchestrator.close_project();
    let path = "views/view-ground-plan/overrides/override-001.json";
    folder.write(
        path,
        text_of(&json!({
            "id": "override-001", "recordSchemaVersion": 1, "type": "viewOverride",
            "overrideType": "graphical",
            "references": { "viewRef": "view-ground-plan", "targetObjectRef": "wall-001" },
            "parameters": { "lineWeight": "heavy", "color": "#ff0000" }
        })),
    );
    commit_by_git(&folder, "Override von früher");

    let state = open(&mut orchestrator, &folder);

    assert_eq!(message_on(&folder, "main"), MESSAGE);
    // The project has no Pen Set, so there is no pen to name.
    assert_eq!(
        record(&folder, path)["parameters"],
        json!({ "color": "#ff0000" })
    );
    let errors = |diagnostic: &&ProjectDiagnostic| diagnostic.severity == DiagnosticSeverity::Error;
    assert_eq!(state.diagnostics.iter().filter(errors).count(), 0);
}

/// Opening asks and commits nothing, neither on `main` nor on the branches it gives the IDs to.
#[test]
fn working_changes_stay_until_the_question_is_answered() {
    for (choice, name) in [
        (SwitchChoice::Discard, "Verworfen"),
        (commit("Umbenannt"), "Umbenannt"),
    ] {
        let folder = old_project();
        branch_with(&folder, "variante", |_| {});
        let before = record(&folder, "project.json")["name"].clone();
        change_record(&folder, "project.json", |json| json["name"] = json!(name));
        let changed = std::fs::read(folder.path().join("project.json")).unwrap();
        let user_data = UserDataFolder::new();
        let mut orchestrator = support::orchestrator(&user_data);

        let state = open(&mut orchestrator, &folder);

        assert_eq!(state.id_migration_pending.as_deref(), Some("main"));
        assert_eq!(message_on(&folder, "main"), "Projekt angelegt");
        assert_eq!(message_on(&folder, "variante"), "variante");
        assert_eq!(git_status(&folder), ["project.json"]);
        assert_eq!(
            std::fs::read(folder.path().join("project.json")).unwrap(),
            changed
        );

        let discards = choice == SwitchChoice::Discard;
        let state = orchestrator.migrate_current_branch(Some(choice)).unwrap();

        assert_migrated(&state, &orchestrator);
        for branch in ["main", "variante"] {
            assert_eq!(message_on(&folder, branch), MESSAGE, "{branch}");
        }
        let after = record(&folder, "project.json")["name"].clone();
        assert_eq!(after, if discards { before } else { json!(name) });
    }
}

/// A branch besides `main` waits alone and gets the IDs of `main` later.
#[test]
fn a_branch_that_waits_gets_the_same_views_later() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    checkout(&folder, "variante");
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    assert_eq!(message_on(&folder, "main"), MESSAGE);
    assert_eq!(message_on(&folder, "variante"), "variante");

    let state = orchestrator
        .migrate_current_branch(Some(commit("Umbenannt")))
        .unwrap();

    assert_migrated(&state, &orchestrator);
    assert_eq!(views_on(&folder, "main"), views_on(&folder, "variante"));
}

/// „Neuer Branch“ takes the Working Changes along: the question waits on the new branch then.
#[test]
fn the_question_comes_along_into_a_new_branch() {
    let folder = old_project();
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    orchestrator.create_branch("variante", None).unwrap();

    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    let state = orchestrator
        .migrate_current_branch(Some(commit("Umbenannt")))
        .unwrap();
    assert_migrated(&state, &orchestrator);
    assert_eq!(views_on(&folder, "main"), views_on(&folder, "variante"));
}

/// #678: the new branch cannot be read just then. The question still waits.
#[test]
fn the_question_comes_along_into_a_new_branch_that_cannot_be_read() {
    let folder = old_project();
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let git = UnreadableBranch::new();
    let mut orchestrator = support::orchestrator_over(FakeEngine::new(), git.clone(), &user_data);
    open(&mut orchestrator, &folder);

    let head = folder.path().join(".git/HEAD");
    git.fails_when(move || {
        std::fs::read_to_string(&head)
            .unwrap()
            .contains("refs/heads/variante")
    });
    orchestrator.create_branch("variante", None).unwrap();
    git.is_readable_again();

    let state = orchestrator.project_state().unwrap();
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
}

/// The ID system, `main` with Branch IDs aside, the Freeforms and the Views, in this order.
#[test]
fn a_project_that_needs_every_migration_is_done_after_one_opening() {
    let folder = fixture_as_it_is("old-freeform");
    repository(&folder);
    old_branch_with(&folder, "variante", |folder| {
        add_storey(folder, "storey-007");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_migrated(&state, &orchestrator);
    for branch in ["main", "variante"] {
        assert_eq!(
            titles(&folder, branch)[..3],
            [
                "Grundriss-Views anlegen",
                "Freiform umgestellt",
                "ID-System umgestellt"
            ],
            "{branch}"
        );
    }
    let views = views_on(&folder, "variante");
    let (storey, view) = views
        .iter()
        .find(|(storey, _)| storey.starts_with("storey~"))
        .unwrap_or_else(|| panic!("{views:?}"));
    assert_eq!(view, &storey.replace("storey~", "view~"));
    let tips = [tip(&folder, "main"), tip(&folder, "variante")];
    orchestrator.close_project();
    open(&mut orchestrator, &folder);
    assert_eq!([tip(&folder, "main"), tip(&folder, "variante")], tips);
}

/// In a repository Formwerk did not set up, `.gitignore` need not name `.cache/`: no migration
/// leaves a file there that would show as a Working Change, nor does opening or switching to a
/// branch with Branch IDs, whose old IDs are looked up in `main`.
#[test]
fn no_migration_leaves_a_file_where_gitignore_does_not_name_the_cache() {
    let folder = fixture_as_it_is("old-freeform");
    repository(&folder);
    std::fs::remove_file(folder.path().join(".gitignore")).unwrap();
    commit_by_git(&folder, "Ohne .gitignore");
    old_branch_with(&folder, "variante", |folder| {
        add_storey(folder, "storey-007");
    });
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    open(&mut orchestrator, &folder);

    for branch in ["main", "variante"] {
        assert_eq!(
            titles(&folder, branch)[..3],
            [
                "Grundriss-Views anlegen",
                "Freiform umgestellt",
                "ID-System umgestellt"
            ],
            "{branch}"
        );
    }
    assert_eq!(git_status(&folder), NONE);

    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert!(
        state
            .storeys
            .iter()
            .any(|storey| storey.id.starts_with("storey~")),
        "the branch has Branch IDs"
    );
    assert_eq!(git_status(&folder), NONE);
    assert!(!folder.path().join(".cache").exists());
}

#[test]
fn a_folder_without_a_commit_is_migrated_in_place() {
    hide_machine_git_configuration();
    let folder = fixture_as_it_is("valid-two-storeys");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);

    let state = open(&mut orchestrator, &folder);

    assert_eq!(state.id_migration_pending, None);
    assert_eq!(state.views.len(), 2);
    assert_eq!(state.renovation_filters.len(), 10);
    assert!(folder.path().join(UPPER_VIEW).is_file());
    let filters = record(&folder, FILTERS);
    assert!(
        filters["entries"][3]["demolish"]["lineTypeRef"].is_string(),
        "the Line Types come first: {filters}"
    );
}

/// A branch only the Remote has is migrated when it is first checked out, with the Views `main`
/// has.
#[test]
fn a_remote_branch_is_migrated_when_first_checked_out() {
    let folder = old_project();
    branch_with(&folder, "variante", |folder| {
        rename_upper_storey(folder, "Obergeschoss");
    });
    let remote = remote_of(&folder, &["main", "variante"]);
    let second = clone_of(&remote);
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &second);
    assert_eq!(message_on(&second, "main"), MESSAGE);

    let state = orchestrator.switch_branch("variante", None).unwrap();

    assert_migrated(&state, &orchestrator);
    assert_eq!(message_on(&second, "variante"), MESSAGE);
    assert_eq!(views_on(&second, "main"), views_on(&second, "variante"));
}

/// Two computers that open the same project each for itself make the same Views, so what one
/// pulls from the other has no contradiction. Each has its own author: with the same one, both
/// commits made in the same second would be one and the same, and there would be nothing to pull.
#[test]
fn two_computers_give_the_same_views() {
    let folder = old_project();
    let remote = remote_of(&folder, &["main"]);
    let second = clone_of(&remote);
    set_author(
        second.path(),
        Some("Max Beispiel"),
        Some("max@example.invalid"),
    );
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    push(&folder, &remote, &["main"]);
    orchestrator.close_project();
    let state = open(&mut orchestrator, &second);
    assert_migrated(&state, &orchestrator);
    let orchestrator = Mutex::new(orchestrator);

    let pulled = pull_remote(&orchestrator, None).unwrap();

    assert!(matches!(pulled, PullOutcome::Merging { .. }), "{pulled:?}");
    let mut orchestrator = orchestrator.lock().unwrap();
    let state = finish(&mut orchestrator);
    assert_migrated(&state, &orchestrator);
    assert_eq!(views_on(&second, "main"), views_on(&folder, "main"));
}

/// A Pull brings a Storey of a computer with an earlier Formwerk.
#[test]
fn a_storey_without_a_view_a_pull_brings_gets_one() {
    let folder = old_project();
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    let remote = remote_of(&folder, &["main"]);
    let second = clone_of(&remote);
    orchestrator.close_project();
    add_storey(&folder, "storey-001");
    commit_by_git(&folder, "Dach");
    push(&folder, &remote, &["main"]);
    open(&mut orchestrator, &second);
    let orchestrator = Mutex::new(orchestrator);

    let pulled = pull_remote(&orchestrator, None).unwrap();

    let PullOutcome::FastForwarded { project } = pulled else {
        panic!("{pulled:?}");
    };
    assert_migrated(&project, &orchestrator.lock().unwrap());
    assert_eq!(views_on(&second, "main")["storey-001"], "view-002");
}

/// „Branch hier anlegen“ at a commit from before: the Branch Code first, then the Views `main`
/// has.
#[test]
fn a_new_branch_at_a_commit_from_before_is_migrated() {
    let folder = old_project();
    let before = tip(&folder, "main");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    let state = orchestrator
        .create_branch_at("rückblick", Some("RB"), &before, None)
        .unwrap();

    assert_migrated(&state, &orchestrator);
    assert_eq!(current_branch(&orchestrator), "rückblick");
    assert_eq!(message_on(&folder, "rückblick"), MESSAGE);
    assert_eq!(views_on(&folder, "main"), views_on(&folder, "rückblick"));
}

/// #586 and #588: one branch changed a supplied entry, the other only created the file.
#[test]
fn supplied_entries_changed_in_one_branch_and_created_in_the_other_merge() {
    let folder = old_project();
    branch_with(&folder, "variante", |folder| {
        write_entries(folder, "renovation-filter", FILTERS, |_| {});
        write_entries(folder, "model-view-options", OPTIONS, |_| {});
    });
    write_entries(&folder, "renovation-filter", FILTERS, |entries| {
        entries[0]["name"] = json!("Alles");
    });
    write_entries(&folder, "model-view-options", OPTIONS, |entries| {
        entries[1]["name"] = json!("Klein");
    });
    commit_by_git(&folder, "Geändert");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    let state = open(&mut orchestrator, &folder);
    assert_eq!(state.renovation_filters.len(), 10);

    let state = merge(&mut orchestrator, "variante");

    assert_migrated(&state, &orchestrator);
    assert_eq!(state.renovation_filters.len(), 10);
    assert_eq!(state.renovation_filters[0].name, "Alles");
    assert_eq!(state.model_view_options.len(), 2);
    assert_eq!(state.model_view_options[1].name, "Klein");
}

/// #585: until the migration the ID of the Storey stood for its View.
#[test]
fn the_branches_of_a_view_move_from_the_storey_to_the_view() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    branch_with(&folder, "skizze", |_| {});
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    orchestrator.remember_view_branch("view-001", "skizze");
    orchestrator.remember_view_branch("storey-upper", "skizze");
    orchestrator.remember_view_branch("storey-upper", "variante");
    orchestrator.remember_view_branch("3d", "variante");

    orchestrator
        .migrate_current_branch(Some(SwitchChoice::Discard))
        .unwrap();

    let expected = BTreeMap::from([
        ("3d".to_string(), vec!["variante".to_string()]),
        (
            "view-001".to_string(),
            vec!["skizze".to_string(), "variante".to_string()],
        ),
    ]);
    assert_eq!(orchestrator.view_branches(), expected);
}

/// Broken off between two branches: the next opening goes on with the same IDs.
#[test]
fn a_migration_broken_off_between_two_branches_goes_on() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    let old = tip(&folder, "variante");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);
    orchestrator.close_project();
    let main = tip(&folder, "main");
    let views = views_on(&folder, "variante");
    move_branch(&folder, "variante", &old);

    let state = open(&mut orchestrator, &folder);

    assert_migrated(&state, &orchestrator);
    assert_eq!(tip(&folder, "main"), main);
    assert_eq!(message_on(&folder, "variante"), MESSAGE);
    assert_eq!(views_on(&folder, "variante"), views);
}

/// Broken off after the commit, before the files of the folder followed: they do not show as
/// Working Changes that take the migration back. A change of the user stays, whatever it is.
#[test]
fn a_migration_broken_off_before_the_files_were_written_is_finished() {
    for changed_by_user in [false, true] {
        let folder = old_project();
        let user_data = UserDataFolder::new();
        let mut orchestrator = support::orchestrator(&user_data);
        open(&mut orchestrator, &folder);
        orchestrator.close_project();
        write_files_of(&folder, &parent(&folder, "main"));
        assert!(!folder.path().join(UPPER_VIEW).exists());
        if changed_by_user {
            change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
        }

        let state = open(&mut orchestrator, &folder);

        assert_eq!(state.id_migration_pending, None);
        let name = record(&folder, "project.json")["name"].clone();
        if changed_by_user {
            assert_eq!(name, "Neu");
            assert!(git_status(&folder).contains(&"project.json".to_string()));
        } else {
            assert_migrated(&state, &orchestrator);
            assert_eq!(git_status(&folder), NONE);
            assert!(folder.path().join(UPPER_VIEW).is_file());
        }
    }
}

/// A branch an opening found in the new format is not read again until it has another last commit:
/// `variante` is from before here, and only a look at it would migrate it.
#[test]
fn a_branch_found_in_the_new_format_is_not_read_again() {
    let folder = old_project();
    branch_with(&folder, "variante", |_| {});
    let old = tip(&folder, "variante");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    let file = user_data.path().join("migrated-branches.json");
    open(&mut orchestrator, &folder);
    orchestrator.close_project();
    assert!(!file.exists(), "the opening that migrates may break off");

    open(&mut orchestrator, &folder);
    orchestrator.close_project();

    let kept = std::fs::read_to_string(&file).unwrap();
    let migrated = [tip(&folder, "main"), tip(&folder, "variante")];
    assert!(migrated.iter().all(|tip| kept.contains(tip)), "{kept}");

    let known = kept.replace(&migrated[1], &old);
    std::fs::write(&file, &known).unwrap();
    move_branch(&folder, "variante", &old);
    open(&mut orchestrator, &folder);
    orchestrator.close_project();
    assert_eq!(tip(&folder, "variante"), old, "not read");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), known);

    // What an earlier Formwerk found says nothing about the migrations of this one.
    let earlier = known.replace("\"migrations\": 2", "\"migrations\": 1");
    assert_ne!(earlier, known);
    std::fs::write(&file, earlier).unwrap();
    open(&mut orchestrator, &folder);
    assert_eq!(message_on(&folder, "variante"), MESSAGE);
}

/// While the current branch waits for the question, the others are not read again either.
#[test]
fn a_branch_that_waits_keeps_no_other_from_being_known() {
    let folder = old_project();
    for name in ["fertig", "variante"] {
        branch_with(&folder, name, |_| {});
    }
    let old = tip(&folder, "fertig");
    checkout(&folder, "variante");
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    for _ in 0..2 {
        let state = open(&mut orchestrator, &folder);
        assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
        orchestrator.close_project();
    }

    let file = user_data.path().join("migrated-branches.json");
    let kept = std::fs::read_to_string(&file).unwrap();
    let migrated = tip(&folder, "fertig");
    assert_ne!(migrated, old);
    assert!(kept.contains(&migrated), "{kept}");
    assert!(kept.contains(&tip(&folder, "main")), "{kept}");
    assert!(!kept.contains(&tip(&folder, "variante")), "{kept}");

    // Only a look at it would migrate it.
    std::fs::write(&file, kept.replace(&migrated, &old)).unwrap();
    move_branch(&folder, "fertig", &old);
    let state = open(&mut orchestrator, &folder);
    assert_eq!(state.id_migration_pending.as_deref(), Some("variante"));
    assert_eq!(tip(&folder, "fertig"), old, "not read");

    let state = orchestrator
        .migrate_current_branch(Some(SwitchChoice::Discard))
        .unwrap();
    assert_migrated(&state, &orchestrator);
    assert_eq!(views_on(&folder, "main"), views_on(&folder, "variante"));
}

/// What the views show goes by the new IDs: the scene of the Saved View made of the old
/// `display`, the Pen Set chosen while the question waited, and a View Override.
#[test]
fn after_the_migration_scenes_settings_and_overrides_go_by_the_new_views() {
    let folder = old_project();
    folder.write(
        "cad/pen-sets.json",
        include_str!("../../../fixtures/merge/gleicher-stift/base/cad/pen-sets.json"),
    );
    change_record(&folder, "cad/pen-sets.json", |json| {
        let mut second = json["entries"][0].clone();
        second["id"] = json!("pen-set-002");
        second["name"] = json!("Zweites");
        json["entries"] = json!([json["entries"][0], second]);
    });
    commit_by_git(&folder, "Stiftsets");
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    let state = orchestrator
        .change_saved_view("storey-upper", &[pen_set("pen-set-002")])
        .unwrap();
    assert_eq!(shown_pen_sets(&state), ["pen-set-001", "pen-set-002"]);
    // The ID of the Storey stands for its View until it has one, also for what is chosen.
    let shown = state.storeys[1].shown.clone();
    assert_eq!(shown.as_ref().unwrap().combinations[0].id, "pen-set-002");
    let state = orchestrator
        .migrate_current_branch(Some(SwitchChoice::Discard))
        .unwrap();

    assert_migrated(&state, &orchestrator);
    assert_eq!(shown_pen_sets(&state), ["pen-set-001", "pen-set-002"]);
    assert_eq!(state.storeys[1].shown, None);
    let view = state.views.iter().find(|view| view.id == "view-001");
    assert_eq!(view.unwrap().shown, shown);
    let state = orchestrator.reset_saved_view("view-001").unwrap();
    assert_eq!(shown_pen_sets(&state), ["pen-set-001", "pen-set-001"]);

    let state = orchestrator
        .open_saved_view("saved-view-ground-plan")
        .unwrap();
    assert_eq!(state.view_scenes.len(), 1);
    assert_eq!(state.view_scenes[0].scene.storey_id, "storey-ground");

    let hidden = ParameterSetting {
        key: "visibility".to_string(),
        value: Some(ParameterValue::Text("hidden".to_string())),
    };
    let result = orchestrator
        .set_view_override("view-ground-plan", &["wall-003".to_string()], vec![hidden])
        .unwrap();
    assert_accepted(&result);
    assert_eq!(result.state.view_overrides[0].view_id, "view-ground-plan");
    for scene in [&result.state.scenes[0], &result.state.view_scenes[0].scene] {
        assert!(scene.walls.iter().all(|wall| wall.entity_id != "wall-003"));
    }
}

/// #587: an old project without `cad/renovation-filters.json` looks as before without a choice,
/// also with „Umbau“ (`colorBy`), although a wall without a Renovation Status counts as new: the
/// scenes before the migration, while the question waits, are those after it.
#[test]
fn an_old_project_without_a_chosen_filter_is_drawn_after_the_migration_as_before() {
    let folder = old_project();
    folder.write(
        "cad/pen-sets.json",
        include_str!("../../../fixtures/merge/gleicher-stift/base/cad/pen-sets.json"),
    );
    change_record(&folder, "cad/pen-sets.json", |json| {
        let mut umbau = json["entries"][0].clone();
        umbau["id"] = json!("pen-set-002");
        umbau["name"] = json!("Umbau");
        umbau["colorBy"] = json!("renovationStatus");
        json["entries"] = json!([json["entries"][0], umbau]);
    });
    change_record(&folder, "objects/wall-003/object.json", |json| {
        json["renovationStatus"] = json!("demolish");
    });
    commit_by_git(&folder, "Umbau");
    change_record(&folder, "project.json", |json| json["name"] = json!("Neu"));
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    let waiting = open(&mut orchestrator, &folder);
    assert_eq!(waiting.id_migration_pending.as_deref(), Some("main"));
    assert!(!folder.path().join(FILTERS).exists());
    let drawn_with = |orchestrator: &mut Orchestrator, view: &str, id: &str| {
        let state = orchestrator.change_saved_view(view, &[pen_set(id)]);
        state.unwrap().scenes
    };
    let standard = drawn_with(&mut orchestrator, "storey-ground", "pen-set-001");
    let umbau = drawn_with(&mut orchestrator, "storey-ground", "pen-set-002");

    let state = orchestrator
        .migrate_current_branch(Some(commit("Umbenannt")))
        .unwrap();

    assert_migrated(&state, &orchestrator);
    assert!(folder.path().join(FILTERS).is_file());
    assert_eq!(state.scenes, umbau);
    let after = drawn_with(&mut orchestrator, "view-ground-plan", "pen-set-001");
    assert_eq!(after, standard);
    // What the scenes compared show: no colours but those of „Umbau“.
    assert!(standard.iter().all(|scene| scene.appearances.is_none()));
    let colours: Vec<(&str, Option<&str>)> = umbau[0]
        .appearances
        .iter()
        .flatten()
        .map(|look| (look.entity_id.as_str(), look.color.as_deref()))
        .collect();
    assert_eq!(
        colours,
        [("wall-001", Some("#ff0000")), ("wall-003", Some("#ffcc00"))]
    );
}

/// The Pen Set each floor plan is drawn with, by Storey.
fn shown_pen_sets(state: &ProjectState) -> Vec<&str> {
    state
        .scenes
        .iter()
        .filter_map(|scene| scene.pen_set_id.as_deref())
        .collect()
}

/// The Compare Mode with a commit from before shows what someone changed, not the migration.
#[test]
fn comparing_with_a_commit_from_before_shows_only_real_changes() {
    let folder = old_project();
    let base = CompareBase::Commit {
        id: tip(&folder, "main"),
    };
    rename_upper_storey(&folder, "Obergeschoss");
    commit_by_git(&folder, "Umbenannt");
    let user_data = UserDataFolder::new();
    let mut orchestrator = support::orchestrator(&user_data);
    open(&mut orchestrator, &folder);

    let compared = orchestrator.compare_model_scene(&base, None).unwrap();

    let mut changed: Vec<&str> = compared
        .changes
        .iter()
        .map(|change| change.entity_id.as_str())
        .collect();
    changed.sort_unstable();
    assert_eq!(changed, ["storey-upper", "view-001"]);
}

const NONE: [&str; 0] = [];

/// The old project with one commit „Projekt angelegt“ on `main`.
fn old_project() -> ProjectFixture {
    let folder = fixture_as_it_is("valid-two-storeys");
    // So that opening completes nothing beside the migration.
    folder.write(
        "cad/line-types.json",
        include_str!("../../../fixtures/old-freeform/cad/line-types.json"),
    );
    folder.write(
        OLD_VIEW,
        text_of(&json!({
            "id": "view-ground-plan", "recordSchemaVersion": 1, "type": "view",
            "name": "Ground Plan", "viewType": "plan",
            "dependencies": { "storeyRefs": ["storey-ground"], "objectRefs": ["wall-001"] },
            "display": { "style": "wireframe" }
        })),
    );
    repository(&folder);
    folder
}

/// Makes `folder` a repository on `main` with everything in a commit „Projekt angelegt“.
fn repository(folder: &ProjectFixture) {
    hide_machine_git_configuration();
    folder.write(".gitignore", ".cache/\n");
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().initial_head("main"),
    )
    .unwrap();
    set_test_author(folder.path());
    commit_by_git(folder, "Projekt angelegt");
}

/// A branch `name` in the new ID system from the last commit of `main`, with `change` in a commit
/// `name`; back on `main` then. Its Branch Code are its first two letters.
fn branch_with(folder: &ProjectFixture, name: &str, change: impl FnOnce(&ProjectFixture)) {
    old_branch_with(folder, name, |folder| {
        let code = name[..2].to_uppercase();
        folder.write(
            "branch-codes.json",
            text_of(&json!({
                "recordSchemaVersion": 1, "type": "branchCodes", "codes": { name: code }
            })),
        );
        change(folder);
    });
}

/// [`branch_with`] from before the ID system, without a Branch Code.
fn old_branch_with(folder: &ProjectFixture, name: &str, change: impl FnOnce(&ProjectFixture)) {
    {
        let repository = git(folder);
        let head = repository.head().unwrap().peel_to_commit().unwrap();
        repository.branch(name, &head, false).unwrap();
    }
    checkout(folder, name);
    change(folder);
    commit_by_git(folder, name);
    checkout(folder, "main");
}

fn checkout(folder: &ProjectFixture, branch: &str) {
    let repository = git(folder);
    repository
        .set_head(&format!("refs/heads/{branch}"))
        .unwrap();
    repository
        .checkout_head(Some(CheckoutBuilder::new().force().remove_untracked(true)))
        .unwrap();
}

/// Commits everything in `folder`, by Git alone.
fn commit_by_git(folder: &ProjectFixture, message: &str) {
    let repository = git(folder);
    let mut index = repository.index().unwrap();
    index.add_all(["*"], IndexAddOption::DEFAULT, None).unwrap();
    index.update_all(["*"], None).unwrap();
    index.write().unwrap();
    let tree = repository.find_tree(index.write_tree().unwrap()).unwrap();
    let author = repository.signature().unwrap();
    let parent = repository
        .head()
        .ok()
        .map(|head| head.peel_to_commit().unwrap());
    let parents: Vec<_> = parent.iter().collect();
    repository
        .commit(Some("HEAD"), &author, &author, message, &tree, &parents)
        .unwrap();
}

/// Puts the branch `name` to the commit `commit_id`, without touching the project folder.
fn move_branch(folder: &ProjectFixture, name: &str, commit_id: &str) {
    let repository = git(folder);
    repository
        .reference(
            &format!("refs/heads/{name}"),
            Oid::from_str(commit_id).unwrap(),
            true,
            "test",
        )
        .unwrap();
}

/// Puts the files of the project folder and its index to the commit `commit_id`; the branch stays
/// where it is, as if a commit had not reached the folder yet.
fn write_files_of(folder: &ProjectFixture, commit_id: &str) {
    let repository = git(folder);
    let commit = repository
        .find_object(Oid::from_str(commit_id).unwrap(), None)
        .unwrap();
    repository
        .checkout_tree(&commit, Some(CheckoutBuilder::new().force()))
        .unwrap();
}

/// A bare repository with `branches` of `folder`, the Remote of `folder` too.
fn remote_of(folder: &ProjectFixture, branches: &[&str]) -> ProjectFixture {
    let remote = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    push(folder, &remote, branches);
    remote
}

fn push(folder: &ProjectFixture, remote: &ProjectFixture, branches: &[&str]) {
    let references: Vec<String> = branches
        .iter()
        .map(|branch| format!("refs/heads/{branch}:refs/heads/{branch}"))
        .collect();
    git(folder)
        .remote_anonymous(&remote.path().to_string_lossy())
        .unwrap()
        .push(&references, None)
        .unwrap();
}

fn clone_of(remote: &ProjectFixture) -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&remote.path().to_string_lossy(), folder.path()).unwrap();
    set_test_author(folder.path());
    folder
}

fn rename_upper_storey(folder: &ProjectFixture, name: &str) {
    change_record(folder, "storeys.json", |json| {
        json["storeys"][1]["name"] = json!(name);
    });
}

/// Another Storey above all, without a View, as an earlier Formwerk made it.
fn add_storey(folder: &ProjectFixture, id: &str) {
    change_record(folder, "storeys.json", |json| {
        json["storeys"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "id": id, "name": "Dach", "elevation": 6.0 }));
    });
}

/// The file `path` as the first change of its supplied entries by an earlier Formwerk wrote it,
/// with `change` in them: only the first three Umbau-Filters, or both Modellansichtsoptionen.
fn write_entries(
    folder: &ProjectFixture,
    prefix: &str,
    path: &str,
    change: impl FnOnce(&mut Vec<Value>),
) {
    let state = load_project(folder.path()).unwrap();
    let mut entries: Vec<Value> = if path == FILTERS {
        ["Alle", "Neu und Bestand", "Abbruch und Bestand"]
            .iter()
            .zip([[true, true, true], [true, true, false], [true, false, true]])
            .enumerate()
            .map(|(index, (name, [existing, new, demolish]))| {
                json!({
                    "id": format!("{prefix}-{:03}", index + 1), "name": name,
                    "existing": { "visible": existing }, "new": { "visible": new },
                    "demolish": { "visible": demolish }
                })
            })
            .collect()
    } else {
        migrated_entries(&state, path)
    };
    let count = entries.len();
    change(&mut entries);
    folder.write(
        path,
        text_of(&json!({ "recordSchemaVersion": 1, "entries": entries })),
    );
    let mut counters = if folder.path().join("id-counters.json").exists() {
        record(folder, "id-counters.json")
    } else {
        json!({ "recordSchemaVersion": 1, "type": "idCounters", "counters": {} })
    };
    counters["counters"][prefix] = json!(count);
    folder.write("id-counters.json", text_of(&counters));
}

/// The entries the migration writes into the file `path`.
fn migrated_entries(state: &ProjectSnapshot, path: &str) -> Vec<Value> {
    let (_, records) = migrate_views(state, &ViewIds::of(&[state], &[]), None);
    let text = records
        .iter()
        .find(|record| record.path() == Path::new(path))
        .and_then(|record| record.after())
        .unwrap();
    let json: Value = serde_json::from_str(text).unwrap();
    json["entries"].as_array().unwrap().clone()
}

fn change_record(folder: &ProjectFixture, path: &str, change: impl FnOnce(&mut Value)) {
    let mut json = record(folder, path);
    change(&mut json);
    folder.write(path, text_of(&json));
}

fn text_of(json: &Value) -> String {
    format!("{}\n", serde_json::to_string_pretty(json).unwrap())
}

fn commit(title: &str) -> SwitchChoice {
    SwitchChoice::Commit {
        title: title.to_string(),
        description: String::new(),
    }
}

fn open(orchestrator: &mut Orchestrator, folder: &ProjectFixture) -> ProjectState {
    orchestrator.open_project(folder.path()).unwrap()
}

/// Merges `source` into the current branch without an answer that counts against it.
fn merge(orchestrator: &mut Orchestrator, source: &str) -> ProjectState {
    orchestrator.merge_start(source).unwrap();
    finish(orchestrator)
}

fn finish(orchestrator: &mut Orchestrator) -> ProjectState {
    orchestrator.merge_keep_all().unwrap();
    orchestrator.merge_take_all_without_conflict().unwrap();
    orchestrator.merge_finish().unwrap()
}

/// The project has no Validation Error or Warning, every Storey has its View, nothing waits and
/// nothing is uncommitted.
#[track_caller]
fn assert_migrated(state: &ProjectState, orchestrator: &Orchestrator) {
    assert_eq!(state.id_migration_pending, None);
    assert!(state.diagnostics.is_empty(), "{:?}", state.diagnostics);
    assert!(orchestrator.working_changes().unwrap().entries.is_empty());
    let snapshot = load_project(&state.folder).unwrap();
    assert!(!needs_view_migration(&snapshot));
}

/// Name of the current branch.
fn current_branch(orchestrator: &Orchestrator) -> String {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.current)
        .unwrap()
        .name
}

/// The JSON of the record at `path` in the project folder.
fn record(folder: &ProjectFixture, path: &str) -> Value {
    serde_json::from_slice(&std::fs::read(folder.path().join(path)).unwrap()).unwrap()
}

/// What `git status` lists, without what `.gitignore` names; sorted.
fn git_status(folder: &ProjectFixture) -> Vec<String> {
    let repository = git(folder);
    let mut options = StatusOptions::new();
    options.include_untracked(true).recurse_untracked_dirs(true);
    let mut paths: Vec<String> = repository
        .statuses(Some(&mut options))
        .unwrap()
        .iter()
        .map(|entry| entry.path().unwrap().to_string())
        .collect();
    paths.sort();
    paths
}

/// The floor plan View of each Storey in the last commit of `branch`, by the ID of the Storey;
/// none has two.
#[track_caller]
fn views_on(folder: &ProjectFixture, branch: &str) -> BTreeMap<String, String> {
    let repository = git(folder);
    let tree = last_commit(&repository, branch).tree().unwrap();
    let mut views = BTreeMap::new();
    tree.walk(TreeWalkMode::PreOrder, |folder, entry| {
        if folder.starts_with("views/") && entry.name() == Some("view.json") {
            let blob = entry
                .to_object(&repository)
                .unwrap()
                .peel_to_blob()
                .unwrap();
            let view: Value = serde_json::from_slice(blob.content()).unwrap();
            assert_eq!(view["viewType"], "floorPlan", "{view}");
            let text = |field: &str| view[field].as_str().unwrap().to_string();
            let other = views.insert(text("storeyRef"), text("id"));
            assert_eq!(other, None, "one View per Storey");
        }
        TreeWalkResult::Ok
    })
    .unwrap();
    views
}

fn map(entries: &[(&str, &str)]) -> BTreeMap<String, String> {
    entries
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

/// The message of the last commit of the local branch `branch`.
fn message_on(folder: &ProjectFixture, branch: &str) -> String {
    let repository = git(folder);
    last_commit(&repository, branch)
        .message()
        .unwrap()
        .to_string()
}

/// The titles of the commits of the local branch `branch`, the newest first.
fn titles(folder: &ProjectFixture, branch: &str) -> Vec<String> {
    let repository = git(folder);
    let mut next = Some(last_commit(&repository, branch));
    let mut titles = Vec::new();
    while let Some(commit) = next {
        titles.push(commit.summary().unwrap().to_string());
        next = commit.parent(0).ok();
    }
    titles
}

/// The last commit of the local branch `branch`.
fn tip(folder: &ProjectFixture, branch: &str) -> String {
    let repository = git(folder);
    last_commit(&repository, branch).id().to_string()
}

/// The commit before the last one of the local branch `branch`.
fn parent(folder: &ProjectFixture, branch: &str) -> String {
    let repository = git(folder);
    let parent = last_commit(&repository, branch).parent_id(0).unwrap();
    parent.to_string()
}

fn last_commit<'a>(repository: &'a Repository, branch: &str) -> git2::Commit<'a> {
    repository
        .find_branch(branch, BranchType::Local)
        .unwrap()
        .get()
        .peel_to_commit()
        .unwrap()
}

/// The text of the file `path` in the last commit of the local branch `branch`.
fn file_on(folder: &ProjectFixture, branch: &str, path: &str) -> Option<String> {
    let repository = git(folder);
    let tree = last_commit(&repository, branch).tree().unwrap();
    let entry = tree.get_path(Path::new(path)).ok()?;
    let blob = entry
        .to_object(&repository)
        .unwrap()
        .peel_to_blob()
        .unwrap();
    Some(String::from_utf8(blob.content().to_vec()).unwrap())
}

fn git(folder: &ProjectFixture) -> Repository {
    Repository::open(folder.path()).unwrap()
}
