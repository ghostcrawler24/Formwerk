import type {
  CadAttributeEntry,
  CadAttributeKind,
  CadAttributeList,
  ParameterDefinition,
  ParameterValue,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAnswerEffect, useLoad } from "../project/ProjectContext";
import { CAD_ATTRIBUTES } from "../project/questions";
import { useKeptState } from "../project/useKeptState";
import type { AttributePreview, PreviewHatch, PreviewOption } from "../preview";

/**
 * The CAD Attributes of the open project for the previews (#186), loaded with
 * `cadAttributes` while `active` and anew whenever they may have changed;
 * `null` until loaded and while not `active`. With `branch` those of that Model Branch
 * instead (`branchCadAttributes`, #472), as its last commit has them.
 */
export function useCadAttributeLists(
  active: boolean,
  branch?: string,
): readonly CadAttributeList[] | null {
  const backend = useBackend();
  const load = useLoad();
  const [loaded, setLoaded] = useKeptState<readonly CadAttributeList[] | null>(null);
  useAnswerEffect([branch === undefined ? "attributes" : "repository"], (failed) => {
    if (!active) {
      return;
    }
    let current = true;
    const loading =
      branch === undefined ? load(CAD_ATTRIBUTES) : backend.branchCadAttributes(branch);
    void loading.then((attributes) => {
      if (current) {
        setLoaded(attributes.status === "ok" ? attributes.data : null);
        if (attributes.status === "error") {
          failed();
        }
      }
    });
    return () => {
      current = false;
    };
  }, [backend, load, active, branch]);
  return active ? loaded : null;
}

/** The kinds of CAD Attribute whose entries have a preview. */
const PREVIEWED: readonly CadAttributeKind[] = [
  "hatchPattern",
  "buildingMaterial",
  "surface",
  "assembly",
  "lineType",
  "windowType",
  "doorType",
];

/**
 * Whether the field of `parameter` is a choice with preview: a pen, or a reference to a
 * Hatch Pattern, Building Material, Surface, Assembly or Line Type.
 */
export function hasPreviews(parameter: ParameterDefinition): boolean {
  return (
    parameter.kind === "pen" ||
    (parameter.kind === "cadAttribute" &&
      parameter.attributeKind !== null &&
      PREVIEWED.includes(parameter.attributeKind))
  );
}

/**
 * The options of the field of `parameter` (see {@link hasPreviews}) with their previews from
 * `attributes` (none until loaded): the entries the parameter list offers, or for a pen the
 * numbers within its bounds, each named with the description of its pen in the first Pen Set,
 * e.g. „1 Kontur und Schraffur“.
 */
export function previewOptions(
  parameter: ParameterDefinition,
  attributes: readonly CadAttributeList[] | null,
): PreviewOption[] {
  if (parameter.kind === "pen") {
    const first = parameter.min?.value ?? 1;
    const last = parameter.max?.value ?? 255;
    return Array.from({ length: Math.max(last - first + 1, 0) }, (_, index) => {
      const number = first + index;
      const pen = penOf(attributes ?? [], number);
      const description = typeof pen?.description === "string" ? pen.description : "";
      return {
        value: String(number),
        label: description === "" ? String(number) : `${number} ${description}`,
        preview: penPreview(attributes ?? [], number),
      };
    });
  }
  const kind = parameter.attributeKind;
  return parameter.options.map(({ value, label }) => ({
    value,
    label,
    preview: kind === null ? null : attributePreview(attributes ?? [], kind, value),
  }));
}

/**
 * The preview of the entry `id` of `kind` with the values of `attributes`; `null` for a kind
 * without one or an entry the project lacks.
 */
export function attributePreview(
  attributes: readonly CadAttributeList[],
  kind: CadAttributeKind,
  id: string,
): AttributePreview | null {
  const entry = entryOf(attributes, kind, id);
  if (entry === null) {
    return null;
  }
  switch (kind) {
    case "hatchPattern":
      return { kind, hatch: hatchOf(attributes, id, null) };
    case "buildingMaterial":
      return { kind, materialId: id, ...materialOf(attributes, entry) };
    case "surface":
      return {
        kind,
        surfaceId: id,
        color: textOf(entry, "color") ?? "#000000",
        texture: textOf(entry, "texture"),
      };
    case "assembly":
      return {
        kind,
        assemblyId: id,
        layers: rowsOf(entry, "layers").map((layer) => {
          const materialId = textOf(layer, "materialRef");
          const material =
            materialId === null ? null : entryOf(attributes, "buildingMaterial", materialId);
          return {
            materialId,
            thickness: numberOf(layer, "thickness") ?? 0,
            hatch: material === null ? null : materialOf(attributes, material).hatch,
          };
        }),
      };
    case "lineType":
      return {
        kind,
        lineTypeId: id,
        dashes:
          textOf(entry, "kind") === "dashed"
            ? rowsOf(entry, "dashes").map((dash) => ({
                dash: numberOf(dash, "dash") ?? 0,
                gap: numberOf(dash, "gap") ?? 0,
              }))
            : [],
        scale: textOf(entry, "scale") === "model" ? "model" : "paper",
      };
    // Its front with its fields, of a door its leaves (#344).
    case "windowType": {
      const divided = entry.division === true;
      return {
        kind,
        typeId: id,
        columns: divided ? rowsOf(entry, "division.mullions").length + 1 : 1,
        rows: divided ? rowsOf(entry, "division.transoms").length + 1 : 1,
        empty: textOf(entry, "windowKind") === "empty",
      };
    }
    case "doorType":
      return {
        kind,
        typeId: id,
        columns: textOf(entry, "doorKind") === "double" ? 2 : 1,
        rows: 1,
        empty: false,
      };
    default:
      return null;
  }
}

/**
 * The preview of the pen `number` of the first Pen Set of `attributes`, the one the floor
 * plan draws with; `null` if that set lacks it.
 */
export function penPreview(
  attributes: readonly CadAttributeList[],
  number: number,
): AttributePreview | null {
  const pen = penOf(attributes, number);
  return pen === null
    ? null
    : {
        kind: "pen",
        number,
        color: typeof pen.color === "string" ? pen.color : "#000000",
        width: typeof pen.width === "number" ? pen.width : 0,
      };
}

/** Values by key: those of an entry, or the cells of a row of a table. */
type Values = Readonly<Record<string, ParameterValue | null>>;

function entryOf(
  attributes: readonly CadAttributeList[],
  kind: CadAttributeKind,
  id: string,
): Values | null {
  const entry = attributes
    .find((list) => list.kind === kind)
    ?.entries.find((candidate) => candidate.id === id);
  return entry === undefined ? null : valuesOf(entry.values);
}

function valuesOf(values: readonly { key: string; value: ParameterValue | null }[]): Values {
  return Object.fromEntries(values.map(({ key, value }) => [key, value]));
}

/** The pen `number` of the first Pen Set, with its fields by key. */
function penOf(attributes: readonly CadAttributeList[], number: number): Values | null {
  const set = attributes.find((list) => list.kind === "penSet")?.entries[0];
  return set === undefined ? null : (pensOf(set).get(number) ?? null);
}

/**
 * The pens of each Pen Set by their numbers, made once per loaded entry: a choice of a pen asks for
 * all 255, and an editor with several draws them anew with every input (#587).
 */
const pensOfSets = new WeakMap<CadAttributeEntry, ReadonlyMap<unknown, Values>>();

function pensOf(set: CadAttributeEntry): ReadonlyMap<unknown, Values> {
  let pens = pensOfSets.get(set);
  if (pens === undefined) {
    // Of two pens with a number the first counts.
    const rows = rowsOf(valuesOf(set.values), "pens").reverse();
    pens = new Map(rows.map((pen) => [pen.number, pen]));
    pensOfSets.set(set, pens);
  }
  return pens;
}

/**
 * The cut hatch and Surface colour of the Building Material `material`: its Hatch Pattern
 * with the material's own pens, as the plan draws its cut.
 */
function materialOf(
  attributes: readonly CadAttributeList[],
  material: Values,
): { hatch: PreviewHatch | null; surfaceColor: string | null } {
  const hatchId = textOf(material, "cutHatchRef");
  const surfaceId = textOf(material, "surfaceRef");
  const surface = surfaceId === null ? null : entryOf(attributes, "surface", surfaceId);
  return {
    hatch:
      hatchId === null || entryOf(attributes, "hatchPattern", hatchId) === null
        ? null
        : hatchOf(attributes, hatchId, {
            foreground: numberOf(material, "cutForegroundPen"),
            background: numberOf(material, "cutBackgroundPen"),
          }),
    surfaceColor: surface === null ? null : textOf(surface, "color"),
  };
}

/**
 * The fill of the Hatch Pattern `id`, in the colours of its own pens or of `pens` (those of
 * a Building Material); a missing background pen is transparent.
 */
function hatchOf(
  attributes: readonly CadAttributeList[],
  id: string,
  pens: { foreground: number | null; background: number | null } | null,
): PreviewHatch {
  const pattern = entryOf(attributes, "hatchPattern", id) ?? {};
  const colorOf = (number: number | null) => {
    const pen = number === null ? null : penOf(attributes, number);
    return typeof pen?.color === "string" ? pen.color : null;
  };
  const solid = textOf(pattern, "kind") !== "lines";
  const { foreground, background } = pens ?? {
    foreground: numberOf(pattern, "foregroundPen"),
    background: numberOf(pattern, "backgroundPen"),
  };
  return {
    hatchPatternId: id,
    kind: solid ? "solid" : "lines",
    lines: solid
      ? []
      : rowsOf(pattern, "lines").map((line) => ({
          angle: numberOf(line, "angle") ?? 0,
          spacing: numberOf(line, "spacing") ?? 0,
          offset: numberOf(line, "offset") ?? 0,
        })),
    scale: textOf(pattern, "scale") === "model" ? "model" : "paper",
    foreground: colorOf(foreground),
    background: colorOf(background),
    opacity: numberOf(pattern, "opacity") ?? 100,
  };
}

function textOf(values: Values, key: string): string | null {
  const value = values[key];
  return typeof value === "string" ? value : null;
}

function numberOf(values: Values, key: string): number | null {
  const value = values[key];
  return typeof value === "number" ? value : null;
}

/** The rows of the table `key`, each with its cells by key. */
function rowsOf(values: Values, key: string): Values[] {
  const rows = values[key];
  return Array.isArray(rows) ? rows.map((row) => valuesOf(row)) : [];
}
