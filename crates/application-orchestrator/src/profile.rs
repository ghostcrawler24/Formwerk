//! The profile of an action (#491): how often each stage ran and how long it took, always
//! collected as a value. An action is one operation run with [`Orchestrator::profiled`], as
//! every command of the app that only forwards to the orchestrator does; its profile stays
//! as [`Orchestrator::last_profile`] until the next one. The app writes it to the log
//! ([`ActionProfile::log_line`]) when asked to.
//!
//! The stages are measured where the orchestrator calls the Project Kernel, the engine and
//! its own [`crate::ProjectState`], so a stage counts its runs as the code makes them, also
//! repeated ones. The checks inside „Änderung anwenden“ and the Change Summary come from the
//! kernel's results ([`ValidationRuns`]). Not seen are the loads of the kernel's
//! `create_project` and the checks a running merge makes of its result.

use std::cell::RefCell;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use project_kernel::{
    ChangeSummary, DerivedModel, LayerStates, LoadedRecords, ProjectKernelError, ProjectSnapshot,
    ValidationReport, ValidationRuns, load_project, summarize_project_change_with_runs,
    validate_project,
};
use serde::Serialize;

use crate::working_changes::FolderState;
use crate::{OpenProject, Orchestrator, ProjectState};

/// What each line of the profile log starts with, in the log of the app and in the console
/// of the webview.
pub const PROFILE_PREFIX: &str = "formwerk-profile";

/// A stage of an action, in the order of the profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    /// The Project Kernel loads a state of the project from its folder or from a commit.
    Load,
    /// The Project Kernel validates a state.
    Validate,
    /// The Project Kernel derives the [`DerivedModel`] of a state, the typed parameters of all
    /// its walls, slabs and openings together (#496).
    Derive,
    /// A component goes to the geometry engine because its cache key is new; a run per
    /// component.
    Occt,
    /// A [`crate::ProjectState`] is built. The time includes putting the scenes together from
    /// the bodies in memory, also where they become no project state (e.g. Compare Mode).
    State,
    /// The quantities of the Bauteil-Liste are made from the [`DerivedModel`] of the open
    /// project, once per state (#497). The time includes putting every list together.
    Quantities,
    /// The answer is serialized; measured by the app ([`ActionProfile::answered`]).
    Json,
}

impl Stage {
    /// Every stage, in the order of the profile.
    pub const ALL: [Stage; 7] = [
        Stage::Load,
        Stage::Validate,
        Stage::Derive,
        Stage::Occt,
        Stage::State,
        Stage::Quantities,
        Stage::Json,
    ];
}

/// The runs of a stage in an action.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StageRuns {
    /// How often it ran.
    pub count: u32,
    /// How long all its runs took together.
    pub duration: Duration,
}

/// The profile of one action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionProfile {
    action: String,
    duration: Duration,
    /// By [`Stage::ALL`].
    stages: [StageRuns; Stage::ALL.len()],
    cache_hits: u32,
    triangulated: u32,
    planned: u32,
    files_read: usize,
    derived_components: usize,
    layer_states: u32,
    answer_bytes: Option<usize>,
}

impl ActionProfile {
    fn new(action: &str) -> Self {
        Self {
            action: action.to_string(),
            duration: Duration::ZERO,
            stages: Default::default(),
            cache_hits: 0,
            triangulated: 0,
            planned: 0,
            files_read: 0,
            derived_components: 0,
            layer_states: 0,
            answer_bytes: None,
        }
    }

    /// The profile of an action that ran in `duration` beside the orchestrator and so has none
    /// of its stages, e.g. `meshes`, which reads the Mesh-Store (#619).
    pub fn beside(action: &str, duration: Duration) -> Self {
        Self {
            duration,
            ..Self::new(action)
        }
    }

    /// The name of the action, e.g. `open_project`.
    pub fn action(&self) -> &str {
        &self.action
    }

    /// How long the action took in the orchestrator, without the JSON of its answer.
    pub fn duration(&self) -> Duration {
        self.duration
    }

    /// The runs of `stage`; none is the count 0.
    pub fn stage(&self, stage: Stage) -> StageRuns {
        self.stages[stage as usize]
    }

    /// How many components came from the mesh cache instead of the engine.
    pub fn cache_hits(&self) -> u32 {
        self.cache_hits
    }

    /// How many components were not in the mesh cache: the runs of [`Stage::Occt`].
    pub fn cache_misses(&self) -> u32 {
        self.stage(Stage::Occt).count
    }

    /// How many components had the polygons of their floor plan cut into triangles, because nobody
    /// had them for this form (#662).
    pub fn triangulated(&self) -> u32 {
        self.triangulated
    }

    /// How many components had the pieces of their floor plan made, because they were not in memory
    /// in this form (#624); not in the log.
    pub fn planned(&self) -> u32 {
        self.planned
    }

    /// How many files of Project Records the runs of [`Stage::Load`] read: before a change only
    /// those that changed since the state before it (#630).
    pub fn files_read(&self) -> usize {
        self.files_read
    }

    /// How many walls, slabs, stairs, windows and doors the runs of [`Stage::Derive`] derived:
    /// after a change only those it concerns, the others are as before (#631).
    pub fn derived_components(&self) -> usize {
        self.derived_components
    }

    /// How many states a Layer Combination of a view made of the project (#599), each with all its
    /// records; not in the log.
    pub fn layer_states(&self) -> u32 {
        self.layer_states
    }

    /// The size of the serialized answer; `None` as long as nobody measured it.
    pub fn answer_bytes(&self) -> Option<usize> {
        self.answer_bytes
    }

    /// The profile with the answer of the action, serialized in `duration` to `bytes` bytes,
    /// of JSON or, for `meshes`, in the binary format.
    pub fn answered(mut self, duration: Duration, bytes: usize) -> Self {
        self.add(Stage::Json, 1, duration);
        self.answer_bytes = Some(bytes);
        self
    }

    /// The line of the log: [`PROFILE_PREFIX`], a space and a JSON object with the `action`,
    /// its `ms`, every stage in its order and `answerBytes`.
    pub fn log_line(&self) -> String {
        let entry = LogEntry {
            action: &self.action,
            ms: milliseconds(self.duration),
            stages: Stage::ALL
                .into_iter()
                .map(|stage| {
                    let runs = self.stage(stage);
                    let of_cache = |count: u32| (stage == Stage::Occt).then_some(count);
                    LogStage {
                        stage,
                        count: runs.count,
                        ms: milliseconds(runs.duration),
                        files_read: (stage == Stage::Load).then_some(self.files_read()),
                        components: (stage == Stage::Derive).then_some(self.derived_components()),
                        cache_hits: of_cache(self.cache_hits()),
                        cache_misses: of_cache(self.cache_misses()),
                        triangulated: (stage == Stage::State).then_some(self.triangulated()),
                    }
                })
                .collect(),
            answer_bytes: self.answer_bytes,
        };
        let json = serde_json::to_string(&entry).expect("a profile serializes");
        format!("{PROFILE_PREFIX} {json}")
    }

    fn add(&mut self, stage: Stage, count: u32, duration: Duration) {
        let runs = &mut self.stages[stage as usize];
        runs.count += count;
        runs.duration += duration;
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LogEntry<'a> {
    action: &'a str,
    ms: f64,
    stages: Vec<LogStage>,
    answer_bytes: Option<usize>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct LogStage {
    stage: Stage,
    count: u32,
    ms: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    files_read: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    components: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_hits: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    cache_misses: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    triangulated: Option<u32>,
}

/// `duration` in milliseconds, to the microsecond.
fn milliseconds(duration: Duration) -> f64 {
    duration.as_micros() as f64 / 1000.0
}

/// Collects the profile of the action that runs; without one, what is measured is dropped.
/// Behind a cell, because operations that only read the orchestrator load and validate too.
#[derive(Default)]
pub(crate) struct Profiler {
    running: RefCell<Option<ActionProfile>>,
}

impl Profiler {
    /// Runs `work` as one run of `stage`.
    pub(crate) fn time<T>(&self, stage: Stage, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = work();
        self.add(stage, 1, start.elapsed());
        result
    }

    /// Runs `work`, whose time belongs to `stage` without being a run of it.
    pub(crate) fn time_only<T>(&self, stage: Stage, work: impl FnOnce() -> T) -> T {
        let start = Instant::now();
        let result = work();
        self.add(stage, 0, start.elapsed());
        result
    }

    /// The derived model of `snapshot`, a run of [`Stage::Derive`]: once per snapshot, shared
    /// by all that need it. From the state `before` with its derived model only what differs is
    /// derived (#631); of another project that is all of it.
    pub(crate) fn derived(
        &self,
        snapshot: &ProjectSnapshot,
        before: Option<(&ProjectSnapshot, &DerivedModel)>,
    ) -> Arc<DerivedModel> {
        let derived = self.time(Stage::Derive, || match before {
            Some((before, derived)) => derived.after(before, snapshot),
            None => DerivedModel::default().after(&ProjectSnapshot::empty(""), snapshot),
        });
        if let Some(profile) = self.running.borrow_mut().as_mut() {
            profile.derived_components += derived.components().len();
        }
        Arc::new(derived.into_model())
    }

    /// The Change Summary `compare` makes for a state, with its checks: its time without them
    /// belongs to [`Stage::State`] without being a run of it.
    pub(crate) fn compared(
        &self,
        compare: impl FnOnce() -> (ChangeSummary, ValidationRuns),
    ) -> ChangeSummary {
        let start = Instant::now();
        let (summary, runs) = compare();
        let duration = start.elapsed().saturating_sub(runs.duration);
        self.add(Stage::State, 0, duration);
        self.validated(runs);
        summary
    }

    /// Adds the checks the kernel made inside one of its operations.
    pub(crate) fn validated(&self, runs: ValidationRuns) {
        self.add(Stage::Validate, runs.count, runs.duration);
    }

    /// `snapshot` with the Layers as `states` say, see [`ProjectSnapshot::with_layer_states`].
    pub(crate) fn with_layer_states(
        &self,
        snapshot: &ProjectSnapshot,
        states: &LayerStates,
    ) -> Option<ProjectSnapshot> {
        let as_in_view = snapshot.with_layer_states(states);
        if as_in_view.is_some()
            && let Some(profile) = self.running.borrow_mut().as_mut()
        {
            profile.layer_states += 1;
        }
        as_in_view
    }

    /// A component came from the mesh cache.
    pub(crate) fn cache_hit(&self) {
        if let Some(profile) = self.running.borrow_mut().as_mut() {
            profile.cache_hits += 1;
        }
    }

    /// The floor plan of a component was cut into triangles.
    pub(crate) fn triangulated(&self) {
        if let Some(profile) = self.running.borrow_mut().as_mut() {
            profile.triangulated += 1;
        }
    }

    /// The pieces of the floor plan of a component were made.
    pub(crate) fn planned(&self) {
        if let Some(profile) = self.running.borrow_mut().as_mut() {
            profile.planned += 1;
        }
    }

    /// A run of [`Stage::Load`] read `files` files.
    fn files_read(&self, files: usize) {
        if let Some(profile) = self.running.borrow_mut().as_mut() {
            profile.files_read += files;
        }
    }

    fn add(&self, stage: Stage, count: u32, duration: Duration) {
        if let Some(profile) = self.running.borrow_mut().as_mut() {
            profile.add(stage, count, duration);
        }
    }
}

impl Orchestrator {
    /// Runs `operation` as the action `action` and keeps its profile as
    /// [`Self::last_profile`].
    pub fn profiled<T>(&mut self, action: &str, operation: impl FnOnce(&mut Self) -> T) -> T {
        self.profiler
            .running
            .replace(Some(ActionProfile::new(action)));
        let start = Instant::now();
        let result = operation(self);
        let duration = start.elapsed();
        self.last_profile = self.profiler.running.take().map(|profile| ActionProfile {
            duration,
            ..profile
        });
        result
    }

    /// The profile of the last action run with [`Self::profiled`]; `None` before the first.
    pub fn last_profile(&self) -> Option<&ActionProfile> {
        self.last_profile.as_ref()
    }

    /// The project in the project folder `folder` as it is on disk now, every file of it read, a
    /// run of [`Stage::Load`]. What was read is known from then on ([`Self::load_changed`]).
    pub(crate) fn load_snapshot(
        &self,
        folder: &Path,
    ) -> Result<ProjectSnapshot, ProjectKernelError> {
        self.counting_files(|| self.record_files.borrow_mut().load_all(folder))
    }

    /// The project in the folder of its state `before` as it is on disk now, a run of
    /// [`Stage::Load`] that reads only the files that changed since they were read last (#630,
    /// [`project_kernel::RecordFiles`]).
    pub(crate) fn load_changed(
        &self,
        before: &ProjectSnapshot,
    ) -> Result<ProjectSnapshot, ProjectKernelError> {
        self.counting_files(|| self.record_files.borrow_mut().load(before))
    }

    /// The state of a commit written to the folder `state`, beside the project folder, a run of
    /// [`Stage::Load`].
    pub(crate) fn load_commit(&self, state: &Path) -> Result<ProjectSnapshot, ProjectKernelError> {
        let snapshot = self.profiler.time(Stage::Load, || load_project(state))?;
        self.profiler.files_read(snapshot.record_count());
        Ok(snapshot)
    }

    /// The state `load` gives, a run of [`Stage::Load`] with the files it read.
    fn counting_files(
        &self,
        load: impl FnOnce() -> Result<LoadedRecords, ProjectKernelError>,
    ) -> Result<ProjectSnapshot, ProjectKernelError> {
        let loaded = self.profiler.time(Stage::Load, load)?;
        self.profiler.files_read(loaded.files_read());
        Ok(loaded.into_snapshot())
    }

    /// `snapshot` validated by the kernel, a run of [`Stage::Validate`].
    pub(crate) fn validated(&self, snapshot: &ProjectSnapshot) -> ValidationReport {
        self.profiler
            .time(Stage::Validate, || validate_project(snapshot))
    }

    /// [`Self::validated`] with the validation `known` of another state of the project: the same
    /// report, for which only what is another since is checked again (#632).
    pub(crate) fn validated_after(
        &self,
        known: &ValidationReport,
        snapshot: &ProjectSnapshot,
    ) -> ValidationReport {
        self.profiler
            .time(Stage::Validate, || known.after(snapshot))
    }

    /// The Change Summary of the kernel from `before` to `after`, with its runs of
    /// [`Stage::Validate`].
    pub(crate) fn summary_of(
        &self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
    ) -> ChangeSummary {
        let (summary, runs) = summarize_project_change_with_runs(before, after);
        self.profiler.validated(runs);
        summary
    }

    /// The state of `project`, open or about to be, a run of [`Stage::State`], with its
    /// Working Changes for what the project folder holds ([`Self::working_changes_of`]). If these
    /// cannot be told, e.g. without a repository, the state says why; it holds all the same.
    pub(crate) fn state_of(&self, project: &OpenProject, folder: FolderState) -> ProjectState {
        self.scene_tools
            .mesh_store
            .project_goes_out(&project.scenes.geometry);
        // The UI knows the components of this state now (`display_change.rs`).
        self.known_components.replace(None);
        let rechecked = self.rechecked(project);
        let (_, report) = project.state_or(rechecked.as_deref());
        let working_changes = self.working_changes_of(project, folder);
        self.profiler.time(Stage::State, || {
            ProjectState::of(
                project,
                report,
                &self.history,
                self.renovation_filter.as_deref(),
                &self.view_sessions,
                working_changes,
            )
        })
    }
}
