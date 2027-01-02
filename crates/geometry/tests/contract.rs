//! Contract of every geometry engine (ADR 0003, ADR 0006, ADR 0007), run with an engine without
//! OpenCascade: [`PrismEngine`] builds each extrusion as a prism over the profile with its
//! arcs split into chords. `geometry-occt` runs the same contract with
//! `OpenCascadeEngine`. Engines that break one property each show that the contract
//! notices it.

use geometry::{
    DisplayMesh, FaceGroup, FaceNames, GeometryEngine, GeometryError, Plane, Profile, Segment,
    Solid, contract,
};

mod support;
use support::PrismEngine;

#[test]
fn prism_engine_fulfils_the_contract() {
    contract::assert_fulfilled_by(&PrismEngine);
}

#[test]
#[should_panic(expected = "should become a display mesh")]
fn engine_that_rejects_a_solid_breaks_the_contract() {
    contract::assert_fulfilled_by(&RejectingEngine);
}

#[test]
#[should_panic(expected = "entity ID")]
fn mesh_with_another_entity_id_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.entity_id = "wall-other".to_string();
    }));
}

#[test]
#[should_panic(expected = "beyond")]
fn index_beyond_the_vertices_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.indices[0] = (mesh.positions.len() / 3) as u32;
    }));
}

#[test]
#[should_panic(expected = "unit length")]
fn normals_without_unit_length_break_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.normals.iter_mut().for_each(|value| *value *= 2.0);
    }));
}

#[test]
#[should_panic(expected = "bounding box")]
fn mesh_beside_the_solid_breaks_the_contract() {
    // Shifted 0.1 m upwards: the same volume in the wrong place.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.positions
            .iter_mut()
            .skip(2)
            .step_by(3)
            .for_each(|z| *z += 0.1);
    }));
}

#[test]
#[should_panic(expected = "volume")]
fn mesh_without_part_of_its_top_face_breaks_the_contract() {
    // Same vertices, so the same bounding box, but the two triangles of the first face
    // are missing.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.indices.drain(..6);
    }));
}

#[test]
#[should_panic(expected = "bounding box of `extrude-oblique`")]
fn engine_that_extrudes_straight_up_breaks_the_contract() {
    contract::assert_fulfilled_by(&UprightEngine);
}

#[test]
#[should_panic(expected = "`extrude-arcs`")]
fn engine_that_builds_arcs_as_straight_lines_breaks_the_contract() {
    contract::assert_fulfilled_by(&ChordEngine);
}

#[test]
#[should_panic(expected = "volume of `difference`")]
fn engine_that_ignores_the_subtracted_solid_breaks_the_contract() {
    contract::assert_fulfilled_by(&KeepingEngine);
}

#[test]
#[should_panic(expected = "bounding box of `placed-arch`")]
fn engine_that_ignores_the_placement_breaks_the_contract() {
    contract::assert_fulfilled_by(&UnplacedEngine);
}

#[test]
#[should_panic(expected = "exactly one group")]
fn mesh_without_groups_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.groups.clear();
    }));
}

#[test]
#[should_panic(expected = "named after the faces")]
fn mesh_with_all_triangles_in_one_group_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.groups = vec![FaceGroup {
            name: "all".to_string(),
            start: 0,
            count: mesh.indices.len() as u32,
        }];
    }));
}

#[test]
#[should_panic(expected = "centroid of group `bottom` of `extrude-upwards`")]
fn mesh_with_the_top_face_in_the_bottom_group_breaks_the_contract() {
    // The bottom and the top of the box have two triangles each: the groups keep their
    // names and ranges, but the triangles change places.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        let range = |name: &str| {
            let group = mesh.groups.iter().find(|group| group.name == name).unwrap();
            group.start as usize..(group.start + group.count) as usize
        };
        let (bottom, top) = (range("bottom"), range("top"));
        let top_triangles = mesh.indices[top.clone()].to_vec();
        let bottom_triangles = mesh.indices[bottom.clone()].to_vec();
        mesh.indices.splice(bottom, top_triangles);
        mesh.indices.splice(top, bottom_triangles);
    }));
}

#[test]
#[should_panic(expected = "volume of `trim-slope`")]
fn engine_that_ignores_the_plane_of_a_trim_breaks_the_contract() {
    contract::assert_fulfilled_by(&TrimEngine(|plane| Plane {
        point: [0.0, 0.0, 1e3],
        ..plane
    }));
}

#[test]
#[should_panic(expected = "bounding box of `trim-slope`")]
fn engine_that_keeps_the_front_of_a_trim_breaks_the_contract() {
    contract::assert_fulfilled_by(&TrimEngine(|plane| Plane {
        normal: plane.normal.map(|value| -value),
        ..plane
    }));
}

#[test]
#[should_panic(expected = "normals of group `slope` of `trim-slope`")]
fn mesh_with_normals_against_the_plane_of_a_trim_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        let Some(slope) = mesh.groups.iter().find(|group| group.name == "slope") else {
            return;
        };
        let indices = &mesh.indices[slope.start as usize..(slope.start + slope.count) as usize];
        for &index in indices {
            let at = index as usize * 3;
            mesh.normals[at] *= -1.0;
        }
    }));
}

#[test]
#[should_panic(expected = "named after the faces")]
fn mesh_whose_cut_face_keeps_the_name_of_the_top_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        for group in &mut mesh.groups {
            if group.name == "slope" {
                group.name = "top".to_string();
            }
        }
    }));
}

#[test]
#[should_panic(expected = "should have edges")]
fn mesh_without_edges_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| mesh.edges.clear()));
}

#[test]
#[should_panic(expected = "two ends per segment")]
fn edge_with_one_end_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.edges.truncate(mesh.edges.len().saturating_sub(3));
    }));
}

#[test]
#[should_panic(expected = "should lie on its triangles")]
fn edges_beside_the_mesh_break_the_contract() {
    // Shifted 1 mm upwards: the edges of the top lie above it.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.edges
            .iter_mut()
            .skip(2)
            .step_by(3)
            .for_each(|z| *z += 0.001);
    }));
}

#[test]
#[should_panic(expected = "length of the edges")]
fn edge_across_a_plane_face_breaks_the_contract() {
    // The sides of the first triangle: one of them is the diagonal of its face.
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        let corner = |index: usize| {
            let at = mesh.indices[index] as usize * 3;
            [
                mesh.positions[at],
                mesh.positions[at + 1],
                mesh.positions[at + 2],
            ]
        };
        let sides = [[0, 1], [1, 2], [2, 0]].map(|side| side.map(corner));
        mesh.edges.extend(sides.as_flattened().as_flattened());
    }));
}

#[test]
#[should_panic(expected = "length of the edges")]
fn mesh_that_lacks_one_edge_breaks_the_contract() {
    contract::assert_fulfilled_by(&BrokenEngine(|mesh| {
        mesh.edges.truncate(mesh.edges.len().saturating_sub(6));
    }));
}

/// [`PrismEngine`] with one change to every display mesh.
struct BrokenEngine(fn(&mut DisplayMesh));

impl GeometryEngine for BrokenEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let mut mesh = PrismEngine.tessellate(solid, entity_id)?;
        (self.0)(&mut mesh);
        Ok(mesh)
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}

/// [`PrismEngine`] that trims by another plane, made from the trim's plane.
struct TrimEngine(fn(Plane) -> Plane);

impl GeometryEngine for TrimEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        let solid = match solid {
            Solid::Trim { solid, plane, name } => Solid::Trim {
                solid: solid.clone(),
                plane: (self.0)(*plane),
                name: name.clone(),
            },
            other => other.clone(),
        };
        PrismEngine.tessellate(&solid, entity_id)
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}

/// [`PrismEngine`] that extrudes every profile straight up by the vector's height.
struct UprightEngine;

impl GeometryEngine for UprightEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        PrismEngine.tessellate(&map_extrusions(solid, &upright), entity_id)
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}

fn upright(solid: &Solid) -> Solid {
    match solid {
        Solid::Extrude {
            profile,
            vector,
            names,
        } => Solid::Extrude {
            profile: profile.clone(),
            vector: [0.0, 0.0, vector[2]],
            names: names.clone(),
        },
        other => other.clone(),
    }
}

/// [`PrismEngine`] that replaces every arc by two straight lines through its three points,
/// both with the arc's name.
struct ChordEngine;

impl GeometryEngine for ChordEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        PrismEngine.tessellate(&map_extrusions(solid, &chords), entity_id)
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}

fn chords(solid: &Solid) -> Solid {
    match solid {
        Solid::Extrude {
            profile,
            vector,
            names,
        } => {
            let (segments, edges) = profile
                .segments
                .iter()
                .zip(&names.edges)
                .flat_map(|(segment, name)| match *segment {
                    Segment::Arc { through, end } => vec![
                        (Segment::Line { end: through }, name.clone()),
                        (Segment::Line { end }, name.clone()),
                    ],
                    line => vec![(line, name.clone())],
                })
                .unzip();
            Solid::Extrude {
                profile: Profile {
                    segments,
                    ..profile.clone()
                },
                vector: *vector,
                names: FaceNames {
                    edges,
                    ..names.clone()
                },
            }
        }
        other => other.clone(),
    }
}

/// The solid with `change` applied to each of its extrusions.
fn map_extrusions(solid: &Solid, change: &dyn Fn(&Solid) -> Solid) -> Solid {
    match solid {
        Solid::Extrude { .. } => change(solid),
        Solid::Union(first, second) => Solid::Union(
            Box::new(map_extrusions(first, change)),
            Box::new(map_extrusions(second, change)),
        ),
        Solid::Difference(kept, subtracted) => Solid::Difference(
            Box::new(map_extrusions(kept, change)),
            Box::new(map_extrusions(subtracted, change)),
        ),
        Solid::Trim { solid, plane, name } => Solid::Trim {
            solid: Box::new(map_extrusions(solid, change)),
            plane: *plane,
            name: name.clone(),
        },
        Solid::Placed { solid, placement } => Solid::Placed {
            solid: Box::new(map_extrusions(solid, change)),
            placement: *placement,
        },
    }
}

/// [`PrismEngine`] that builds a placed solid where it lies in its own coordinates.
struct UnplacedEngine;

impl GeometryEngine for UnplacedEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        match solid {
            Solid::Placed { solid, .. } => PrismEngine.tessellate(solid, entity_id),
            other => PrismEngine.tessellate(other, entity_id),
        }
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}

/// [`PrismEngine`] that builds a difference as its first solid only.
struct KeepingEngine;

impl GeometryEngine for KeepingEngine {
    fn tessellate(&self, solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        match solid {
            Solid::Difference(kept, _) => PrismEngine.tessellate(kept, entity_id),
            other => PrismEngine.tessellate(other, entity_id),
        }
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}

/// Engine that builds no solid.
struct RejectingEngine;

impl GeometryEngine for RejectingEngine {
    fn tessellate(&self, _solid: &Solid, entity_id: &str) -> Result<DisplayMesh, GeometryError> {
        Err(GeometryError::Engine {
            entity_id: entity_id.to_string(),
            message: "no solids today".to_string(),
        })
    }

    fn geometry_version(&self) -> u32 {
        PrismEngine.geometry_version()
    }
}
