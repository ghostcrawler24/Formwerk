#include <BRepAdaptor_Surface.hxx>
#include <BRepMesh_IncrementalMesh.hxx>
#include <BRep_Tool.hxx>
#include <Poly_PolygonOnTriangulation.hxx>
#include <Poly_Triangulation.hxx>
#include <Standard_Failure.hxx>
#include <TopExp.hxx>
#include <TopLoc_Location.hxx>
#include <TopTools_IndexedDataMapOfShapeListOfShape.hxx>
#include <TopTools_ListOfShape.hxx>
#include <TopoDS.hxx>
#include <TopoDS_Edge.hxx>
#include <TopoDS_Face.hxx>
#include <bindings_common.hxx>
#include <gp.hxx>
#include <gp_Pnt.hxx>
#include <gp_Pnt2d.hxx>
#include <gp_Vec.hxx>
#include <initializer_list>
#include <stdexcept>
#include <vector>

// Formwerk: an edge as one of its faces sees it after the triangulation: the nodes along the
// edge and the outward normal of the face at each of them (zero where the surface has none).
struct EdgeOnFace {
  std::vector<gp_Pnt> points;
  std::vector<gp_Vec> normals;
};

inline EdgeOnFace edge_on_face(const TopoDS_Edge &edge, const TopoDS_Face &face) {
  TopLoc_Location location;
  const opencascade::handle<Poly_Triangulation> triangulation = BRep_Tool::Triangulation(face, location);
  if (triangulation.IsNull() || !triangulation->HasUVNodes()) {
    throw std::runtime_error("face without triangulation");
  }
  const opencascade::handle<Poly_PolygonOnTriangulation> polygon =
      BRep_Tool::PolygonOnTriangulation(edge, triangulation, location);
  if (polygon.IsNull()) {
    throw std::runtime_error("edge without triangulation");
  }

  const BRepAdaptor_Surface surface(face, Standard_False);
  EdgeOnFace result;
  for (Standard_Integer i = 1; i <= polygon->NbNodes(); ++i) {
    const Standard_Integer node = polygon->Node(i);
    result.points.push_back(triangulation->Node(node).Transformed(location.Transformation()));

    const gp_Pnt2d uv = triangulation->UVNode(node);
    gp_Pnt point;
    gp_Vec along_u, along_v;
    surface.D1(uv.X(), uv.Y(), point, along_u, along_v);
    const gp_Vec normal = along_u.Crossed(along_v);
    result.normals.push_back(face.Orientation() == TopAbs_REVERSED ? normal.Reversed() : normal);
  }
  return result;
}

// Formwerk: whether two faces meet at `crease_angle` (radians) or more somewhere along an edge.
inline bool is_crease(const EdgeOnFace &first, const EdgeOnFace &second, const double crease_angle) {
  if (first.normals.size() != second.normals.size()) {
    return true;
  }
  for (std::size_t i = 0; i < first.normals.size(); ++i) {
    const gp_Vec &a = first.normals[i];
    const gp_Vec &b = second.normals[i];
    if (a.Magnitude() <= gp::Resolution() || b.Magnitude() <= gp::Resolution()) {
      continue;
    }
    if (a.Angle(b) >= crease_angle) {
      return true;
    }
  }
  return false;
}

// Formwerk: the edges of a triangulated shape as segments, x, y, z of both ends each, split at
// the nodes of the triangulation. Left out are the edges whose faces meet at less than
// `crease_angle` (radians) all along, also the seam of a closed surface, whose two faces are the
// same one. An edge of a single face is a border and stays. Throws std::runtime_error, which cxx
// turns into an error, also for an exception of OpenCascade.
inline std::unique_ptr<std::vector<double>> BRepMesh_crease_edges(const TopoDS_Shape &shape,
                                                                  const double crease_angle) {
  try {
    TopTools_IndexedDataMapOfShapeListOfShape faces_by_edge;
    TopExp::MapShapesAndAncestors(shape, TopAbs_EDGE, TopAbs_FACE, faces_by_edge);

    std::unique_ptr<std::vector<double>> ends(new std::vector<double>());
    for (Standard_Integer i = 1; i <= faces_by_edge.Extent(); ++i) {
      const TopoDS_Edge &edge = TopoDS::Edge(faces_by_edge.FindKey(i));
      const TopTools_ListOfShape &faces = faces_by_edge.FindFromIndex(i);
      if (faces.IsEmpty() || BRep_Tool::Degenerated(edge)) {
        continue;
      }

      const EdgeOnFace first = edge_on_face(edge, TopoDS::Face(faces.First()));
      bool crease = faces.Extent() == 1;
      TopTools_ListOfShape::Iterator face(faces);
      for (face.Next(); face.More() && !crease; face.Next()) {
        crease = is_crease(first, edge_on_face(edge, TopoDS::Face(face.Value())), crease_angle);
      }
      if (!crease) {
        continue;
      }

      for (std::size_t j = 1; j < first.points.size(); ++j) {
        for (const gp_Pnt &end : {first.points[j - 1], first.points[j]}) {
          ends->push_back(end.X());
          ends->push_back(end.Y());
          ends->push_back(end.Z());
        }
      }
    }
    return ends;
  } catch (const Standard_Failure &failure) {
    throw std::runtime_error(failure.GetMessageString());
  }
}
