/**
 * The 2D renderer of the floor plan (ADR 0024): buffers with a range per component, whose order is
 * in the index, and shaders that work out widths and dashes. So far its lines (#660).
 */
export { LineBuffer, type LineBlock, type LinePlace, type RangeWrites } from "./LineBuffer";
export { LineMaterials, type LineView } from "./LineMaterials";
export { SOLID } from "./LineTypeTable";
export { lineGeometry, repaintLines, type LineLook } from "./LineVertices";
