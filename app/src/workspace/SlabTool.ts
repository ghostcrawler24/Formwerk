import { useMemo } from "react";

import type {
  NewSlab,
  ParameterSetting,
  ProjectUnits,
  SceneSlab,
  SlabFromWalls,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { InfoboxField } from "../layout/contract";
import type { Vertex } from "../plan/Polygon";
import type { WallEdge } from "../plan/SlabFromWalls";
import type { ProjectPoint } from "../viewport";
import { roundToMillimetres } from "./Millimetres";
import { sessionSetting, useSessionSetting } from "./SessionSettings";
import { slabFields } from "./SlabInfobox";
import { useCadAttributeLists } from "./AttributePreviews";
import { useSlabDrawing } from "./SlabDrawing";
import { useToolPresets } from "./ToolPresets";
import type { ToolContext, ToolDescription, ToolInstance } from "./ToolRegistry";
import { lengthSymbol, lengthText, useUnits } from "./Units";
import { infoboxLengthFormat } from "./WallInfobox";

/** The edges of the walls the magic wand follows, for every tab and the session; not stored. */
export const MAGIC_WAND_EDGE = sessionSetting<WallEdge>("inside");

/** The edges of the field „Kante“, in its order. */
const MAGIC_WAND_EDGES: readonly { readonly value: WallEdge; readonly label: string }[] = [
  { value: "inside", label: "Innenkanten" },
  { value: "outside", label: "Außenkanten" },
  { value: "axis", label: "Achsen" },
];

/**
 * The tool *Decke* of the Tool Registry (#303): with the method of the infobox (see
 * `SLAB_METHODS` in `SlabDrawing.ts`) it turns clicks into the outline of a new slab on the Storey of the
 * view, each piece with the bulge of its arc, „Decke anlegen“ (`createSlab`) with the Werkzeug-Voreinstellungen of the slab
 * (`toolPresets("slab")`, loaded whenever it is switched on). A polygon closes with a click on
 * its first point (within the snap radius, from the third point on), with a double click or
 * with Enter, once it has three points; from its first point on, the palette „Segment“ chooses
 * the kind of the next piece, straight or one of the arcs of the Polywand (see
 * {@link WALL_SEGMENTS}). Backspace takes back the last point, Escape the whole outline.
 * Rechteck and Kreis end with their second click, Gedrehtes Rechteck with its third. The points
 * snap like those of the wall tool (drawing aid, tracker), and the preview shows the edges up
 * to the pointer. Points are rounded to 1e-9 m. With exactly one slab selected, the outline
 * becomes a cut-out of that slab instead, „Aussparung anlegen“ (`createSlabCutout`, #307), and
 * switching the tool on keeps that selection; otherwise switching it on clears the selection.
 * The answer of the backend goes to `handleChange`, so the new slab or the hole appears at once
 * and a change the kernel blocks or refuses shows its message.
 *
 * The magic wand (#317): with the method „Zauberstab“, or with `MAGIC_WAND_KEY` (Z, in
 * `SlabDrawing.ts`) held down before the first point of any method, a click into an area that walls of the Storey enclose
 * makes the slab of it, „Decke aus Wänden“ (`createSlabFromWalls`), along the inner faces, the
 * outer faces or the axes of the walls as the field „Kante“ says (shown with the method or the
 * key); over exactly one selected slab, a cut-out of it. A click in no enclosed area shows the
 * kernel's message.
 */
export const SLAB_TOOL = {
  id: "slab",
  action: { id: "slab-tool", label: "Decke", title: "Decke (F)", icon: "slab" },
  shortcut: "F",
  draws: { kind: "slab", page: "decke.md", named: "Die Decke", settingsExtra: "edgeAngles" },
  use: useSlabInstance,
} as const satisfies ToolDescription;

function useSlabInstance(context: ToolContext): ToolInstance {
  const { storeyId, scene, aids, handleChange, selection, on, active, clearTrack } = context;
  const backend = useBackend();
  const units = useUnits();
  const [edge, setEdge] = useSessionSetting(MAGIC_WAND_EDGE);
  const toolPresets = useToolPresets({
    tool: "slab",
    label: "Decke",
    title: "Startwerte neuer Decken",
    context,
  });
  const { parameters: presets } = toolPresets.presets;
  // The parameter list of the slab, for the fields of the infobox.
  const list = toolPresets.loaded?.list ?? [];
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  // For the previews of the fields of the infobox.
  const attributes = useCadAttributeLists(on);

  /**
   * Creates the slab whose outline the drawing made; ready for the next one.
   */
  const createSlabOf = async (outline: readonly Vertex[]) => {
    const ring = outline.map(({ point, bulge }) => ({
      point: [point[0], point[1]] as [number, number],
      bulge,
    }));
    const target = selectedSlab(selection.ids, scene.slabs);
    if (target !== null) {
      handleChange(await backend.createSlabCutout({ slabId: target.entityId, ring }));
      return;
    }
    await toolPresets.create(async (inTurn, { parameters }) => {
      const slab: NewSlab = {
        baseStorey: storeyId,
        outline: ring,
        parameters: [...parameters],
      };
      handleChange(await inTurn.createSlab(slab));
    });
  };

  /** „Decke aus Wänden“ at `point`, or over the selected slab its cut-out (#317). */
  const wandAt = async (point: ProjectPoint) => {
    const target = selectedSlab(selection.ids, scene.slabs);
    const area: SlabFromWalls = {
      baseStorey: storeyId,
      // Rounded to millimetres, like a point the drawing aid does not snap.
      point: [roundToMillimetres(point.x), roundToMillimetres(point.y)],
      edge,
      slabId: target?.entityId ?? null,
      parameters: [],
    };
    if (target !== null) {
      handleChange(await backend.createSlabFromWalls(area));
      return;
    }
    await toolPresets.create(async (inTurn, { parameters }) => {
      handleChange(await inTurn.createSlabFromWalls({ ...area, parameters: [...parameters] }));
    });
  };

  const startValues = presets === null ? "Decke" : `Decke: ${startValuesText(presets, units)}`;
  const drawing = useSlabDrawing({
    walls: scene.walls,
    aids,
    active,
    clearTrack,
    startValues,
    handleChange,
    onFinished: (outline) => {
      void createSlabOf(outline);
    },
    onWand: (point) => {
      void wandAt(point);
    },
  });
  const edgeLabel = MAGIC_WAND_EDGES.find(({ value }) => value === edge)?.label ?? "Innenkanten";

  return {
    active,
    preview: drawing.preview,
    hint:
      active && drawing.wand
        ? `${startValues}. Zauberstab: in einen von Wänden umschlossenen Bereich klicken (${edgeLabel}).`
        : drawing.hint,
    live: drawing.live,
    field: drawing.field,
    method: drawing.method,
    infobox: on
      ? [
          ...(drawing.wandShown ? [edgeField(edge, setEdge)] : []),
          // The values of the next slab, from its Werkzeug-Voreinstellungen: a change saves
          // them (no change to the project, no Undo Step). Over a selected slab the tool draws a
          // cut-out, which takes none of them, and the infobox shows the values of that slab.
          ...(presets === null ||
          list.length === 0 ||
          selectedSlab(selection.ids, scene.slabs) !== null
            ? []
            : slabFields(
                {
                  parameters: list,
                  values: presets.map(({ key, value }) => ({ key, value, varied: false })),
                  thickness: presetThickness(presets),
                  top: null,
                  attributes,
                },
                format,
                { parameter: toolPresets.change },
              )),
        ]
      : [],
    presets: toolPresets.presets,
    palette: drawing.palette,
    pointerTool: null,
    onPointer: drawing.onPointer,
    onDoublePick: () => {
      drawing.close();
    },
    escape: drawing.escape,
    cancel: drawing.cancel,
    start: () => {
      if (selectedSlab(selection.ids, scene.slabs) === null) {
        selection.clear();
      }
    },
    takeLength: drawing.takeLength,
  };
}

/**
 * The slab of `slabs` that is the whole selection `ids`, over which the tool draws a cut-out
 * (#307); `null` for no selection, several components or one that is no slab.
 */
function selectedSlab(
  ids: ReadonlySet<string>,
  slabs: readonly SceneSlab[] | null | undefined,
): SceneSlab | null {
  const [id] = ids;
  return ids.size === 1 ? ((slabs ?? []).find((slab) => slab.entityId === id) ?? null) : null;
}

/**
 * The field „Kante“ of the magic wand (#317): which edges of the walls the outline follows,
 * `edge` chosen; a new one goes to `onChoose`, for the session.
 */
function edgeField(edge: WallEdge, onChoose: (edge: WallEdge) => void): InfoboxField {
  return {
    kind: "choice",
    id: "slab-magic-wand-edge",
    label: "Kante",
    value: edge,
    options: MAGIC_WAND_EDGES.map(({ value, label }) => ({ value, label })),
    onChoose: (value) => {
      const chosen = MAGIC_WAND_EDGES.find((option) => option.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/** The thickness of the presets as the infobox shows it; `null` with an Assembly (unknown here). */
function presetThickness(presets: readonly ParameterSetting[]): number | null {
  const value = (key: string) => presets.find((setting) => setting.key === key)?.value;
  const thickness = value("thickness");
  return value("structure") !== "assembly" && typeof thickness === "number" ? thickness : null;
}

/** The start values of the hint, e.g. „Dicke 0.25 m“ or „Aufbau assembly-003“. */
function startValuesText(presets: readonly ParameterSetting[], units: ProjectUnits): string {
  const value = (key: string) => presets.find((setting) => setting.key === key)?.value;
  if (value("structure") === "assembly") {
    return `Aufbau ${String(value("assemblyRef") ?? "–")}`;
  }
  const metres = value("thickness");
  return typeof metres === "number"
    ? `Dicke ${lengthText(metres, units)} ${lengthSymbol(units)}`
    : "Dicke –";
}
