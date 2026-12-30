//! „Wände anlegen“ on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the walls of one Polywand or Rechteck of the
//! wall tool in one change and one Undo Step.

use project_kernel::{CadAttributeKind, LayerStates, ProjectChange, ProjectSnapshot};
use serde::Deserialize;
use serde_json::Value;

use crate::plan_views::PlanViews;
use crate::{ChangeEntry, ChangeOperation, ChangeResult, NewWall, Orchestrator, OrchestratorError};

/// How the walls of „Wände anlegen“ hang together, as the UI sends it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum WallChain {
    /// A row: each wall's end is connected to the start of the next one (Polywand).
    Open,
    /// A ring of at least three walls: also the last wall's end to the first one's start
    /// (Polywand closed on its first point, Rechteck).
    Closed,
    /// Each wall on its own, connected only as it names.
    Unchained,
}

impl From<WallChain> for project_kernel::WallChain {
    fn from(chain: WallChain) -> Self {
        match chain {
            WallChain::Open => Self::Open,
            WallChain::Closed => Self::Closed,
            WallChain::Unchained => Self::Unchained,
        }
    }
}

impl Orchestrator {
    /// Creates the straight walls `walls` (at least one), in their order, in the open
    /// project as one change through „Änderung anwenden“ of the Project Kernel, connected as
    /// the chain `chain` says and as each wall names, then makes the state
    /// after it the open one. Accepted walls are the one Undo Step „Wände anlegen“.
    ///
    /// The parameters of each wall fall back like those of [`Orchestrator::create_wall`];
    /// [`ChangeResult::notice`] says which, once.
    ///
    /// Walls the kernel blocks, e.g. walls of a chain whose ends do not meet, are a result
    /// with [`crate::ChangeStatus::Blocked`] and the message „Die Wände wurden nicht
    /// angelegt: …“. An error means there is no open project, there are no walls, a closed
    /// chain has fewer than three walls, or the kernel could not read or write the project
    /// folder.
    pub fn create_walls(
        &mut self,
        walls: &[NewWall],
        chain: WallChain,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.create_walls_in(walls, chain, None)
    }

    /// [`Self::create_walls`], drawn in the Saved View `saved_view` (#593), which may hide other
    /// Layers than the floor plan of the Storey. An ID that is no Saved View is an error and
    /// creates nothing.
    pub fn create_walls_in(
        &mut self,
        walls: &[NewWall],
        chain: WallChain,
        saved_view: Option<&str>,
    ) -> Result<ChangeResult, OrchestratorError> {
        self.check_saved_view(saved_view)?;
        let snapshot = &self.current_project()?.snapshot;
        let mut notice = None;
        let walls = walls
            .iter()
            .map(|wall| {
                let (wall, fallback) = wall.for_kernel(snapshot);
                notice = notice.take().or(fallback);
                wall
            })
            .collect();
        let change = ProjectChange::CreateWalls {
            walls,
            chain: chain.into(),
        };
        let mut result = self.apply(&change)?;
        let notice = self.new_walls_notice(&result, notice, saved_view)?;
        result.add_notice(notice);
        Ok(result)
    }

    /// An error if `saved_view` names no Saved View of the open project, before a change is made
    /// in it.
    pub(crate) fn check_saved_view(
        &self,
        saved_view: Option<&str>,
    ) -> Result<(), OrchestratorError> {
        match saved_view {
            Some(id) => self.saved_view_display(id).map(|_| ()),
            None => Ok(()),
        }
    }

    /// The notice of „Wand anlegen“ and „Wände anlegen“: `fallback`, the notice of the
    /// parameters that fell back, then, if new walls of the accepted `result` lie on a hidden
    /// Layer (#177), „Die neue Wand liegt auf dem ausgeblendeten Layer „Möbel“ und ist nicht
    /// zu sehen.“ („Die neuen Wände liegen … und sind …“ for several). Hidden is a Layer as the
    /// view shows it that they were drawn in: the Saved View `saved_view`, without one the floor
    /// plan of their Storey, each with its Layer Combination (#593). Which Layer the UI sent
    /// (the active Layer or that of the Werkzeug-Voreinstellungen) does not matter, nor
    /// whether it fell back. `None` without either.
    pub(crate) fn new_walls_notice(
        &self,
        result: &ChangeResult,
        fallback: Option<String>,
        saved_view: Option<&str>,
    ) -> Result<Option<String>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let views = match saved_view {
            Some(id) => PlanViews {
                standard: self.saved_view_display(id)?,
                ..PlanViews::default()
            },
            None => self.storey_views(None)?,
        };
        // The state each Layer Combination shows, made once however many walls there are.
        let mut layered: Vec<(&LayerStates, Option<ProjectSnapshot>)> = Vec::new();
        let hidden_layer = |entry: &ChangeEntry| {
            let wall = snapshot.record(&entry.record_path)?.json()?;
            let layer = wall.get("layerRef")?.as_str()?;
            let storey = wall.get("references")?.get("baseStorey")?.as_str()?;
            let as_in_view = match &views.of_storey(storey).layers {
                Some(states) => {
                    let known = layered.iter().position(|(known, _)| *known == states);
                    let index = known.unwrap_or(layered.len());
                    if known.is_none() {
                        let state = self.profiler.with_layer_states(snapshot, states);
                        layered.push((states, state));
                    }
                    layered[index].1.as_ref()
                }
                None => None,
            };
            as_in_view
                .unwrap_or(snapshot)
                .cad_attributes()
                .iter()
                .find(|attribute| {
                    attribute.kind() == CadAttributeKind::Layer && attribute.id() == layer
                })
                .filter(|attribute| attribute.json().get("visible") == Some(&Value::Bool(false)))
                .map(|attribute| attribute.name().to_string())
        };
        let hidden: Vec<String> = result
            .entries
            .iter()
            .filter(|entry| entry.operation == ChangeOperation::Created)
            .filter_map(hidden_layer)
            .collect();
        let mut names: Vec<&str> = Vec::new();
        for name in &hidden {
            if !names.contains(&name.as_str()) {
                names.push(name);
            }
        }
        let quoted = names
            .iter()
            .map(|name| format!("„{name}“"))
            .collect::<Vec<_>>()
            .join(", ");
        let layers = match names.len() {
            1 => format!("dem ausgeblendeten Layer {quoted}"),
            _ => format!("den ausgeblendeten Layern {quoted}"),
        };
        let notice = match hidden.len() {
            0 => None,
            1 => Some(format!(
                "Die neue Wand liegt auf {layers} und ist nicht zu sehen."
            )),
            _ => Some(format!(
                "Die neuen Wände liegen auf {layers} und sind nicht zu sehen."
            )),
        };
        Ok(match (fallback, notice) {
            (Some(fallback), Some(notice)) => Some(format!("{fallback} {notice}")),
            (fallback, notice) => fallback.or(notice),
        })
    }
}
