//! Names of the faces of a solid on the triangles of its OpenCascade mesh (ADR 0007).
//!
//! opencascade-rs builds extrusions, unions, differences and trims without a history of
//! their faces, and its mesh is one flat list of triangles. Every face of the built shape
//! still lies on a face of one of the solid's extrusions or on the plane of one of its
//! trims: a union or difference cuts faces into pieces but makes none of its own, a trim
//! makes only its cut face, and the triangulation puts the corners of every triangle onto
//! the face it covers. So each triangle gets the name of the face its three corners lie
//! on: the face whose surface they lie closest to within its bounds (the largest distance
//! of the three corners counts; a trim's plane has no bounds), among the faces whose normal
//! runs along the triangle's. The normal tells a bottom or top apart from the side of an
//! arc segment that its corners also touch. Where faces coincide, the one that comes first
//! wins: the faces of the extrusions in the order of the solid, then the trims' planes. The
//! extrusions of a placed solid are measured in its coordinates, its trims' planes moved
//! into place.

use geometry::{FaceGroup, Placement, Plane, Profile, Solid};
use glam::{DVec2, DVec3};

use crate::check::Curve;

/// Smallest cosine between a triangle's normal and a face's (in either direction) for the
/// triangle to lie on that face: up to 60°. A curved face's triangles deviate from its
/// normal by half the angle the triangulation's chords span (opencascade-rs fixes the
/// angular deflection at 0.5 rad); the sides of an upright extrusion stand at right
/// angles to its caps, those of a leaning one nearly so.
const NORMAL_ALIGNMENT: f64 = 0.5;

/// Largest distance of an arc from the polygon that stands for the profile when telling
/// whether a point lies within it (metres); a point between the two lies on the profile's
/// outline anyway.
const OUTLINE_TOLERANCE: f64 = 1e-4;

/// The triangles `indices` (three per triangle into `vertices`) ordered by the names of
/// the faces of `solid` they lie on, and their groups in the order of
/// [`Solid::face_names`]. Expects a solid that passed [`crate::check::check_solid`].
pub(crate) fn grouped(
    solid: &Solid,
    vertices: &[DVec3],
    indices: &[u32],
) -> (Vec<u32>, Vec<FaceGroup>) {
    let names = solid.face_names();
    let position = |name: &str| names.iter().position(|other| *other == name).unwrap_or(0);
    let (mut extrusions, mut cuts) = (Vec::new(), Vec::new());
    collect_operations(solid, &crate::UNPLACED, &mut extrusions, &mut cuts);
    let faces: Vec<NamedFace> = extrusions
        .iter()
        .flat_map(|extrusion| extrusion.faces(&names))
        .chain(cuts.iter().map(|(plane, name)| NamedFace {
            name: position(name),
            kind: FaceKind::Cut {
                point: DVec3::from(plane.point),
                normal: DVec3::from(plane.normal).normalize(),
            },
        }))
        .collect();

    let mut triangles_by_name: Vec<Vec<u32>> = vec![Vec::new(); names.len()];
    for triangle in indices.chunks_exact(3) {
        let corners = [0, 1, 2].map(|corner| vertices[triangle[corner] as usize]);
        let name = nearest_face(&faces, corners).map_or(0, |face| face.name);
        triangles_by_name[name].extend_from_slice(triangle);
    }

    let mut ordered = Vec::with_capacity(indices.len());
    let mut groups = Vec::new();
    for (name, triangles) in names.iter().zip(triangles_by_name) {
        if triangles.is_empty() {
            continue;
        }
        groups.push(FaceGroup {
            name: name.to_string(),
            start: ordered.len() as u32,
            count: triangles.len() as u32,
        });
        ordered.extend(triangles);
    }
    (ordered, groups)
}

/// The face the triangle with the corners `corners` lies on: among the faces whose normal
/// runs along the triangle's (all of them for a triangle without area), the first one of
/// the smallest distance.
fn nearest_face<'a>(faces: &'a [NamedFace<'a>], corners: [DVec3; 3]) -> Option<&'a NamedFace<'a>> {
    let normal = (corners[1] - corners[0])
        .cross(corners[2] - corners[0])
        .try_normalize();
    let centre = (corners[0] + corners[1] + corners[2]) / 3.0;
    let along = |face: &NamedFace| match normal {
        Some(normal) => face
            .normal_at(centre)
            .is_none_or(|face_normal| normal.dot(face_normal).abs() >= NORMAL_ALIGNMENT),
        None => true,
    };
    let nearest = |aligned: bool| {
        let mut best: Option<(&NamedFace, f64)> = None;
        for face in faces.iter().filter(|face| !aligned || along(face)) {
            let limit = best.map_or(f64::INFINITY, |(_, distance)| distance);
            let distance = face.distance(corners, limit);
            if distance < limit {
                best = Some((face, distance));
            }
        }
        best.map(|(face, _)| face)
    };
    nearest(true).or_else(|| nearest(false))
}

/// The extrusions of the solid, its coordinates in `placement`, and the planes of its trims
/// in project coordinates with the names of their cut faces, each in the solid's order.
fn collect_operations<'a>(
    solid: &'a Solid,
    placement: &Placement,
    extrusions: &mut Vec<Extrusion<'a>>,
    cuts: &mut Vec<(Plane, &'a str)>,
) {
    match solid {
        Solid::Extrude {
            profile,
            vector,
            names,
        } => extrusions.push(Extrusion {
            profile,
            placement: *placement,
            vector: DVec3::from(*vector),
            sides: profile
                .edges()
                .zip(&names.edges)
                .filter_map(|((from, segment), name)| {
                    Some((Curve::new(from, segment)?, name.as_str()))
                })
                .collect(),
            outline: profile
                .polyline(OUTLINE_TOLERANCE)
                .into_iter()
                .map(DVec2::from)
                .collect(),
            bottom: &names.bottom,
            top: &names.top,
        }),
        Solid::Union(first, second) | Solid::Difference(first, second) => {
            collect_operations(first, placement, extrusions, cuts);
            collect_operations(second, placement, extrusions, cuts);
        }
        Solid::Trim { solid, plane, name } => {
            collect_operations(solid, placement, extrusions, cuts);
            cuts.push((
                Plane {
                    point: placement.point(plane.point),
                    normal: placement.vector(plane.normal),
                },
                name,
            ));
        }
        Solid::Placed {
            solid,
            placement: inner,
        } => collect_operations(solid, &placement.then(inner), extrusions, cuts),
    }
}

/// An extrusion of the solid with the geometry of its profile worked out, in the
/// coordinates of its placement.
struct Extrusion<'a> {
    profile: &'a Profile,
    placement: Placement,
    vector: DVec3,
    /// The segments of the profile, each with the name of the face it sweeps.
    sides: Vec<(Curve, &'a str)>,
    /// The profile as a polygon, its arcs split into chords.
    outline: Vec<DVec2>,
    bottom: &'a str,
    top: &'a str,
}

impl<'a> Extrusion<'a> {
    /// Its faces: one per segment of the profile, the bottom and the top, each with the
    /// position of its name among `names`.
    fn faces(&'a self, names: &[&str]) -> Vec<NamedFace<'a>> {
        let position = |name: &str| names.iter().position(|other| *other == name).unwrap_or(0);
        let sides = self.sides.iter().map(|(curve, name)| NamedFace {
            name: position(name),
            kind: FaceKind::Side(self, *curve),
        });
        let caps =
            [(self.bottom, DVec3::ZERO), (self.top, self.vector)].map(|(name, shift)| NamedFace {
                name: position(name),
                kind: FaceKind::Cap(self, shift),
            });
        sides.chain(caps).collect()
    }

    /// The point `point` of project coordinates in the coordinates of the extrusion.
    fn local(&self, point: DVec3) -> DVec3 {
        DVec3::from(self.placement.local_point(point.to_array()))
    }

    /// The direction `vector` of the coordinates of the extrusion in project coordinates.
    fn placed(&self, vector: DVec3) -> DVec3 {
        DVec3::from(self.placement.vector(vector.to_array()))
    }

    /// The point of the profile's plane that `point` (in the coordinates of the extrusion)
    /// was swept from along the vector, and how far along the vector it lies (0 in the
    /// profile's plane, 1 at the top).
    fn swept_from(&self, point: DVec3) -> (DVec2, f64) {
        let along = (point.z - self.profile.z) / self.vector.z;
        (point.truncate() - self.vector.truncate() * along, along)
    }

    /// Distance of `point`, in the profile's plane, from the area the profile encloses: 0
    /// inside, otherwise its distance from the nearest segment.
    fn distance_from_area(&self, point: DVec2) -> f64 {
        if inside(&self.outline, point) {
            return 0.0;
        }
        self.sides
            .iter()
            .map(|(curve, _)| curve.distance_to(point))
            .fold(f64::INFINITY, f64::min)
    }
}

/// A face of an extrusion or the plane of a trim and the position of its name in
/// [`Solid::face_names`].
struct NamedFace<'a> {
    name: usize,
    kind: FaceKind<'a>,
}

enum FaceKind<'a> {
    /// The face a segment of the profile sweeps along the vector.
    Side(&'a Extrusion<'a>, Curve),
    /// The profile itself moved by the vector: zero at the bottom, the whole vector at
    /// the top.
    Cap(&'a Extrusion<'a>, DVec3),
    /// The plane of a trim through `point` with the unit normal `normal`.
    Cut { point: DVec3, normal: DVec3 },
}

impl NamedFace<'_> {
    /// The face's unit normal (in one of its two directions) near `point`, or `None` if it
    /// has none there.
    fn normal_at(&self, point: DVec3) -> Option<DVec3> {
        match &self.kind {
            FaceKind::Side(extrusion, curve) => {
                let (from, _) = extrusion.swept_from(extrusion.local(point));
                let direction = curve.direction_at(from);
                let normal = direction.extend(0.0).cross(extrusion.vector);
                extrusion.placed(normal).try_normalize()
            }
            FaceKind::Cap(extrusion, _) => Some(extrusion.placed(DVec3::Z)),
            FaceKind::Cut { normal, .. } => Some(*normal),
        }
    }

    /// The largest distance of the corners from the face, each measured in the profile's
    /// plane from the segment or the profile and along the vector from the face's ends, or
    /// from a trim's plane; any value from `limit` up once one corner reaches it.
    fn distance(&self, corners: [DVec3; 3], limit: f64) -> f64 {
        let mut largest: f64 = 0.0;
        for corner in corners {
            largest = largest.max(self.corner_distance(corner, limit));
            if largest >= limit {
                break;
            }
        }
        largest
    }

    fn corner_distance(&self, corner: DVec3, limit: f64) -> f64 {
        match &self.kind {
            FaceKind::Side(extrusion, curve) => {
                let (from, along) = extrusion.swept_from(extrusion.local(corner));
                let beyond = (along - along.clamp(0.0, 1.0)).abs() * extrusion.vector.length();
                curve.distance_to(from) + beyond
            }
            FaceKind::Cap(extrusion, shift) => {
                let corner = extrusion.local(corner);
                let height = (corner.z - extrusion.profile.z - shift.z).abs();
                if height >= limit {
                    return height;
                }
                height + extrusion.distance_from_area(corner.truncate() - shift.truncate())
            }
            FaceKind::Cut { point, normal } => (corner - *point).dot(*normal).abs(),
        }
    }
}

/// Whether `point` lies inside the closed polygon `corners` (even-odd rule).
fn inside(corners: &[DVec2], point: DVec2) -> bool {
    let mut inside = false;
    for (index, &a) in corners.iter().enumerate() {
        let b = corners[(index + 1) % corners.len()];
        if (a.y > point.y) != (b.y > point.y) {
            let x = a.x + (point.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if point.x < x {
                inside = !inside;
            }
        }
    }
    inside
}
