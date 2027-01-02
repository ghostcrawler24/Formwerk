/**
 * The previews of CAD Attributes in the lists to choose from (#186): small pictures of pens,
 * Hatch Patterns, Building Materials, Surfaces, Assemblies and Line Types, drawn as SVG from
 * plain data ({@link AttributePreview}), and the choice with preview ({@link PreviewSelect})
 * that the parameter list and the infobox show alike, and the choice from a list that can be as
 * long as the project has components ({@link LongSelect}). It knows no `BackendClient`: the
 * workspace builds the data from the CAD Attributes of the project
 * (`src/workspace/AttributePreviews.ts`). Tests read what a preview shows with
 * {@link previewContent}.
 */

export type {
  AssemblyPreview,
  AttributePreview,
  HatchPatternPreview,
  LineTypePreview,
  MaterialPreview,
  OpeningTypePreview,
  PenPreview,
  PreviewHatch,
  StatusLinePreview,
  SurfacePreview,
} from "./AttributePreview";
export { LongSelect, type LongOption } from "./LongSelect";
export { PreviewPicture, previewContent } from "./PreviewPicture";
export { PreviewSelect, type PreviewOption } from "./PreviewSelect";
