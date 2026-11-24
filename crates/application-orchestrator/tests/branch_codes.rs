//! Branch Codes (#455, ADR 0019), at Seam B (ADR 0001): a new branch gets its code in
//! `branch-codes.json` and a commit of its own, the dialog's suggestion and check know the
//! codes of the current state, `main`, every local branch and, after a Fetch, every branch of
//! the Remote, and „Kürzel ändern“ is a commit too. Real Project Kernel and libgit2; the
//! Remote is a local bare repository, a second project folder cloned from it the second
//! computer. Like `branches.rs`, this test program hides the machine's Git configuration and
//! sets the author in each repository.

use std::sync::Mutex;

use application_orchestrator::{
    BranchCodeSuggestion, ModelBranch, Orchestrator, ParameterSetting, SwitchChoice,
    connect_remote, fetch_remote, push_remote,
};
use git2::{Repository, RepositoryInitOptions};

mod support;
use support::{
    FakeEngine, ProjectFixture, UserDataFolder, assert_accepted, hide_machine_git_configuration,
    set_test_author, wall_from,
};

const FORM_RULE: &str =
    "erlaubt sind 1 bis 4 Zeichen, Großbuchstaben und Ziffern, mit einem Buchstaben am Anfang.";

#[test]
fn a_new_branch_with_a_code_gets_a_commit_that_adds_only_its_entry() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let first = head(&orchestrator);
    raise_wall_to_3_m(&mut orchestrator);

    let branches = orchestrator.create_branch("variante", Some("DV")).unwrap();

    assert_eq!(
        branches,
        [
            branch("main", &first, false, None),
            branch("variante", &head(&orchestrator), true, Some("DV")),
        ]
    );
    let history = orchestrator.history(0, 10).unwrap();
    assert_eq!(history[0].title, "Branch variante angelegt (Kürzel DV)");
    assert_eq!(history[0].parents, [first]);
    assert_eq!(history[0].branches, ["variante"]);
    assert_eq!(
        std::fs::read_to_string(folder.path().join("branch-codes.json")).unwrap(),
        r#"{
  "recordSchemaVersion": 1,
  "type": "branchCodes",
  "codes": {
    "variante": "DV"
  }
}
"#
    );
    // The commit holds the entry only: the raised wall is still a Working Change.
    assert_eq!(changed_entities(&orchestrator), ["wall-001"]);
    assert_eq!(
        orchestrator.current_branch_code().unwrap().as_deref(),
        Some("DV")
    );
    // `main` has no entry.
    orchestrator
        .switch_branch("main", Some(SwitchChoice::Discard))
        .unwrap();
    assert_eq!(orchestrator.current_branch_code().unwrap(), None);
    assert_eq!(
        std::fs::read_to_string(folder.path().join("branch-codes.json")).unwrap(),
        "{\n  \"recordSchemaVersion\": 1,\n  \"type\": \"branchCodes\",\n  \"codes\": {}\n}\n"
    );
}

#[test]
fn a_code_of_the_wrong_form_is_refused_and_nothing_is_created() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    for code in ["dv", "1A", "ABCDE", "", "D-V"] {
        let message = format!("Das Kürzel „{code}“ ist ungültig: {FORM_RULE}");
        assert_eq!(
            orchestrator
                .check_branch_code(code, None)
                .unwrap()
                .as_deref(),
            Some(message.as_str())
        );
        assert_eq!(
            orchestrator
                .create_branch("variante", Some(code))
                .unwrap_err()
                .to_string(),
            message
        );
    }

    assert_eq!(branch_names(&orchestrator), ["main"]);
}

#[test]
fn the_suggestion_follows_the_name_and_a_taken_code_gets_a_digit() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let suggest = |orchestrator: &Orchestrator, name: &str| {
        orchestrator.suggest_branch_code(name).unwrap().code
    };

    assert_eq!(suggest(&orchestrator, "dach-variante"), "DV");
    assert_eq!(suggest(&orchestrator, "dachvariante"), "DA");
    assert_eq!(suggest(&orchestrator, "Dach_Variante/ost"), "DVO");
    assert_eq!(suggest(&orchestrator, "dachVarianteOstFassade"), "DVO");
    assert_eq!(suggest(&orchestrator, "variante2"), "VA");
    assert_eq!(suggest(&orchestrator, "x"), "X");
    assert_eq!(suggest(&orchestrator, "2024"), "BR");
    assert_eq!(
        orchestrator.suggest_branch_code("dach-variante").unwrap(),
        BranchCodeSuggestion {
            code: "DV".to_string(),
            message: None,
        }
    );

    orchestrator.create_branch("dach-variante", None).unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(suggest(&orchestrator, "dach-variante"), "DV2");
    assert_eq!(suggest(&orchestrator, "dritte-variante"), "DV2");
    orchestrator
        .create_branch("dach-version", Some("DV2"))
        .unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(suggest(&orchestrator, "dach-variante"), "DV3");
}

#[test]
fn without_a_code_the_suggestion_is_used() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);

    let branches = orchestrator.create_branch("dach-variante", None).unwrap();

    assert_eq!(
        branches[0].branch_code.as_deref(),
        Some("DV"),
        "{branches:?}"
    );
    assert_eq!(
        orchestrator.history(0, 1).unwrap()[0].title,
        "Branch dach-variante angelegt (Kürzel DV)"
    );
}

#[test]
fn a_code_of_another_branch_is_refused_wherever_that_branch_is_known() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    // Back on `main`, whose record does not know the code: the tip of the local branch does.
    orchestrator.switch_branch("main", None).unwrap();

    let taken = "Das Kürzel „DV“ hat schon der Branch „dachvariante“.";
    assert_eq!(
        orchestrator
            .check_branch_code("DV", None)
            .unwrap()
            .as_deref(),
        Some(taken)
    );
    assert_eq!(
        orchestrator
            .create_branch("keller", Some("DV"))
            .unwrap_err()
            .to_string(),
        taken
    );
    assert_eq!(branch_names(&orchestrator), ["dachvariante", "main"]);
    assert_eq!(orchestrator.check_branch_code("DW", None).unwrap(), None);
}

#[test]
fn a_code_of_a_remote_branch_is_refused_after_the_fetch_only() {
    hide_machine_git_configuration();
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let remote = bare_repository();
    let orchestrator = Mutex::new(committed_project_with_a_wall(&user_data, &folder));
    connect_remote(&orchestrator, &address(&remote)).unwrap();
    a_branch_on_a_second_computer(&user_data, &remote, "fassade", "FA");
    let check = |code: &str| {
        orchestrator
            .lock()
            .unwrap()
            .check_branch_code(code, None)
            .unwrap()
    };

    // Without a Fetch only what is known locally counts.
    assert_eq!(check("FA"), None);

    fetch_remote(&orchestrator).unwrap();

    assert_eq!(
        check("FA").as_deref(),
        Some("Das Kürzel „FA“ hat schon der Branch „fassade“.")
    );
    assert_eq!(
        orchestrator
            .lock()
            .unwrap()
            .suggest_branch_code("fassade")
            .unwrap()
            .code,
        "FA2"
    );
    assert_eq!(
        orchestrator
            .lock()
            .unwrap()
            .create_branch("flur", Some("FA"))
            .unwrap_err()
            .to_string(),
        "Das Kürzel „FA“ hat schon der Branch „fassade“."
    );
    // The branch of the Remote shows its code in the list, though it is not local yet.
    let listed = orchestrator.lock().unwrap().branches().unwrap();
    let fassade = listed
        .iter()
        .find(|branch| branch.name == "fassade")
        .unwrap();
    assert!(fassade.remote_only);
    assert_eq!(fassade.branch_code.as_deref(), Some("FA"));
}

#[test]
fn changing_the_code_makes_a_commit_and_keeps_the_ids_of_the_branch() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 4.0], [4.0, 4.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Zweite Wand", "").unwrap();
    let before = head(&orchestrator);
    let walls_before = wall_folders(folder.path());

    let branches = orchestrator.set_branch_code("dachvariante", "DX").unwrap();

    assert_eq!(branches[0].branch_code.as_deref(), Some("DX"));
    let history = orchestrator.history(0, 1).unwrap();
    assert_eq!(
        history[0].title,
        "Kürzel von dachvariante geändert (DV → DX)"
    );
    assert_eq!(history[0].parents, [before]);
    assert_eq!(
        std::fs::read_to_string(folder.path().join("branch-codes.json")).unwrap(),
        "{\n  \"recordSchemaVersion\": 1,\n  \"type\": \"branchCodes\",\n  \"codes\": {\n    \"dachvariante\": \"DX\"\n  }\n}\n"
    );
    assert_eq!(wall_folders(folder.path()), walls_before);
    assert_eq!(
        orchestrator.current_branch_code().unwrap().as_deref(),
        Some("DX")
    );
    assert_eq!(changed_entities(&orchestrator), Vec::<String>::new());
    // The old code is free again for a new branch of the current state.
    assert_eq!(orchestrator.check_branch_code("DV", None).unwrap(), None);
}

#[test]
fn the_own_code_may_stay_and_a_code_of_another_branch_or_a_wrong_form_is_refused_when_changing() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("keller", Some("KE")).unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    let before = head(&orchestrator);

    assert_eq!(
        orchestrator
            .check_branch_code("DV", Some("dachvariante"))
            .unwrap(),
        None
    );
    let unchanged = orchestrator.set_branch_code("dachvariante", "DV").unwrap();
    assert_eq!(unchanged[0].commit_id.as_deref(), Some(before.as_str()));
    assert_eq!(
        orchestrator
            .set_branch_code("dachvariante", "KE")
            .unwrap_err()
            .to_string(),
        "Das Kürzel „KE“ hat schon der Branch „keller“."
    );
    assert_eq!(
        orchestrator
            .set_branch_code("dachvariante", "dx")
            .unwrap_err()
            .to_string(),
        format!("Das Kürzel „dx“ ist ungültig: {FORM_RULE}")
    );
    // Only the current branch can change its code, and `main` has none.
    assert_eq!(
        orchestrator
            .set_branch_code("keller", "KX")
            .unwrap_err()
            .to_string(),
        "Das Kürzel lässt sich nur für den aktuellen Branch ändern."
    );
    orchestrator.switch_branch("main", None).unwrap();
    assert_eq!(
        orchestrator
            .set_branch_code("main", "MA")
            .unwrap_err()
            .to_string(),
        "Der Branch „main“ hat kein Kürzel."
    );
    assert_eq!(
        head(&orchestrator),
        orchestrator_head_of(&orchestrator, "main")
    );
}

#[test]
fn branch_here_creates_the_branch_at_that_commit_with_the_entry_commit_on_top() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    let first = head(&orchestrator);
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 4.0], [4.0, 4.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Zweite Wand", "").unwrap();

    let state = orchestrator
        .create_branch_at("alt", Some("AL"), &first, None)
        .unwrap();

    assert_eq!(state.storeys[0].id, "storey-ground");
    let history = orchestrator.history(0, 10).unwrap();
    let entry = history
        .iter()
        .find(|commit| commit.branches == ["alt"])
        .unwrap();
    assert_eq!(entry.title, "Branch alt angelegt (Kürzel AL)");
    assert_eq!(entry.parents, std::slice::from_ref(&first));
    let listed = orchestrator.branches().unwrap();
    assert_eq!(
        listed
            .iter()
            .map(|branch| (branch.name.as_str(), branch.branch_code.as_deref()))
            .collect::<Vec<_>>(),
        [("alt", Some("AL")), ("main", None)]
    );
    assert_eq!(
        orchestrator.current_branch_code().unwrap().as_deref(),
        Some("AL")
    );
    assert_eq!(
        orchestrator
            .create_branch_at("zweit", Some("al"), &first, None)
            .unwrap_err()
            .to_string(),
        format!("Das Kürzel „al“ ist ungültig: {FORM_RULE}")
    );
    assert_eq!(branch_names(&orchestrator), ["alt", "main"]);
}

#[test]
fn merging_a_branch_into_main_brings_its_code_along_without_a_question() {
    let user_data = UserDataFolder::new();
    let folder = ProjectFixture::empty_folder("Musterhaus");
    let mut orchestrator = committed_project_with_a_wall(&user_data, &folder);
    orchestrator.create_branch("keller", Some("KE")).unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator
        .create_branch("dachvariante", Some("DV"))
        .unwrap();
    raise_wall_to_3_m(&mut orchestrator);
    orchestrator.model_commit("Höher", "").unwrap();
    orchestrator.switch_branch("main", None).unwrap();
    orchestrator.merge_start("dachvariante").unwrap();
    orchestrator.merge_keep_all().unwrap();
    let state = orchestrator.merge_take_all_without_conflict().unwrap();

    // The record is no entry of the merge, neither before nor in the result.
    let result = state.result.as_ref().unwrap();
    assert_eq!(
        result
            .entries
            .iter()
            .map(|entry| entry.entity_id.as_str())
            .collect::<Vec<_>>(),
        ["wall-001"]
    );
    orchestrator.merge_finish().unwrap();

    assert_eq!(
        std::fs::read_to_string(folder.path().join("branch-codes.json")).unwrap(),
        "{
  \"recordSchemaVersion\": 1,
  \"type\": \"branchCodes\",
  \"codes\": {
    \"dachvariante\": \"DV\"
  }
}
"
    );
    // `main` keeps the code of the branch: it stays reserved, here for a new branch.
    assert_eq!(
        orchestrator
            .check_branch_code("DV", None)
            .unwrap()
            .as_deref(),
        Some("Das Kürzel „DV“ hat schon der Branch „dachvariante“.")
    );
    assert_eq!(orchestrator.current_branch_code().unwrap(), None);
}

/// The names of the folders under `objects/` of the project in `folder`, sorted.
fn wall_folders(folder: &std::path::Path) -> Vec<String> {
    let mut names = std::fs::read_dir(folder.join("objects"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect::<Vec<_>>();
    names.sort();
    names
}

/// A second computer: clones `remote`, creates the branch `name` with the code `code` and
/// pushes it.
fn a_branch_on_a_second_computer(
    user_data: &UserDataFolder,
    remote: &ProjectFixture,
    name: &str,
    code: &str,
) {
    let folder = ProjectFixture::empty_folder("Zweiter Rechner");
    Repository::clone(&address(remote), folder.path()).unwrap();
    set_test_author(folder.path());
    let mut orchestrator = support::orchestrator(user_data);
    orchestrator.open_project(folder.path()).unwrap();
    orchestrator.create_branch(name, Some(code)).unwrap();
    push_remote(&Mutex::new(orchestrator)).unwrap();
}

fn bare_repository() -> ProjectFixture {
    let folder = ProjectFixture::empty_folder("remote.git");
    Repository::init_opts(
        folder.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .unwrap();
    folder
}

/// The address of the repository in `folder` as a Remote: its path.
fn address(folder: &ProjectFixture) -> String {
    folder.path().to_string_lossy().into_owned()
}

/// A new project in `folder` with the wall wall-001 from (0, 0) to (4, 0), 2.8 m high, in its
/// first Model Commit on `main`.
fn committed_project_with_a_wall(
    user_data: &UserDataFolder,
    folder: &ProjectFixture,
) -> Orchestrator {
    let mut orchestrator = orchestrator(user_data);
    orchestrator.create_project(folder.path()).unwrap();
    set_test_author(folder.path());
    assert_accepted(
        &orchestrator
            .create_wall(&wall_from([0.0, 0.0], [4.0, 0.0]))
            .unwrap(),
    );
    orchestrator.model_commit("Erste Wand", "").unwrap();
    orchestrator
}

/// „Einstellungen ändern“: wall-001 gets the height 3 m.
fn raise_wall_to_3_m(orchestrator: &mut Orchestrator) {
    assert_accepted(
        &orchestrator
            .change_object_parameters(
                &["wall-001".to_string()],
                &[ParameterSetting::number("height", 3.0)],
            )
            .unwrap(),
    );
}

fn branch(name: &str, commit_id: &str, current: bool, code: Option<&str>) -> ModelBranch {
    ModelBranch {
        name: name.to_string(),
        commit_id: Some(commit_id.to_string()),
        current,
        upstream: None,
        remote_only: false,
        branch_code: code.map(str::to_string),
    }
}

fn branch_names(orchestrator: &Orchestrator) -> Vec<String> {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .map(|branch| branch.name)
        .collect()
}

/// ID of the last commit of the current branch.
fn head(orchestrator: &Orchestrator) -> String {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.current)
        .and_then(|branch| branch.commit_id)
        .expect("a current branch with a commit")
}

/// ID of the last commit of the branch `name`.
fn orchestrator_head_of(orchestrator: &Orchestrator, name: &str) -> String {
    orchestrator
        .branches()
        .unwrap()
        .into_iter()
        .find(|branch| branch.name == name)
        .and_then(|branch| branch.commit_id)
        .expect("a branch with a commit")
}

/// IDs of the entities in the Working Changes.
fn changed_entities(orchestrator: &Orchestrator) -> Vec<String> {
    orchestrator
        .working_changes()
        .unwrap()
        .entries
        .into_iter()
        .map(|entry| entry.entity_id)
        .collect()
}

fn orchestrator(user_data: &UserDataFolder) -> Orchestrator {
    hide_machine_git_configuration();
    support::orchestrator_with(FakeEngine::new(), user_data)
}
