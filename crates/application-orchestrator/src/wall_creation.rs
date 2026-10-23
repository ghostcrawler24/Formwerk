//! „Wände anlegen“ on the open project, on the common path of every change
//! ([`Orchestrator::apply`] in `changes.rs`): the walls of one Polywand or Rechteck of the
//! wall tool in one change and one Undo Step.

use project_kernel::{CadAttributeKind, ProjectChange};
use serde::Deserialize;
use serde_json::Value;

use crate::tool_presets::new_wall_parameters;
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
    /// the chain `chain` says and as each wall names, then reloads the project through the
    /// kernel. Accepted walls are the one Undo Step „Wände anlegen“.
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
        let snapshot = &self.current_project()?.snapshot;
        let mut notice = None;
        let walls = walls
            .iter()
            .map(|wall| {
                let (parameters, fallback) = new_wall_parameters(snapshot, &wall.parameters);
                notice = notice.take().or(fallback);
                project_kernel::NewWall {
                    base_storey: wall.base_storey.clone(),
                    start: wall.start,
                    end: wall.end,
                    parameters: parameters.into_iter().map(Into::into).collect(),
                    connections: (&wall.connections).into(),
                }
            })
            .collect();
        let change = ProjectChange::CreateWalls {
            walls,
            chain: chain.into(),
        };
        let mut result = self.apply(&change, "Wände anlegen", "Die Wände wurden nicht angelegt")?;
        result.notice = self.new_walls_notice(&result, notice)?;
        Ok(result)
    }

    /// The notice of „Wand anlegen“ and „Wände anlegen“: `fallback`, the notice of the
    /// parameters that fell back, then, if new walls of the accepted `result` lie on a hidden
    /// Layer (#177), „Die neue Wand liegt auf dem ausgeblendeten Layer „Möbel“ und ist nicht
    /// zu sehen.“ („Die neuen Wände liegen … und sind …“ for several). Which Layer the UI sent
    /// (the active Layer or that of the Werkzeug-Voreinstellungen) does not matter, nor
    /// whether it fell back. `None` without either.
    pub(crate) fn new_walls_notice(
        &self,
        result: &ChangeResult,
        fallback: Option<String>,
    ) -> Result<Option<String>, OrchestratorError> {
        let snapshot = &self.current_project()?.snapshot;
        let hidden_layer = |entry: &ChangeEntry| {
            let layer = snapshot
                .record(&entry.record_path)?
                .json()?
                .get("layerRef")?
                .as_str()?;
            snapshot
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
