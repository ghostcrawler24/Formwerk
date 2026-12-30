//! The Saved Views (#578): a View with a fixed scale, region and look, a Project Record
//! without host each (`record_folder.rs`), `saved-views/saved-view-001.json`:
//!
//! ```json
//! {"id":"saved-view-001","recordSchemaVersion":1,"type":"savedView",
//!  "name":"Umbau 1:50","viewRef":"view-001","scale":50,
//!  "region":{"center":[4.0,3.0],"width":12.0},
//!  "penSetRef":"pen-set-004","layerCombinationRef":"layer-combination-001",
//!  "display":{"style":"hiddenLine"}}
//! ```
//!
//! A View may have any number of them. `name`, `viewRef` and `scale` are always there;
//! without `region` it shows the whole View, without a reference or `display.style` the
//! standard counts. A reference to a combination the project lacks is only a warning, and the
//! standard counts too ([`SavedView::combination`]). The merge takes a Saved View per field
//! like a Note. It goes with its View when the Storey is deleted (`floor_plan_view.rs`).

use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use crate::cad_attributes::CadAttributeKind;
use crate::record_folder::SAVED_VIEWS;
use crate::representation::{CadAttribute, EntityKind, string_field};
use crate::validation::ValidationDiagnostic;
use crate::{ChangedRecord, ProjectKernelError, ProjectRecord, ProjectSnapshot};

/// `display.style` of a View without a Saved View, and of a Saved View without one.
pub(crate) const HIDDEN_LINE: &str = "hiddenLine";
/// Every `display.style` of a Saved View.
const DISPLAY_STYLES: [&str; 2] = [HIDDEN_LINE, "wireframe"];
/// The scale of a View without a Saved View, 1:100.
const STANDARD_SCALE: f64 = 100.0;

/// The fields that name one combination each, with the kind of entry under `cad/`.
const COMBINATIONS: [(&str, CadAttributeKind); 2] = [
    ("penSetRef", CadAttributeKind::PenSet),
    ("layerCombinationRef", CadAttributeKind::LayerCombination),
];

/// Input of „Saved View anlegen“ (#580): what a Saved View always has.
#[derive(Debug, Clone, PartialEq)]
pub struct NewSavedView {
    /// ID of the View it shows, e.g. `view-001`.
    pub view_id: String,
    /// Its name, e.g. „Umbau 1:50“.
    pub name: String,
    /// The denominator of its scale, 50 for 1:50; above 0.
    pub scale: f64,
}

/// A Saved View as the project has it.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedView {
    id: String,
    record_path: PathBuf,
    name: String,
    view_reference: Option<String>,
    scale: f64,
    region: Option<ViewRegion>,
    combinations: Vec<(CadAttributeKind, String)>,
    display_style: Option<String>,
}

/// The part of its View a Saved View shows, in metres of the project.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewRegion {
    pub center: [f64; 2],
    pub width: f64,
}

impl SavedView {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn record_path(&self) -> &Path {
        &self.record_path
    }

    /// Its name, e.g. „Umbau 1:50“; empty if the record has none.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// ID of the View it shows.
    pub fn view_reference(&self) -> Option<&str> {
        self.view_reference.as_deref()
    }

    /// The denominator of its scale, 50 for 1:50; 100 if the record has none that counts.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    /// The part of the View it shows; `None` for the whole View.
    pub fn region(&self) -> Option<ViewRegion> {
        self.region
    }

    /// The ID of the combination of `kind` it names, e.g. its Pen Set, whether the project
    /// has it or not.
    pub fn combination_reference(&self, kind: CadAttributeKind) -> Option<&str> {
        self.combinations
            .iter()
            .find(|(named, _)| *named == kind)
            .map(|(_, id)| id.as_str())
    }

    /// The combination of `kind` it is shown with; `None` for the standard, if it names none
    /// or one `snapshot` lacks.
    pub fn combination<'s>(
        &self,
        snapshot: &'s ProjectSnapshot,
        kind: CadAttributeKind,
    ) -> Option<&'s CadAttribute> {
        snapshot.cad_attribute_of(kind, self.combination_reference(kind)?)
    }

    /// `display.style`, e.g. `wireframe`; `None` for the standard.
    pub fn display_style(&self) -> Option<&str> {
        self.display_style.as_deref()
    }
}

/// The Saved Views of `records`, by path; a record without `id` is left out.
pub(crate) fn parse_saved_views(records: &[ProjectRecord]) -> Vec<SavedView> {
    SAVED_VIEWS
        .records(records)
        .filter_map(|(record, json)| {
            Some(SavedView {
                id: string_field(json, "id")?.to_string(),
                record_path: record.relative_path().to_path_buf(),
                name: string_field(json, "name").unwrap_or("").to_string(),
                view_reference: string_field(json, "viewRef").map(str::to_string),
                scale: json
                    .get("scale")
                    .and_then(positive)
                    .unwrap_or(STANDARD_SCALE),
                region: json.get("region").and_then(region),
                combinations: COMBINATIONS
                    .into_iter()
                    .filter_map(|(field, kind)| {
                        Some((kind, string_field(json, field)?.to_string()))
                    })
                    .collect(),
                display_style: json
                    .get("display")
                    .and_then(|display| string_field(display, "style"))
                    .map(str::to_string),
            })
        })
        .collect()
}

/// „Saved View anlegen“ on a project state: the new ID and the new record. An error without a
/// name, for a View the project lacks and for a scale that is not a number above 0.
pub(crate) fn create_saved_view(
    snapshot: &ProjectSnapshot,
    saved_view: &NewSavedView,
) -> Result<(Vec<String>, Vec<ChangedRecord>), ProjectKernelError> {
    if saved_view.name.trim().is_empty() {
        return Err(ProjectKernelError::invalid_change(
            "a Saved View needs a name",
        ));
    }
    if !is_view(snapshot, &saved_view.view_id) {
        return Err(ProjectKernelError::invalid_change(format!(
            "{} is no View",
            saved_view.view_id
        )));
    }
    if !(saved_view.scale.is_finite() && saved_view.scale > 0.0) {
        return Err(ProjectKernelError::invalid_change(
            "the scale of a Saved View must be a number above 0",
        ));
    }
    let (id, records) = SAVED_VIEWS.create(
        snapshot,
        json!({
            "name": saved_view.name,
            "viewRef": saved_view.view_id,
            "scale": scale_number(saved_view.scale),
        }),
    );
    Ok((vec![id], records))
}

/// `scale` as the record writes it: a whole number without a decimal point, `50` for 1:50.
fn scale_number(scale: f64) -> Value {
    if scale.fract() == 0.0 && scale <= f64::from(u32::MAX) {
        json!(scale as u32)
    } else {
        json!(scale)
    }
}

/// Whether the project has the View `id`.
fn is_view(snapshot: &ProjectSnapshot, id: &str) -> bool {
    snapshot
        .index()
        .entity(id)
        .is_some_and(|entry| entry.kind() == EntityKind::View)
}

/// `value` as a number above 0.
fn positive(value: &Value) -> Option<f64> {
    value.as_f64().filter(|number| *number > 0.0)
}

/// `value` as a region `{center: [x, y], width}` with a width above 0.
fn region(value: &Value) -> Option<ViewRegion> {
    let [x, y] = value.get("center")?.as_array()?.as_slice() else {
        return None;
    };
    Some(ViewRegion {
        center: [x.as_f64()?, y.as_f64()?],
        width: positive(value.get("width")?)?,
    })
}

/// The checks of the Saved Views beyond those of every record without host: a name, a View of
/// the project and a scale above 0; a region, combinations and a style that can be read. A
/// combination the project lacks is a warning.
pub(crate) fn validate_saved_views(
    snapshot: &ProjectSnapshot,
    diagnostics: &mut Vec<ValidationDiagnostic>,
) {
    for (record, json) in SAVED_VIEWS.validate(snapshot, diagnostics) {
        let path = || Some(record.relative_path().to_path_buf());
        let id = string_field(json, "id").unwrap_or("<unknown>");
        let mut error = |message: &str| {
            diagnostics.push(ValidationDiagnostic::error(
                path(),
                format!("Saved View {id} {message}"),
            ));
        };
        if string_field(json, "name").is_none_or(|name| name.trim().is_empty()) {
            error("must have a name");
        }
        if json.get("scale").and_then(positive).is_none() {
            error("scale must be a number above 0, e.g. 50 for 1:50");
        }
        if json
            .get("region")
            .is_some_and(|value| region(value).is_none())
        {
            error("region must have a center [x, y] and a width above 0");
        }
        if let Some(display) = json.get("display") {
            let style = display.get("style");
            let known = style.is_none_or(|style| {
                DISPLAY_STYLES
                    .iter()
                    .any(|known| style.as_str() == Some(known))
            });
            if !display.is_object() || !known {
                error(&format!(
                    "display.style must be {}",
                    DISPLAY_STYLES.join(" or ")
                ));
            }
        }

        let view = string_field(json, "viewRef");
        let has_view = view.is_some_and(|view| is_view(snapshot, view));
        if !has_view {
            let message = match view {
                Some(view) => format!("Saved View {id} references missing View {view}"),
                None => format!("Saved View {id} must name its View in viewRef"),
            };
            diagnostics.push(ValidationDiagnostic::error(path(), message).with_code("viewMissing"));
        }

        for (field, kind) in COMBINATIONS {
            let Some(value) = json.get(field) else {
                continue;
            };
            let Some(target) = value.as_str() else {
                diagnostics.push(ValidationDiagnostic::error(
                    path(),
                    format!(
                        "Saved View {id} {field} must be the ID of a {}",
                        kind.label()
                    ),
                ));
                continue;
            };
            if snapshot.cad_attribute_of(kind, target).is_none() {
                diagnostics.push(
                    ValidationDiagnostic::warning(
                        path(),
                        format!(
                            "Saved View {id} references missing {} {target}; the standard counts",
                            kind.label()
                        ),
                    )
                    .with_code("combinationMissing"),
                );
            }
        }
    }
}
