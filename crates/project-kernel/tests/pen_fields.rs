//! The field kind „Stift“ (#186) at Seam A (ADR 0001): every field of a parameter list that
//! names a pen has the kind [`ParameterKind::Pen`], a pen number from 1 to 255, so that the UI
//! shows it as a choice of pens with their colour and width.

use project_kernel::{
    CadAttributeKind, ParameterBound, ParameterDefinition, ParameterKind,
    cad_attribute_parameter_list, parameter_list,
};

/// The keys of the fields of `list` with the kind Pen, also the columns of its tables, each
/// with its bounds and whether it may be empty.
fn pen_fields(list: &[ParameterDefinition]) -> Vec<(String, Option<f64>, Option<f64>, bool)> {
    let bound = |bound: Option<ParameterBound>| bound.map(|bound| bound.value);
    list.iter()
        .flat_map(|parameter| match &parameter.kind {
            ParameterKind::Table(columns) => pen_fields(columns),
            ParameterKind::Pen => vec![(
                parameter.key.clone(),
                bound(parameter.min),
                bound(parameter.max),
                parameter.optional,
            )],
            _ => Vec::new(),
        })
        .collect()
}

fn pen(key: &str, optional: bool) -> (String, Option<f64>, Option<f64>, bool) {
    (key.to_string(), Some(1.0), Some(255.0), optional)
}

#[test]
fn the_pens_of_the_cad_attributes_walls_and_slabs_are_fields_of_the_kind_pen() {
    let pens: Vec<_> = CadAttributeKind::ALL
        .into_iter()
        .map(|kind| (kind, pen_fields(&cad_attribute_parameter_list(kind))))
        .filter(|(_, pens)| !pens.is_empty())
        .collect();
    assert_eq!(
        pens,
        [
            (
                CadAttributeKind::HatchPattern,
                vec![pen("foregroundPen", false), pen("backgroundPen", true)]
            ),
            (
                CadAttributeKind::BuildingMaterial,
                vec![
                    pen("cutForegroundPen", false),
                    pen("cutBackgroundPen", true)
                ]
            ),
            // The boundary and end lines of each layer (#180).
            (
                CadAttributeKind::Assembly,
                vec![pen("boundaryPen", true), pen("endPen", true)]
            ),
            // The pen of the swing symbol of a door (#336, #344).
            (
                CadAttributeKind::DoorType,
                vec![pen("swingSymbol.pen", true)]
            ),
            // How an Umbau-Filter draws each Renovation Status (#587).
            (
                CadAttributeKind::RenovationFilter,
                vec![
                    pen("existing.pen", true),
                    pen("demolish.pen", true),
                    pen("new.pen", true)
                ]
            ),
            // How an Override-Regel draws what it hits (#590).
            (CadAttributeKind::OverrideRule, vec![pen("pen", true)]),
        ]
    );
    // The number of a pen in its Pen Set is no reference to a pen.
    let pen_set = cad_attribute_parameter_list(CadAttributeKind::PenSet);
    let ParameterKind::Table(columns) = &pen_set[1].kind else {
        panic!("the pens of a Pen Set are a table");
    };
    assert_eq!(columns[0].key, "number");
    assert_eq!(columns[0].kind, ParameterKind::Integer);

    assert_eq!(
        pen_fields(&parameter_list("wall").unwrap()),
        [pen("cutContourPen", true), pen("boundaryPen", true)]
    );
    // The cover hatch (#320), then the contour like the wall's (#471).
    assert_eq!(
        pen_fields(&parameter_list("slab").unwrap()),
        [
            pen("coverForegroundPen", false),
            pen("coverBackgroundPen", true),
            pen("cutContourPen", true)
        ]
    );
}
