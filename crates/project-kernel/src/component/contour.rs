//! Pen and Line Type of the contour of a wall or slab in plan: `parameters.cutContourPen`
//! and `parameters.cutContourLineTypeRef` (#178, for the slab #471).

use crate::ProjectSnapshot;
use crate::cad_attribute_table::pen;
use crate::cad_attributes::CadAttributeKind;
use crate::derivation::DEFAULT_CUT_CONTOUR_PEN;
use crate::line_types::{LineTypeKind, derive_line_types};
use crate::object_parameters::{
    ParameterDefinition, ParameterGroup, ParameterKind, ParameterValue,
};
use crate::parameter_schema::{InitialValue, SchemaField};

/// Key of the pen of the contour, `parameters.cutContourPen`: pen 1 without one.
pub(super) const CUT_CONTOUR_PEN: &str = "cutContourPen";

/// Key of the Line Type of the contour, `parameters.cutContourLineTypeRef`: solid without
/// one.
pub(super) const CUT_CONTOUR_LINE_TYPE_REF: &str = "cutContourLineTypeRef";

/// „Konturstift“ and „Linientyp der Kontur“ of the group „Darstellung“. None is pen 1 and
/// solid, as in the record; a new component gets pen 1 and the first solid Line Type.
pub(super) fn contour_fields() -> [SchemaField; 2] {
    let pen_1 = ParameterValue::Number(f64::from(DEFAULT_CUT_CONTOUR_PEN));
    [
        SchemaField::new(ParameterDefinition {
            group: ParameterGroup::Display,
            optional: true,
            ..pen(CUT_CONTOUR_PEN, "Konturstift")
        })
        .at("parameters.cutContourPen")
        .standard(pen_1.clone())
        .initial(InitialValue::Value(pen_1)),
        SchemaField::new(ParameterDefinition {
            optional: true,
            ..ParameterDefinition::new(
                CUT_CONTOUR_LINE_TYPE_REF,
                "Linientyp der Kontur",
                ParameterGroup::Display,
                ParameterKind::CadAttribute(CadAttributeKind::LineType),
            )
        })
        .at("parameters.cutContourLineTypeRef")
        .initial(InitialValue::FromProject(|snapshot, _| {
            first_solid_line_type(snapshot).map(ParameterValue::Text)
        })),
    ]
}

/// The first solid Line Type of the project, in the order of its file (#210); `None` without
/// one, which draws solid as well.
fn first_solid_line_type(snapshot: &ProjectSnapshot) -> Option<String> {
    derive_line_types(snapshot)
        .into_iter()
        .find(|line_type| line_type.kind() == LineTypeKind::Solid)
        .map(|line_type| line_type.id().to_string())
}
