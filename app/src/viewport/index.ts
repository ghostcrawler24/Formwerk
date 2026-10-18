/**
 * The viewport: the only module of the UI that uses three.js. Everything else imports it
 * from here and talks to it in plain data: a scene of display meshes, a preview line,
 * the IDs to highlight, and back the ID of a clicked component and the pointer in
 * project coordinates. See "Viewport" in app/README.md.
 */

export {
  Viewport,
  viewportContent,
  type PreviewLine,
  type ProjectPoint,
  type ViewportContent,
  type ViewportMesh,
  type ViewportOptions,
  type ViewportPointer,
  type ViewportScene,
} from "./Viewport";
export { ViewportView, type ViewportViewProps } from "./ViewportView";
