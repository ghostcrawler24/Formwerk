//! Paritäts-Seam (ADR 0001): a test at Seam B plays calls of `BackendClient` in a new project
//! and keeps their answers as a Golden File in `app/tests/parity/`, which
//! `app/tests/parity.test.ts` plays against the mock. The file holds what the mock must
//! answer the same: the calls as the UI sends them and, of each answer, its status, message,
//! notice, report and Change Entries, and of the project state its name, units, Storeys,
//! diagnostics, Undo Steps and, per scene, the walls, the slabs and the openings (where there
//! are some) and the outlines of the floor plan (see [`state_view`]). The meshes stay out:
//! [`FakeEngine`](super::FakeEngine) builds no real geometry. The project folder stays out
//! as well, and the values TypeScript takes as optional are left out when they are the
//! standard (see [`wall_view`]).
//!
//! The Remote (#405) is a local bare repository made for the file; the calls and answers
//! name it [`REMOTE_ADDRESS`] instead of its path.
//!
//! A file that no longer matches fails the test; write the files anew with
//! `FORMWERK_UPDATE_PARITY=1 cargo test -p application-orchestrator --test parity`
//! and check them in.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use application_orchestrator::{
    CadAttributeKind, ChangeResult, CommentThread, CompareModelScene, CompareScene, ErrorMessage,
    HistoryCommit, MergeModelScene, MergeScene, MergeScenes, MergeState, ModelBranch, Note,
    Orchestrator, ProjectState, PullOutcome, connect_remote, fetch_remote, pull_remote,
    push_remote,
};
use git2::{Repository, RepositoryInitOptions};
use serde::de::DeserializeOwned;
use serde_json::{Map, Value, json};

use super::{ProjectFixture, UserDataFolder, orchestrator, set_test_author};

/// The address of the Remote in the calls and answers of a Golden File (#405): the path of
/// the bare repository of the test, which differs from run to run.
pub const REMOTE_ADDRESS: &str = "<remote>";

/// The environment variable that writes the Golden Files anew instead of checking them.
pub const UPDATE_PARITY: &str = "FORMWERK_UPDATE_PARITY";

/// A call of `BackendClient`: the name of its method and its arguments, as the UI sends them.
pub fn call(method: &str, args: Value) -> (String, Value) {
    (method.to_string(), args)
}

/// Creates a new project in a folder named `folder`, plays `calls` in it and checks that
/// `app/tests/parity/<folder>.json` holds the answers; with [`UPDATE_PARITY`] set, writes
/// the file instead. `about` says what the file shows.
#[track_caller]
pub fn check_parity(folder: &str, about: &str, calls: &[(String, Value)]) {
    check_parity_with_freeforms(folder, about, &[], calls);
}

/// Like [`check_parity`] in a project that holds the Freiformen `freeforms` from the start
/// (#642), which no call creates: each an entry of the Bauteil-Liste with `id`, `objectType`,
/// `layerRef` and `storeyId` or `hostId`, from which its record is written. They are in a Model
/// Commit, and the file holds them as `components`, for the list of the mock.
#[track_caller]
pub fn check_parity_with_freeforms(
    folder: &str,
    about: &str,
    freeforms: &[Value],
    calls: &[(String, Value)],
) {
    let user_data = UserDataFolder::new();
    let project = ProjectFixture::empty_folder(folder);
    let remote = ProjectFixture::empty_folder(&format!("{folder}.git"));
    Repository::init_opts(
        remote.path(),
        RepositoryInitOptions::new().bare(true).initial_head("main"),
    )
    .expect("the bare repository should be created");
    let remote_path = remote.path().to_string_lossy().into_owned();
    let orchestrator = Mutex::new(orchestrator(&user_data));
    let start = answer(
        orchestrator
            .lock()
            .unwrap()
            .create_project(project.path())
            .map(|state| state_view(&state))
            .map_err(ErrorMessage::from),
    );
    // For a file with a Model Commit (#357): the author in the project's own configuration,
    // which comes before that of the machine.
    if start["status"] == "ok" {
        set_test_author(project.path());
    }
    let start = if freeforms.is_empty() {
        start
    } else {
        write_freeforms(&project, freeforms);
        let mut orchestrator = orchestrator.lock().unwrap();
        orchestrator
            .model_commit("Freiformen", "")
            .expect("the Freiformen should be committed");
        answer(
            orchestrator
                .open_project(project.path())
                .map(|state| state_view(&state))
                .map_err(ErrorMessage::from),
        )
    };
    // The history (#362) orders commits of branches of their own by time, which Git keeps in
    // whole seconds; in a file with the history, every commit gets a second of its own, so its
    // order does not hang on how fast the calls run (#453).
    let shows_history = calls.iter().any(|(method, _)| method == "history");
    let steps: Vec<Value> = calls
        .iter()
        .map(|(method, args)| {
            let args = args
                .as_array()
                .expect("the arguments of a call are an array");
            let step = json!({
                "call": method,
                "args": args,
                "answer": answer(play_remote(&orchestrator, method, args, &remote_path)
                    .unwrap_or_else(|| play(&mut orchestrator.lock().unwrap(), method, args))),
            });
            if shows_history {
                wait_past_the_newest_commit(project.path());
            }
            step
        })
        .collect();
    let mut golden = json!({ "about": about, "folder": folder });
    if !freeforms.is_empty() {
        golden["components"] = json!(freeforms);
    }
    golden["start"] = start;
    golden["steps"] = json!(steps);
    let text = serde_json::to_string_pretty(&golden).expect("the Golden File is JSON") + "\n";

    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../app/tests/parity")
        .join(format!("{folder}.json"));
    if env::var_os(UPDATE_PARITY).is_some() {
        fs::create_dir_all(path.parent().expect("the file lies in a folder"))
            .expect("the folder of the Golden Files should be writable");
        fs::write(&path, &text).expect("the Golden File should be writable");
    }
    // Compared without carriage returns, in case a checkout has them.
    let checked_in = fs::read_to_string(&path)
        .unwrap_or_default()
        .replace("\r\n", "\n");
    assert!(
        checked_in == text,
        "{} is out of date. Write it anew with \
         `{UPDATE_PARITY}=1 cargo test -p application-orchestrator --test parity`.\n\
         Played:\n{text}",
        path.display()
    );
}

/// Writes the records of `freeforms` (see [`check_parity_with_freeforms`]) into `project`.
fn write_freeforms(project: &ProjectFixture, freeforms: &[Value]) {
    let host_of = |id: &str| {
        let entry = freeforms.iter().find(|entry| entry["id"] == id)?;
        entry["hostId"].as_str()
    };
    for entry in freeforms {
        let id = entry["id"].as_str().expect("a Freiform has an ID");
        let mut top = id;
        while let Some(host) = host_of(top) {
            top = host;
        }
        let (role, references, frame, file_name) = match host_of(id) {
            Some(host) => ("subblock", json!({ "hostRef": host }), "host", id),
            None => {
                let references = json!({ "baseStorey": entry["storeyId"] });
                ("block", references, "project", "object")
            }
        };
        let record = json!({
            "id": id,
            "recordSchemaVersion": 1,
            "type": entry["objectType"],
            "role": role,
            "layerRef": entry["layerRef"],
            "references": references,
            "placement": { "coordinateFrame": frame },
            "parameters": { "size": [0.8, 0.2, 0.2] },
        });
        project.write(
            &format!("objects/{top}/{file_name}.json"),
            record.to_string(),
        );
    }
}

/// Waits until the clock has left the second of the newest commit of a branch in
/// `project_folder`, so that the next commit gets a later time (#453).
fn wait_past_the_newest_commit(project_folder: &Path) {
    let Ok(repository) = Repository::open(project_folder) else {
        return;
    };
    let newest = repository
        .branches(None)
        .expect("the branches can be read")
        .filter_map(|entry| entry.ok()?.0.get().peel_to_commit().ok())
        .map(|commit| commit.time().seconds())
        .max();
    let Some(newest) = newest else {
        return;
    };
    loop {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("the clock is after 1970");
        let Some(rest) =
            Duration::from_secs(u64::try_from(newest + 1).unwrap_or(0)).checked_sub(now)
        else {
            return;
        };
        thread::sleep(rest);
    }
}

/// Plays the call `method` of the Remote (#405) with `args` like the Tauri command of the
/// same name, outside the lock as the command does; `None` for another call.
/// [`REMOTE_ADDRESS`] stands for `remote_path`, in the calls and the answers.
fn play_remote(
    orchestrator: &Mutex<Orchestrator>,
    method: &str,
    args: &[Value],
    remote_path: &str,
) -> Option<Result<Value, ErrorMessage>> {
    let branches = match method {
        "connectRemote" => {
            let address = arg::<String>(args, 0).replace(REMOTE_ADDRESS, remote_path);
            connect_remote(orchestrator, &address)
        }
        "fetchRemote" => fetch_remote(orchestrator),
        "pushRemote" => push_remote(orchestrator),
        // Pull (#406) answers with what it did: the Model Branches, the state of the project
        // or the merge, each in its view.
        "pullRemote" => {
            return Some(
                pull_remote(orchestrator, arg(args, 0))
                    .map(|pulled| match pulled {
                        PullOutcome::UpToDate { branches } => {
                            json!({ "kind": "upToDate", "branches": branches_view(&branches) })
                        }
                        PullOutcome::FastForwarded { project } => {
                            json!({ "kind": "fastForwarded", "project": state_view(&project) })
                        }
                        PullOutcome::Merging { merge, moved } => {
                            let mut merge = serde_json::to_value(merge).expect("a merge is JSON");
                            without_entry_keys(&mut merge);
                            let mut pulled = json!({ "kind": "merging", "merge": merge });
                            if !moved.is_empty() {
                                pulled["moved"] = json!(moved);
                            }
                            pulled
                        }
                    })
                    .map_err(ErrorMessage::from),
            );
        }
        "remote" => {
            return Some(
                orchestrator
                    .lock()
                    .unwrap()
                    .remote()
                    .map(|remote| {
                        remote.map_or(Value::Null, |remote| {
                            json!({ "address": remote.address.replace(remote_path, REMOTE_ADDRESS) })
                        })
                    })
                    .map_err(ErrorMessage::from),
            );
        }
        _ => return None,
    };
    Some(
        branches
            .map(|branches| branches_view(&branches))
            .map_err(ErrorMessage::from),
    )
}

/// Plays the call `method` with `args` like the Tauri command of the same name.
fn play(
    orchestrator: &mut Orchestrator,
    method: &str,
    args: &[Value],
) -> Result<Value, ErrorMessage> {
    // „Kopieren“ (#325) answers without a change.
    if method == "copyToClipboard" {
        return orchestrator
            .copy_to_clipboard(&arg::<Vec<String>>(args, 0))
            .map(|()| Value::Null)
            .map_err(ErrorMessage::from);
    }
    // Saving Werkzeug-Voreinstellungen likewise.
    if method == "saveToolPresets" {
        return orchestrator
            .save_tool_presets(&arg::<String>(args, 0), &arg::<Vec<_>>(args, 1))
            .map(|()| Value::Null)
            .map_err(ErrorMessage::from);
    }
    // The values of components answer with those of the group „Oberflächen“, as the standard
    // values of other fields differ between the core and the mock. Those of promoted details alone
    // answer as they are (#647).
    if method == "objectParameters"
        && arg::<Vec<String>>(args, 0)
            .iter()
            .all(|id| id.starts_with("part-"))
    {
        return orchestrator
            .object_parameters(&arg::<Vec<String>>(args, 0))
            .map(|values| serde_json::to_value(values).expect("values are JSON"))
            .map_err(ErrorMessage::from);
    }
    // The details of a window or door (#647) answer as they are.
    if method == "openingDetails" {
        return orchestrator
            .opening_details(&arg::<String>(args, 0))
            .map(|details| serde_json::to_value(details).expect("details are JSON"))
            .map_err(ErrorMessage::from);
    }
    if method == "objectParameters" {
        return orchestrator
            .object_parameters(&arg::<Vec<String>>(args, 0))
            .map(|mut values| {
                // A stair (#604) has none; it answers with all its values but the CAD Attributes.
                let stair = values.iter().any(|value| value.key == "walkingLineSide");
                values.retain(|value| {
                    if stair {
                        return !value.key.ends_with("Ref");
                    }
                    ["surface", "separateSides"].contains(&value.key.as_str())
                        || value.key.starts_with("sideSurfaces.")
                });
                serde_json::to_value(values).expect("values are JSON")
            })
            .map_err(ErrorMessage::from);
    }
    // „Kopieren“ in a view on a Model Branch (#389) likewise.
    if method == "branchCopyToClipboard" {
        return orchestrator
            .branch_copy_to_clipboard(&arg::<String>(args, 0), &arg::<Vec<String>>(args, 1))
            .map(|()| Value::Null)
            .map_err(ErrorMessage::from);
    }
    // A Model Commit answers with the ID of the commit, which differs from run to run, so
    // only whether it was made counts (#357).
    if method == "modelCommit" {
        return orchestrator
            .model_commit(&arg::<String>(args, 0), &arg::<String>(args, 1))
            .map(|_| Value::Null)
            .map_err(ErrorMessage::from);
    }
    // Setting, resetting, opening and closing a Saved View (#581, #583) answers with the state of
    // the project; a setting that says how a plan draws its components (#593) also with how each
    // draws them.
    if let "changeSavedView" | "resetSavedView" | "openSavedView" | "closeSavedView" = method {
        let id = arg::<String>(args, 0);
        return match method {
            "changeSavedView" => orchestrator.change_saved_view(&id, &arg::<Vec<_>>(args, 1)),
            "resetSavedView" => orchestrator.reset_saved_view(&id),
            "openSavedView" => orchestrator.open_saved_view(&id),
            _ => orchestrator.close_saved_view(&id),
        }
        .map(|state| match method {
            "changeSavedView" if changes_looks(&args[1]) => looks_view(&state),
            _ => state_view(&state),
        })
        .map_err(ErrorMessage::from);
    }
    // The Working Changes (#357) answer as they are.
    if method == "workingChanges" {
        return orchestrator
            .working_changes()
            .map(|changes| serde_json::to_value(changes).expect("Working Changes are JSON"))
            .map_err(ErrorMessage::from);
    }
    // The Bauteil-Liste (#642) answers with where the Freiformen and promoted details are: the mock lists only what
    // its folder gives.
    if method == "componentList" {
        return orchestrator
            .component_list()
            .map(|mut entries| {
                entries.sort_by(|one, other| one.id.cmp(&other.id));
                entries
                    .into_iter()
                    .filter(|entry| ["freeform", "part"].contains(&entry.object_type.as_str()))
                    .map(|entry| {
                        json!({ "id": entry.id, "hostId": entry.host_id, "storeyId": entry.storey_id })
                    })
                    .collect()
            })
            .map_err(ErrorMessage::from);
    }
    // „Nach Kriterien auswählen“ (#650) answers with the IDs in one order; the panel shows none.
    if method == "selectByCriteria" {
        return orchestrator
            .select_by_criteria(
                &arg::<Vec<_>>(args, 0),
                arg::<Option<String>>(args, 1).as_deref(),
                arg::<Option<String>>(args, 2).as_deref(),
            )
            .map(|mut hits| {
                hits.sort();
                Value::from(hits)
            })
            .map_err(ErrorMessage::from);
    }
    // The Comment Threads (#383) answer without the keys and times of their entries, which
    // differ from run to run.
    if method == "notes" {
        return orchestrator
            .notes()
            .map(|notes| notes_view(&notes))
            .map_err(ErrorMessage::from);
    }
    if method == "commentThreads" {
        return orchestrator
            .comment_threads()
            .map(|threads| comment_threads_view(&threads))
            .map_err(ErrorMessage::from);
    }
    // The Compare Mode (#386) answers without the ID of the commit compared with, which
    // differs from run to run, and without meshes; against a base and of a branch (#394).
    if method == "compareScene" {
        return orchestrator
            .compare_scene(
                &arg::<String>(args, 0),
                &arg(args, 1),
                arg::<Option<String>>(args, 2).as_deref(),
                arg::<Option<String>>(args, 3).as_deref(),
            )
            .map(|compared| compare_scene_view(&compared))
            .map_err(ErrorMessage::from);
    }
    // The Compare Mode of the 3D view (#390), likewise.
    if method == "compareModelScene" {
        return orchestrator
            .compare_model_scene(&arg(args, 0), arg::<Option<String>>(args, 1).as_deref())
            .map(|model| compare_model_scene_view(&model))
            .map_err(ErrorMessage::from);
    }
    // The Model Branches (#360) answer without the IDs of their commits, which differ from
    // run to run; switching answers with the state of the project on the other branch.
    if method == "branches"
        || method == "createBranch"
        || method == "deleteBranch"
        || method == "setBranchCode"
    {
        let branches = match method {
            "branches" => orchestrator.branches(),
            "setBranchCode" => {
                orchestrator.set_branch_code(&arg::<String>(args, 0), &arg::<String>(args, 1))
            }
            "createBranch" => orchestrator.create_branch(
                &arg::<String>(args, 0),
                arg::<Option<String>>(args, 1).as_deref(),
            ),
            _ => orchestrator.delete_branch(&arg::<String>(args, 0)),
        };
        return branches
            .map(|branches| branches_view(&branches))
            .map_err(ErrorMessage::from);
    }
    // The history (#362) answers without IDs and times, which differ from run to run; the
    // parents count as their number.
    if method == "history" {
        return orchestrator
            .history(arg::<u32>(args, 0), arg::<u32>(args, 1))
            .map(|commits| history_view(&commits))
            .map_err(ErrorMessage::from);
    }
    // The floor plan of a view on a Model Branch (#385) answers as a project state holds it.
    if method == "branchScene" {
        return orchestrator
            .branch_scene(
                &arg::<String>(args, 0),
                &arg::<String>(args, 1),
                arg::<Option<String>>(args, 2).as_deref(),
            )
            .map(|scene| scene_view(&serde_json::to_value(scene).expect("a scene is JSON")))
            .map_err(ErrorMessage::from);
    }
    // The 3D view of a view on a Model Branch (#393) answers by the components it shows, the
    // Comment Threads of a branch as `commentThreads` does.
    if method == "branchModelScene" {
        return orchestrator
            .branch_model_scene(&arg::<String>(args, 0))
            .map(|scene| {
                let mut ids: Vec<&str> = scene
                    .meshes
                    .iter()
                    .map(|mesh| mesh.entity_id.as_str())
                    .collect();
                ids.sort_unstable();
                ids.dedup();
                json!({ "components": ids })
            })
            .map_err(ErrorMessage::from);
    }
    if method == "branchCommentThreads" {
        return orchestrator
            .branch_comment_threads(&arg::<String>(args, 0))
            .map(|threads| comment_threads_view(&threads))
            .map_err(ErrorMessage::from);
    }
    // What the settings dialog of a view on a Model Branch names (#472): the Storeys a wall can
    // stand on, and the names of the Layer Combinations, the kind a new project has none of, as
    // the mock starts with other CAD Attributes than the core.
    if method == "branchParameterList" {
        return orchestrator
            .branch_parameter_list(&arg::<String>(args, 0), &arg::<String>(args, 1))
            .map(|list| {
                let storeys: Vec<&str> = list
                    .iter()
                    .filter(|parameter| parameter.key == "baseStorey")
                    .flat_map(|parameter| &parameter.options)
                    .map(|option| option.label.as_str())
                    .collect();
                json!({ "baseStorey": storeys })
            })
            .map_err(ErrorMessage::from);
    }
    if method == "branchCadAttributes" {
        return orchestrator
            .branch_cad_attributes(&arg::<String>(args, 0))
            .map(|lists| {
                let names: Vec<&str> = lists
                    .iter()
                    .filter(|list| list.kind == CadAttributeKind::LayerCombination)
                    .flat_map(|list| &list.entries)
                    .map(|entry| entry.name.as_str())
                    .collect();
                json!({ "layerCombination": names })
            })
            .map_err(ErrorMessage::from);
    }
    if method == "switchBranch" {
        return orchestrator
            .switch_branch(&arg::<String>(args, 0), arg(args, 1))
            .map(|state| state_view(&state))
            .map_err(ErrorMessage::from);
    }
    // The Branch Code (#455): the suggestion with its message and the check as a message or
    // `null`.
    if method == "suggestBranchCode" {
        return orchestrator
            .suggest_branch_code(&arg::<String>(args, 0))
            .map(|suggestion| serde_json::to_value(suggestion).expect("a suggestion is JSON"))
            .map_err(ErrorMessage::from);
    }
    if method == "checkBranchCode" {
        return orchestrator
            .check_branch_code(
                &arg::<String>(args, 0),
                arg::<Option<String>>(args, 1).as_deref(),
            )
            .map(Value::from)
            .map_err(ErrorMessage::from);
    }
    // The commits of a branch that stand in no other one (#361) answer as a number.
    if method == "unmergedCommits" {
        return orchestrator
            .unmerged_commits(&arg::<String>(args, 0))
            .map(Value::from)
            .map_err(ErrorMessage::from);
    }
    // The merge (#363) answers with its state as it is (it holds no ID of a commit) but for
    // the keys and times of the entries of Comment Threads (#395), finishing it with the state
    // of the project, aborting it with nothing.
    if let Some(merge) = play_merge(orchestrator, method, args) {
        return merge;
    }
    let result = match method {
        "createWall" => {
            orchestrator.create_wall_in(&arg(args, 0), arg::<Option<String>>(args, 1).as_deref())
        }
        "createWalls" => orchestrator.create_walls_in(
            &arg::<Vec<_>>(args, 0),
            arg(args, 1),
            arg::<Option<String>>(args, 2).as_deref(),
        ),
        "createSlab" => orchestrator.create_slab(&arg(args, 0)),
        "createSlabCutout" => orchestrator.create_slab_cutout(&arg(args, 0)),
        "editSlabOutline" => orchestrator.edit_slab_outline(&arg(args, 0)),
        "createSlabFromWalls" => orchestrator.create_slab_from_walls(&arg(args, 0)),
        "editSlabSlope" => orchestrator.edit_slab_slope(&arg(args, 0)),
        "moveObjects" => orchestrator.move_objects(&arg::<Vec<String>>(args, 0), arg(args, 1)),
        "moveCorner" => orchestrator.move_corner(&arg(args, 0)),
        "splitWall" => orchestrator.split_wall(&arg(args, 0)),
        "trimWall" => orchestrator.trim_wall(&arg(args, 0)),
        "offsetWall" => orchestrator.offset_wall(&arg::<String>(args, 0), arg(args, 1)),
        "adjustWalls" => orchestrator.adjust_walls(&arg(args, 0)),
        "moveOpenings" => orchestrator.move_openings(&arg::<Vec<_>>(args, 0)),
        "fitOpenings" => orchestrator.fit_openings(&arg::<Vec<String>>(args, 0)),
        "multiplyOpening" => orchestrator.multiply_opening(&arg(args, 0)),
        "rehostOpening" => orchestrator.rehost_opening(&arg(args, 0)),
        "flipOpenings" => orchestrator.flip_openings(&arg(args, 0)),
        "promotePart" => orchestrator.promote_part(&arg(args, 0)),
        "demotePart" => orchestrator.demote_part(&arg::<String>(args, 0)),
        "moveIntoBlock" => orchestrator.move_into_block(&arg(args, 0)),
        "curveWall" => orchestrator.curve_wall(&arg(args, 0)),
        "transformObjects" => orchestrator.transform_objects(&arg(args, 0)),
        "deleteObjects" => orchestrator.delete_objects(&arg::<Vec<String>>(args, 0)),
        "moveToStoreys" => orchestrator.move_to_storeys(
            &arg::<Vec<String>>(args, 0),
            &arg::<Vec<String>>(args, 1),
            arg(args, 2),
        ),
        "pasteFromClipboard" => orchestrator.paste_from_clipboard(&arg::<String>(args, 0)),
        "takeOverFromBranch" => orchestrator
            .take_over_from_branch(&arg::<String>(args, 0), &arg::<Vec<String>>(args, 1)),
        "changeObjectParameters" => orchestrator
            .change_object_parameters(&arg::<Vec<String>>(args, 0), &arg::<Vec<_>>(args, 1)),
        "sprayToolPresets" => orchestrator.spray_tool_presets(&arg::<String>(args, 0)),
        "changeStoreys" => orchestrator.change_storeys(&arg::<Vec<_>>(args, 0)),
        "changeCadAttributes" => match arg::<Option<String>>(args, 1) {
            Some(step_name) => {
                orchestrator.change_cad_attributes_named(&arg::<Vec<_>>(args, 0), &step_name)
            }
            None => orchestrator.change_cad_attributes(&arg::<Vec<_>>(args, 0)),
        },
        "createWindow" => orchestrator.create_window(&arg(args, 0)),
        "createDoor" => orchestrator.create_door(&arg(args, 0)),
        "createStair" => orchestrator.create_stair(&arg(args, 0)),
        "editWalkingLine" => orchestrator.edit_walking_line(&arg(args, 0)),
        "takeIntoType" => orchestrator.take_into_type(&arg(args, 0)),
        "resetToType" => orchestrator.reset_to_type(&arg(args, 0)),
        "saveAsType" => orchestrator.save_as_type(&arg(args, 0)),
        "createComment" => {
            orchestrator.create_comment(&arg::<Vec<String>>(args, 0), &arg::<String>(args, 1))
        }
        "replyToComment" => {
            orchestrator.reply_to_comment(&arg::<String>(args, 0), &arg::<String>(args, 1))
        }
        "resolveComment" => {
            orchestrator.resolve_comment(&arg::<String>(args, 0), arg::<bool>(args, 1))
        }
        "linkCommentToIssue" => {
            orchestrator.link_comment_to_issue(&arg::<String>(args, 0), arg::<u32>(args, 1))
        }
        "unlinkCommentFromIssue" => orchestrator.unlink_comment_from_issue(&arg::<String>(args, 0)),
        "createNote" => orchestrator.create_note(&arg::<String>(args, 0), &arg::<String>(args, 1)),
        "changeNote" => orchestrator.change_note(
            &arg::<String>(args, 0),
            &arg::<String>(args, 1),
            &arg::<String>(args, 2),
        ),
        "deleteNote" => orchestrator.delete_note(&arg::<String>(args, 0)),
        "createSavedView" => orchestrator.create_saved_view(&arg(args, 0)),
        "saveSavedView" => orchestrator.save_saved_view(&arg::<String>(args, 0)),
        "renameSavedView" => {
            orchestrator.rename_saved_view(&arg::<String>(args, 0), &arg::<String>(args, 1))
        }
        "duplicateSavedView" => orchestrator.duplicate_saved_view(&arg::<String>(args, 0)),
        "deleteSavedView" => orchestrator.delete_saved_view(&arg::<String>(args, 0)),
        "useOwnSettings" => orchestrator.use_own_settings(&arg::<String>(args, 0), arg(args, 1)),
        "saveAsCombination" => orchestrator.save_as_combination(
            &arg::<String>(args, 0),
            arg(args, 1),
            &arg::<Vec<String>>(args, 2),
        ),
        "setViewOverride" => orchestrator.set_view_override(
            &arg::<String>(args, 0),
            &arg::<Vec<String>>(args, 1),
            arg(args, 2),
        ),
        "resetViewOverrides" => {
            orchestrator.reset_view_overrides(&arg::<String>(args, 0), &arg::<Vec<String>>(args, 1))
        }
        "undo" => orchestrator.undo(),
        "redo" => orchestrator.redo(),
        other => panic!("the parity test cannot play {other}"),
    };
    result
        .map(|result| change_view(&result))
        .map_err(ErrorMessage::from)
}

/// Plays a call of the merge (#363); `None` for another method.
fn play_merge(
    orchestrator: &mut Orchestrator,
    method: &str,
    args: &[Value],
) -> Option<Result<Value, ErrorMessage>> {
    let merge_view = |state: MergeState| {
        let mut view = serde_json::to_value(state).expect("a merge is JSON");
        without_entry_keys(&mut view);
        view
    };
    let answer = match method {
        "mergeStart" => orchestrator
            .merge_start(&arg::<String>(args, 0))
            .map(merge_view),
        "mergeState" => orchestrator
            .merge_state()
            .map(|state| state.map_or(Value::Null, merge_view)),
        "mergeAnswer" => orchestrator
            .merge_answer(&arg::<String>(args, 0), arg(args, 1))
            .map(merge_view),
        "mergeKeepAll" => orchestrator.merge_keep_all().map(merge_view),
        "mergeTakeAllWithoutConflict" => orchestrator
            .merge_take_all_without_conflict()
            .map(merge_view),
        "mergeFix" => orchestrator
            .merge_fix(&arg::<String>(args, 0), arg(args, 1))
            .map(merge_view),
        "mergeFinish" => orchestrator.merge_finish().map(|state| state_view(&state)),
        "mergeAbort" => {
            orchestrator.merge_abort();
            Ok(Value::Null)
        }
        "mergeScene" => orchestrator
            .merge_scene(&arg::<String>(args, 0))
            .map(|scenes| merge_scenes_view(&scenes)),
        "mergeModelScene" => orchestrator
            .merge_model_scene(arg(args, 0))
            .map(|scene| scene.as_ref().map_or(Value::Null, merge_model_scene_view)),
        _ => return None,
    };
    Some(answer.map_err(ErrorMessage::from))
}

/// `value`, a merge, without the key of an entry of a Comment Thread in a path (`entries.…`)
/// and without the time in the value of an entry: both differ from run to run (#395).
fn without_entry_keys(value: &mut Value) {
    match value {
        Value::Object(fields) => {
            if let Some(Value::String(path)) = fields.get_mut("path")
                && path.starts_with("entries.")
            {
                *path = "entries.…".to_string();
            }
            if ["author", "time", "text"]
                .iter()
                .all(|field| fields.contains_key(*field))
            {
                fields.remove("time");
            }
            fields.values_mut().for_each(without_entry_keys);
        }
        Value::Array(values) => values.iter_mut().for_each(without_entry_keys),
        _ => {}
    }
}

/// The floor plans of a merge (#368) as the mock answers them: the marks of each state and
/// which components it draws (walls and openings by ID, what it deleted from the common state
/// by ID, #354), not their meshes.
fn merge_scenes_view(scenes: &MergeScenes) -> Value {
    json!({
        "target": merge_scene_view(&scenes.target),
        "incoming": merge_scene_view(&scenes.incoming),
        "result": scenes.result.as_ref().map(merge_scene_view),
    })
}

fn merge_scene_view(scene: &MergeScene) -> Value {
    let mut deleted: Vec<&str> = scene
        .deleted_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    deleted.sort_unstable();
    deleted.dedup();
    json!({
        "marks": scene.marks,
        "walls": scene.scene.walls.iter().map(|wall| &wall.entity_id).collect::<Vec<_>>(),
        "openings": scene
            .scene
            .openings
            .iter()
            .flatten()
            .map(|opening| &opening.entity_id)
            .collect::<Vec<_>>(),
        "deleted": deleted,
    })
}

/// The 3D view of a side of a merge (#379) as the mock answers it: its marks and which
/// components it shows and draws from the common state, each by ID and sorted, not their meshes.
fn merge_model_scene_view(scene: &MergeModelScene) -> Value {
    let ids = |meshes: &[application_orchestrator::SceneMesh]| {
        let mut ids: Vec<&str> = meshes.iter().map(|mesh| mesh.entity_id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(str::to_string).collect::<Vec<_>>()
    };
    json!({
        "marks": scene.marks,
        "components": ids(&scene.scene.meshes),
        "deleted": ids(&scene.deleted_meshes),
    })
}

/// The Compare Mode of a floor plan (#386) as the mock answers it: whether it compares with a
/// commit (not its ID), the Change Summary, the marks and which components it draws from the
/// commit, by ID and sorted, not their meshes.
fn compare_scene_view(compared: &CompareScene) -> Value {
    let mut from_base: Vec<&str> = compared
        .base_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    from_base.sort_unstable();
    from_base.dedup();
    json!({
        "hasBaseCommit": compared.base_commit_id.is_some(),
        "changes": compared.changes,
        "marks": compared.marks,
        "fromBase": from_base,
    })
}

/// The Compare Mode of the 3D view (#390) as the mock answers it: like
/// [`compare_scene_view`], over all Storeys.
fn compare_model_scene_view(model: &CompareModelScene) -> Value {
    let mut from_base: Vec<&str> = model
        .base_meshes
        .iter()
        .map(|mesh| mesh.entity_id.as_str())
        .collect();
    from_base.sort_unstable();
    from_base.dedup();
    json!({
        "hasBaseCommit": model.base_commit_id.is_some(),
        "changes": model.changes,
        "marks": model.marks,
        "fromBase": from_base,
    })
}

/// The Model Branches as the mock answers them: name, whether the branch has a commit (not
/// its ID) and whether it is the current one.
fn branches_view(branches: &[ModelBranch]) -> Value {
    branches
        .iter()
        .map(|branch| {
            let mut view = json!({
                "name": branch.name,
                "hasCommit": branch.commit_id.is_some(),
                "current": branch.current,
            });
            // The Branch Code (#455) only where there is one, as TypeScript leaves it out.
            if let Some(code) = &branch.branch_code {
                view["branchCode"] = Value::from(code.as_str());
            }
            // The Upstream (#405) only where there is one, as TypeScript leaves it out.
            if let Some(upstream) = &branch.upstream {
                view["upstream"] = serde_json::to_value(upstream).expect("an Upstream is JSON");
            }
            view
        })
        .collect()
}

/// The Notes as the mock answers them: each without its creation time.
fn notes_view(notes: &[Note]) -> Value {
    notes
        .iter()
        .map(|note| {
            json!({
                "id": note.id,
                "title": note.title,
                "text": note.text,
                "author": note.author,
            })
        })
        .collect()
}

/// The Comment Threads as the mock answers them: each entry without its key and time, by
/// text: entries of the same second are ordered by their random short ID (#387), the order
/// by time is tested at the kernel and in the panel.
fn comment_threads_view(threads: &[CommentThread]) -> Value {
    threads
        .iter()
        .map(|thread| {
            let mut entries = thread
                .entries
                .iter()
                .map(|entry| (entry.text.as_str(), entry.author.as_str()))
                .collect::<Vec<_>>();
            entries.sort();
            let mut view = json!({
                "id": thread.id,
                "objectRefs": thread.object_refs,
                "resolved": thread.resolved,
                "entries": entries
                    .into_iter()
                    .map(|(text, author)| json!({ "author": author, "text": text }))
                    .collect::<Vec<_>>(),
            });
            // Only a linked thread (#414) has the field.
            if let Some(issue) = &thread.issue {
                view["issue"] = json!({ "number": issue.number, "title": issue.title });
            }
            view
        })
        .collect()
}

/// The history as the mock answers it: per commit the title, description, warnings, author,
/// the number of its parents and the names of the branches at it.
fn history_view(commits: &[HistoryCommit]) -> Value {
    commits
        .iter()
        .map(|commit| {
            let mut view = json!({
                "title": commit.title,
                "description": commit.description,
                "warnings": commit.warnings,
                "author": commit.author,
                "parents": commit.parents.len(),
                "branches": commit.branches,
            });
            // The remote-tracking branches (#405) only where there are some, as the JSON of
            // the command leaves them out.
            if !commit.remote_branches.is_empty() {
                view["remoteBranches"] = json!(commit.remote_branches);
            }
            view
        })
        .collect()
}

/// The argument `index` of a call; a missing one is `null`, e.g. an optional step name.
fn arg<T: DeserializeOwned>(args: &[Value], index: usize) -> T {
    let value = args.get(index).cloned().unwrap_or(Value::Null);
    serde_json::from_value(value)
        .unwrap_or_else(|error| panic!("argument {index} of the call is invalid: {error}"))
}

/// The answer as the UI gets it, `Result` of the bindings.
fn answer(result: Result<Value, ErrorMessage>) -> Value {
    match result {
        Ok(data) => json!({ "status": "ok", "data": data }),
        Err(error) => json!({ "status": "error", "error": { "message": error.message } }),
    }
}

/// What the mock must answer of a change the same.
fn change_view(result: &ChangeResult) -> Value {
    let value = serde_json::to_value(result).expect("a change result is JSON");
    let mut view = pick(
        &value,
        &["status", "report", "message", "notice", "entries"],
    );
    view.insert("state".to_string(), state_view(&result.state));
    Value::Object(view)
}

/// What the mock must answer of a project state the same: everything but the folder, the
/// meshes, the floor plan beside its outlines and the Pen Sets.
fn state_view(state: &ProjectState) -> Value {
    let value = serde_json::to_value(state).expect("a project state is JSON");
    let mut view = pick(
        &value,
        &[
            "name",
            "units",
            "storeys",
            "views",
            "diagnostics",
            "geometryHints",
            "undo",
            "undoSteps",
            "redo",
        ],
    );
    let scenes = value["scenes"]
        .as_array()
        .expect("the scenes are an array")
        .iter()
        .map(scene_view)
        .collect();
    view.insert("scenes".to_string(), Value::Array(scenes));
    // The Saved Views only where there are some, so the files from before stay (#580).
    if !state.saved_views.is_empty() {
        view.insert("savedViews".to_string(), value["savedViews"].clone());
    }
    // The scenes of the open ones with their Pen Set, likewise (#583).
    if !state.view_scenes.is_empty() {
        let scenes = each(&value["viewScenes"], |view| {
            let mut scene = scene_view(&view["scene"]);
            scene["penSetId"] = view["scene"]["penSetId"].clone();
            json!({ "viewId": view["viewId"], "scene": scene })
        });
        view.insert("viewScenes".to_string(), scenes);
    }
    // The View Overrides only where there are some (#591), so the other files stay.
    if !state.view_overrides.is_empty() {
        view.insert("viewOverrides".to_string(), value["viewOverrides"].clone());
    }
    Value::Object(view)
}

/// Whether one of the `settings` of a view says how its plan draws the components (#593), beside
/// the Pen Set and the Layers, whose files are older.
fn changes_looks(settings: &Value) -> bool {
    settings
        .as_array()
        .expect("the settings are an array")
        .iter()
        .any(|setting| match setting["setting"].as_str() {
            Some("combination") => ["renovationFilter", "modelViewOptions"]
                .iter()
                .any(|kind| setting["kind"] == *kind),
            Some("scale" | "region") => false,
            _ => true,
        })
}

/// [`state_view`], and of each floor plan, also of the open Saved Views, how it draws its
/// components ([`add_looks`]).
fn looks_view(state: &ProjectState) -> Value {
    let value = serde_json::to_value(state).expect("a project state is JSON");
    let mut view = state_view(state);
    let scenes = view["scenes"].as_array_mut().into_iter().flatten();
    for (scene, full) in scenes.zip(value["scenes"].as_array().into_iter().flatten()) {
        add_looks(scene, full);
    }
    if let Some(shown) = view.get_mut("viewScenes") {
        let shown = shown.as_array_mut().into_iter().flatten();
        for (view, full) in shown.zip(value["viewScenes"].as_array().into_iter().flatten()) {
            add_looks(&mut view["scene"], &full["scene"]);
        }
    }
    view
}

/// Adds to the view `scene` how the scene `full` draws its components: its `appearances` and the
/// IDs of its Line Types (#587), and with windows or doors their `openingLines` (#589), the kind
/// and the points of each line, by opening; with stairs their `stairLines`, the kind, pen and Line
/// Type of each line, by stair.
fn add_looks(scene: &mut Value, full: &Value) {
    scene["appearances"] = full.get("appearances").cloned().unwrap_or(json!([]));
    scene["lineTypes"] = each(&full["lineTypes"], |line_type| line_type["id"].clone());
    let lines = full["lines"].as_array().expect("the lines are an array");
    let mut add_lines = |name: &str, components: &str, view: &dyn Fn(&Value) -> Value| {
        let Some(components) = full[components].as_array().filter(|all| !all.is_empty()) else {
            return;
        };
        scene[name] = components
            .iter()
            .map(|component| {
                let drawn: Vec<Value> = lines
                    .iter()
                    .filter(|line| line["entityId"] == component["entityId"])
                    .map(view)
                    .collect();
                json!({ "entityId": component["entityId"], "lines": drawn })
            })
            .collect();
    };
    add_lines(
        "openingLines",
        "openings",
        &|line| json!({ "kind": line["kind"], "points": line["points"] }),
    );
    add_lines(
        "stairLines",
        "stairs",
        &|line| json!({ "kind": line["kind"], "pen": line["pen"], "lineType": line["lineType"] }),
    );
}

/// What the mock must answer of the floor plan of a Storey the same, in a project state or
/// on its own (#385): its walls and outlines, its slabs, openings and stairs where there are some.
fn scene_view(scene: &Value) -> Value {
    let mut view = json!({
        "storeyId": scene["storeyId"],
        "walls": each(&scene["walls"], wall_view),
        "outlines": each(&scene["outlines"], outline_view),
    });
    // The slabs only where there are some, so the files of the walls stay (#303).
    if scene["slabs"]
        .as_array()
        .is_some_and(|slabs| !slabs.is_empty())
    {
        view["slabs"] = each(&scene["slabs"], slab_view);
    }
    // The openings only where there are some, likewise (#331).
    if scene["openings"]
        .as_array()
        .is_some_and(|openings| !openings.is_empty())
    {
        view["openings"] = each(&scene["openings"], slab_view);
    }
    // The stairs only where there are some, likewise (#609).
    if scene["stairs"]
        .as_array()
        .is_some_and(|stairs| !stairs.is_empty())
    {
        view["stairs"] = each(&scene["stairs"], slab_view);
    }
    // The promoted details only where there are some, by the opening whose mesh has them (#647).
    let parts: Vec<Value> = scene["meshes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|mesh| mesh["parts"].is_array())
        .map(|mesh| json!({ "entityId": mesh["entityId"], "parts": mesh["parts"] }))
        .collect();
    if !parts.is_empty() {
        view["parts"] = json!(parts);
    }
    view
}

/// A wall of a scene without the values TypeScript takes as optional when they are the
/// standard: `locked` false, `aiAccess` free, no T connections.
fn wall_view(wall: &Value) -> Value {
    let mut view = wall.as_object().expect("a wall is an object").clone();
    if view.get("locked") == Some(&json!(false)) {
        view.remove("locked");
    }
    if view.get("aiAccess") == Some(&json!("free")) {
        view.remove("aiAccess");
    }
    if let Some(Value::Object(connections)) = view.get_mut("connections") {
        connections.retain(|key, ends| key == "start" || key == "end" || ends != &json!([]));
    }
    Value::Object(view)
}

/// A slab of a scene without the values TypeScript takes as optional when they are the
/// standard: `locked` false, `aiAccess` free (#303); an opening likewise (#331).
fn slab_view(slab: &Value) -> Value {
    let mut view = slab.as_object().expect("a slab is an object").clone();
    if view.get("locked") == Some(&json!(false)) {
        view.remove("locked");
    }
    if view.get("aiAccess") == Some(&json!("free")) {
        view.remove("aiAccess");
    }
    Value::Object(view)
}

/// An outline of the floor plan with its corners as a ring: counter-clockwise, from the
/// corner lowest on the left, without a closing corner.
fn outline_view(outline: &Value) -> Value {
    let mut view = outline
        .as_object()
        .expect("an outline is an object")
        .clone();
    let points: Vec<[f64; 2]> =
        serde_json::from_value(view["points"].clone()).expect("the corners are points");
    view.insert("points".to_string(), json!(ring(points)));
    Value::Object(view)
}

/// `points`, the corners of a polygon, as a ring: counter-clockwise, from the corner lowest
/// on the left (x first, then y, the same up to 1e-9), without a closing corner.
fn ring(mut points: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    if points.len() > 1 && points.first() == points.last() {
        points.pop();
    }
    let area: f64 = (0..points.len())
        .map(|index| {
            let [a, b] = [points[index], points[(index + 1) % points.len()]];
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    if area < 0.0 {
        points.reverse();
    }
    let lower = |a: [f64; 2], b: [f64; 2]| {
        if (a[0] - b[0]).abs() > 1e-9 {
            a[0] < b[0]
        } else {
            a[1] < b[1] - 1e-9
        }
    };
    let first = (0..points.len())
        .reduce(|best, index| {
            if lower(points[index], points[best]) {
                index
            } else {
                best
            }
        })
        .unwrap_or(0);
    points.rotate_left(first);
    points
}

/// The fields `keys` of the object `value` that it has.
fn pick(value: &Value, keys: &[&str]) -> Map<String, Value> {
    keys.iter()
        .filter_map(|&key| Some((key.to_string(), value.get(key)?.clone())))
        .collect()
}

/// `view` of each element of the array `values`.
fn each(values: &Value, view: fn(&Value) -> Value) -> Value {
    Value::Array(
        values
            .as_array()
            .expect("an array")
            .iter()
            .map(view)
            .collect(),
    )
}
