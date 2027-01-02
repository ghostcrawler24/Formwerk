//! The input of „Detail fördern“ (Promotion, #643, ADR 0022): which detail of which window or door
//! gets an ID and a file of its own.

use serde::Deserialize;

/// The detail of a window or door to promote.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct PartPromotion {
    /// ID of the window or door.
    pub entity_id: String,
    /// The name of the detail: of a window `frame`, `glazing`, `sill-interior` or
    /// `sill-exterior`, of a door `door-frame` or `leaf`.
    pub part: String,
}
