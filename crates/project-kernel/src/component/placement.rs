//! Where a 3D Object lies, read typed from its `placement` (#261). The axis of a wall and
//! its arc angle have their readers in `numerical_interpretation.rs`; where an opening sits
//! in its wall is [`super::opening`]'s.

use serde_json::Value;

/// The coordinate frame of a 3D Object, `placement.coordinateFrame`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CoordinateFrame {
    /// `project`: the axis lies in project coordinates, e.g. of a wall.
    Project,
    /// `host`: the component sits in its host, e.g. a window in its wall.
    Host,
}

impl CoordinateFrame {
    /// The coordinate frame of the 3D Object record `json`; `None` without one or for any
    /// other text.
    pub(crate) fn of(json: &Value) -> Option<Self> {
        match json.pointer("/placement/coordinateFrame")?.as_str()? {
            "project" => Some(Self::Project),
            "host" => Some(Self::Host),
            _ => None,
        }
    }
}
