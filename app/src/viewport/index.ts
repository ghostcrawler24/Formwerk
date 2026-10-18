/**
 * The viewport: the only module of the UI that uses three.js. Everything else imports it
 * from here and talks to it in plain data: a scene of display meshes, the shapes of a
 * preview, the IDs to highlight, and back the ID of a clicked component, the pointer in
 * project coordinates and drags with the components they touch. See "Viewport" in
 * app/README.md.
 */

export {
  Viewport,
  viewportContent,
  type PreviewLine,
  type PreviewOutlines,
  type PreviewRectangle,
  type PreviewShape,
  type ProjectPoint,
  type ViewportContent,
  type ViewportDrag,
  type ViewportMesh,
  type ViewportOptions,
  type ViewportPointer,
  type ViewportScene,
} from "./Viewport";
export { ViewportView, type ViewportViewProps } from "./ViewportView";
