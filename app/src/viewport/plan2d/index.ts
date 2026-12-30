/**
 * The 2D renderer of the floor plan (ADR 0024): buffers with a range per component, whose order is
 * in the index, and shaders that work out widths, dashes and hatches. So far its lines (#660), solid
 * fills and hatches (#661).
 */
export { AREA_LAYOUT, type AreaTriangles, isGlobal, patternAxes, type PlanArea } from "./AreaLayout";
export { AreaMaterials } from "./AreaMaterials";
export { LINE_LAYOUT, type PlanLine } from "./LineLayout";
export { LineMaterials } from "./LineMaterials";
export { PlanOrigin } from "./PlanOrigin";
export { PenUniforms, type PenView } from "./PlanShader";
export { type Block, type Place, type RangeWrites, StoreyBuffer } from "./StoreyBuffer";
