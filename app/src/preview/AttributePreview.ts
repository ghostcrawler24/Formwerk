/**
 * What a preview of a CAD Attribute shows (#186), as plain data: the UI draws it from these
 * values, and tests read them back with `previewContent` instead of the picture. Colours are
 * `#rrggbb`; a pen colour is `null` where the Pen Set has no such pen.
 */
export type AttributePreview =
  | PenPreview
  | HatchPatternPreview
  | MaterialPreview
  | SurfacePreview
  | AssemblyPreview
  | LineTypePreview
  | StatusLinePreview
  | OpeningTypePreview;

/** A pen: a colour field as thick as the pen, its width in mm on paper. */
export interface PenPreview {
  readonly kind: "pen";
  readonly number: number;
  readonly color: string;
  readonly width: number;
}

/** A Hatch Pattern: its fill with its pens. */
export interface HatchPatternPreview {
  readonly kind: "hatchPattern";
  readonly hatch: PreviewHatch;
}

/** A Building Material: its cut hatch with the pens of the material, and its Surface's colour. */
export interface MaterialPreview {
  readonly kind: "buildingMaterial";
  readonly materialId: string;
  /** `null` if the material names no Hatch Pattern of the project. */
  readonly hatch: PreviewHatch | null;
  /** `null` if the material names no Surface of the project. */
  readonly surfaceColor: string | null;
}

/** A Surface: a sphere in its colour, with its supplied texture (`builtin:<name>`) or none. */
export interface SurfacePreview {
  readonly kind: "surface";
  readonly surfaceId: string;
  readonly color: string;
  readonly texture: string | null;
}

/**
 * An Assembly: a section through its layers from the left face to the right one, each as
 * thick as it is (m), filled with the cut hatch of its Building Material.
 */
export interface AssemblyPreview {
  readonly kind: "assembly";
  readonly assemblyId: string;
  readonly layers: readonly {
    readonly materialId: string | null;
    readonly thickness: number;
    readonly hatch: PreviewHatch | null;
  }[];
}

/**
 * A Line Type: a piece of the line, its dashes and the gap after each in turn, in mm on paper
 * or (with `scale: "model"`) in m; none for a solid line.
 */
export interface LineTypePreview {
  readonly kind: "lineType";
  readonly lineTypeId: string;
  readonly dashes: readonly { readonly dash: number; readonly gap: number }[];
  readonly scale: "paper" | "model";
}

/**
 * How an Umbau-Filter draws the lines of a Renovation Status (#587): the colour and the width in
 * mm on paper where it sets them (`null`: those of the Stiftset) and the dashes of its Line
 * Type, like those of a {@link LineTypePreview}; none for a solid line or without one.
 */
export interface StatusLinePreview {
  readonly kind: "statusLine";
  readonly color: string | null;
  readonly width: number | null;
  readonly dashes: LineTypePreview["dashes"];
  readonly scale: LineTypePreview["scale"];
}

/**
 * A Window or Door Type (#344): its front, seen from outside, as a frame divided into `columns`
 * fields across and `rows` up (a window by its mullions and transoms, a door by its leaves);
 * an empty window without frame and glass is its opening only.
 */
export interface OpeningTypePreview {
  readonly kind: "windowType" | "doorType";
  readonly typeId: string;
  readonly columns: number;
  readonly rows: number;
  readonly empty: boolean;
}

/**
 * A fill of a Hatch Pattern: a solid fill or line families (angle in degrees, spacing and
 * offset in mm on paper or, with `scale: "model"`, in m), in the colour of the foreground pen
 * at `opacity` (0–100 %) over the colour of the background pen (`null`: transparent).
 */
export interface PreviewHatch {
  readonly hatchPatternId: string;
  readonly kind: "solid" | "lines";
  readonly lines: readonly {
    readonly angle: number;
    readonly spacing: number;
    readonly offset: number;
  }[];
  readonly scale: "paper" | "model";
  readonly foreground: string | null;
  readonly background: string | null;
  readonly opacity: number;
}
