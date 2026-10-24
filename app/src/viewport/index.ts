/**
 * The viewport: the only module of the UI that uses three.js. Everything else imports it
 * from here and talks to it in plain data: a scene of display meshes, the shapes of a
 * preview, the IDs to highlight, and back the ID of a clicked component with the hotspots
 * under the pointer (end points and reference lines of walls, bodies), the pointer in
 * project coordinates and drags with the components they touch. Beside the floor plan
 * ({@link Viewport}) it has the 3D view ({@link ModelViewport}), perspective, simply shaded
 * or fully rendered, which reports clicks and double clicks on components. See "Viewport" in
 * app/README.md.
 */

export {
  EDGE_PIXELS,
  HOTSPOT_PIXELS,
  REFERENCE_LINE_PIXELS,
  Viewport,
  viewportContent,
  type PreviewGuideLine,
  type PreviewLabel,
  type PreviewLine,
  type PreviewOutlines,
  type PreviewArea,
  type PreviewCopySign,
  type PreviewRotation,
  type PreviewMirror,
  type PreviewDimension,
  type PreviewPolygon,
  type PreviewRectangle,
  type PreviewShape,
  type PreviewSnapMarker,
  type PreviewUserOrigin,
  type ProjectPoint,
  type SnapKind,
  type ViewportContent,
  type ViewportCutPolygon,
  type ViewportHatchPattern,
  type ViewportHatchOrientation,
  type ViewportGrid,
  type ViewportGridLine,
  type ViewportLine,
  type ViewportLineType,
  type ViewportLineWeight,
  type ViewportOutline,
  type ViewportPen,
  type ViewportPointerKind,
  type ViewportPointerShape,
  type ViewportPointerStyle,
  type ViewportPointerTool,
  type ViewportPlanArea,
  type ViewportPlanLine,
  type ViewportDrag,
  type ViewportHotspot,
  type ViewportMesh,
  type ViewportOptions,
  type ViewportPointer,
  type ViewportReferenceLine,
  type ViewportScene,
  type ViewportWall,
} from "./Viewport";
export { DEFAULT_PAPER_SCALE, GRID_MIN_PIXELS, hatchSegments } from "./PlanGeometry";
export { ViewportView, type ViewportViewProps } from "./ViewportView";
export {
  type ViewportProposal,
  type ViewportProposed,
  type ViewportProposedComponent,
} from "./Proposed";
export {
  boxMappingUvs,
  MODEL_DEFAULT_COLOR,
  ModelViewport,
  modelViewportContent,
  type ModelDisplayMode,
  type ModelEmission,
  type ModelFaceGroup,
  type ModelMaterialContent,
  type ModelMesh,
  type ModelScene,
  type ModelSurface,
  type ModelViewportContent,
  type ModelViewportOptions,
} from "./ModelViewport";
export { ModelViewportView, type ModelViewportViewProps } from "./ModelViewportView";
export { BUILTIN_TEXTURE_PIXELS, builtinTexturePixels } from "./BuiltinTextures";
