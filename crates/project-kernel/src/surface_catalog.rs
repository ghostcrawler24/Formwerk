//! Der Oberflächen-Katalog (#189): 30 Surfaces Formwerk supplies as data in
//! `data/surface-catalog.json`, from colours and the supplied textures (those with alpha,
//! `lochblech` and `gitterrost`, among them; see
//! `Documentation/zeichenwerkzeuge/cad-attribute.md#oberfläche`). The catalogue never goes
//! into a project: „Übernehmen“ creates one of them as an ordinary entry of
//! `cad/surfaces.json`, with an ID of its own.

use serde_json::Value;

/// The Surfaces of the catalogue, each the fields of an entry of `cad/surfaces.json` without
/// its ID.
const SURFACE_CATALOG: &str = include_str!("../data/surface-catalog.json");

/// The Surfaces of the catalogue in their order, each an object with the fields of a Surface
/// (`name`, `color`, `texture`, `textureSize`, …) but no `id`.
pub(crate) fn surface_catalog() -> Vec<Value> {
    serde_json::from_str(SURFACE_CATALOG).expect("the surface catalogue is a JSON array")
}
