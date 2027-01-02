/**
 * The 2D renderer of the floor plan (ADR 0024): buffers with a range per component, whose order is
 * in the index, shaders that work out widths, dashes and hatches, and an overlay for what is
 * highlighted.
 */
export { AREA_LAYOUT, isGlobal, patternAxes, type PlanArea } from "./AreaLayout";
export { AreaMaterials } from "./AreaMaterials";
export { type ComponentTriangles, trianglesFrom } from "./ComponentTriangles";
export {
  BACKGROUND_LAYOUT,
  type FaceTriangles,
  PICK_LAYOUT,
  type PlanBackground,
  type PlanFace,
} from "./FaceLayout";
export { FaceMaterials } from "./FaceMaterials";
export { LINE_LAYOUT, type PlanLine } from "./LineLayout";
export { LineMaterials } from "./LineMaterials";
export { OutlineMaterials } from "./OutlineMaterials";
export { middleOf, PlanOrigin, type PlanSource } from "./PlanOrigin";
export { enableSamples, PenUniforms, type PenView } from "./PlanShader";
export {
  type Block,
  type Look,
  type Place,
  type PlanRole,
  type RangeWrites,
  StoreyBuffer,
} from "./StoreyBuffer";
export { SOLID } from "./TableRows";
