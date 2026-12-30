import { useMemo, useState } from "react";

import type {
  BackendClient,
  CadAttributeList,
  ChangeResult,
  ErrorMessage,
  OpeningAnchor,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  ProjectUnits,
  Result,
  SceneOpening,
  SceneWall,
} from "../backend/BackendClient";
import { useMeshStore } from "../backend/BackendContext";
import type { ActionIcon, InfoboxField, LengthFormat } from "../layout/contract";
import {
  alongAndAcross,
  facesAcrossAxis,
  pointBeside,
  roundCoordinate,
  wallLength,
} from "../plan/WallPlan";
import type { PreviewShape, ViewportPointer } from "../viewport";
import { useCadAttributeLists } from "./AttributePreviews";
import { roundToMillimetres } from "./Millimetres";
import { referenceAboveFloor } from "./OpeningHeight";
import {
  centreForDistance,
  distanceShown,
  FROM_WALL_START,
  sameHeight,
  snapOpening,
  type OpeningEdges,
  type OpeningReference,
  type OpeningSnapFound,
} from "./OpeningSnap";
import { valueOf } from "./ParameterForm";
import { EMPTY_TEXTS, type PointerField, type TrackerField } from "./PointerField";
import { readOnlyField } from "./ReadOnlyField";
import { useSessionSetting, type SessionSetting } from "./SessionSettings";
import { useToolPresets, type LoadedPresets, type ToolPresetsState } from "./ToolPresets";
import type { ToolContext } from "./ToolRegistry";
import { wallUnder } from "./Track";
import { lengthSymbol, lengthText, parseLength, useUnits } from "./Units";
import { infoboxLengthFormat } from "./WallInfobox";
import { windowFields } from "./WindowInfobox";

/**
 * What the tool *Fenster* (`WindowTool.ts`, #331) and the tool *Tür* (`DoorTool.ts`, #335)
 * share (#302, #556): the values of the next opening from the Werkzeug-Voreinstellungen and
 * their fields in the Infobox, its place in a wall with the snaps, the neighbours, the
 * distance in the tracker and the preview, the field „Ankerpunkt“ and the marker of a snap.
 */

/**
 * Where the opening would go: its wall and the distance of its anchor point along it, and, if
 * the centre snapped (#340), the snap and what the tracker measures from (the neighbour whose
 * gap it shows; otherwise the start of the wall).
 */
export interface OpeningPlace {
  readonly wall: SceneWall;
  readonly distance: number;
  readonly snap?: OpeningSnapFound;
  readonly reference?: OpeningReference;
}

/** What a tool says of the opening it sets. */
export interface OpeningToolDescription {
  /** The tool, also the kind of its component, as `toolPresets` names it. */
  readonly tool: "window" | "door";
  /** The kind of CAD Attribute of its types. */
  readonly typeKind: "windowType" | "doorType";
  /** Its name, e.g. „Fenster“. */
  readonly label: string;
  /** Its component within a sentence, e.g. „das Fenster“. */
  readonly subject: string;
  /** The tooltip of its menu entry, e.g. „Startwerte neuer Fenster“. */
  readonly title: string;
  /** What it tells over no wall. */
  readonly onlyInAWall: string;
  readonly anchor: SessionSetting<OpeningAnchor>;
  /** The key of the height of its bottom edge. */
  readonly bottomKey: "sillHeight" | "thresholdHeight";
  /**
   * The kernel's standard values (metres) of what the presets give no number for: `width`,
   * `height` and `bottomKey` while they are not loaded, else a field they have none of.
   */
  readonly standard: Readonly<Record<string, number>>;
  /**
   * The keys of the presets the clicks of the tool decide, so that the Infobox has no field
   * for them: a value there would change nothing.
   */
  readonly byClick: readonly string[];
}

/** The next opening of the tool, as {@link useOpeningTool} gives it. */
export interface OpeningToolState {
  readonly units: ProjectUnits;
  readonly format: LengthFormat;
  readonly toolPresets: ToolPresetsState;
  /**
   * Creates the next opening with `send`, whose answer goes to `handleChange` (see
   * `ToolPresetsState.create`). It gets the parameters „Anlegen“ sends: the presets, with the
   * values of the type in their place, which it loads first. The kernel takes these from the
   * type anyway, but it decides by those sent which side of the click applies (a sliding door
   * has no hinge, `create_door`).
   */
  readonly create: (
    send: (
      backend: BackendClient,
      parameters: ParameterSetting[],
    ) => Promise<Result<ChangeResult, ErrorMessage>>,
  ) => Promise<void>;
  readonly anchor: OpeningAnchor;
  readonly width: number;
  /** The value `key` the next opening gets, from its type before the presets. */
  readonly value: (key: string) => ParameterValue | null;
  /** The same as a number, else the standard value of the description, else 0. */
  readonly length: (key: string) => number;
  /** The start values of the hint, e.g. „Fenster 1.00 × 1.25 m“; its name until loaded. */
  readonly startValues: string;
  /** The field „Ankerpunkt“. */
  readonly anchorField: InfoboxField;
  /**
   * The fields of the Infobox for the next opening, those of a selected one but what the tool
   * decides itself: a new value is saved into the presets, no change to the project and no Undo
   * Step. What its type gives is read only, with a note naming the type. None until loaded.
   */
  readonly fields: readonly InfoboxField[];
  /** The place of the first click, which waits for the second; `null` before it. */
  readonly placed: OpeningPlace | null;
  /** The centre along its wall of the opening at `place`. */
  readonly centreOf: (place: OpeningPlace) => number;
  /**
   * Takes a move or the first click of `pointer`: the place under it, set by the click unless it
   * overlaps an opening. The place; `null` beside every wall.
   */
  readonly onPointer: (pointer: ViewportPointer) => OpeningPlace | null;
  /** Takes back the place of the first click; whether there was one. */
  readonly release: () => boolean;
  /** The opening under the pointer or placed, with the marker of its snap. */
  readonly preview: readonly PreviewShape[];
  /** The hint before the first click. */
  readonly hint: string;
  /** The Live-Anzeige: the distance. */
  readonly live: string | null;
  /** The tracker before the first click. */
  readonly field: PointerField | null;
}

/**
 * The next opening of the tool `description` with the Werkzeug-Voreinstellungen of its kind,
 * called by the `use` of that tool. „Anlegen“ takes the values of a type of the presets from the
 * type (ADR 0015), so the fields, the preview, the check for overlaps, the hint and the snaps go
 * by them too; its position, size and height stay those of the presets.
 */
export function useOpeningTool(
  description: OpeningToolDescription,
  context: ToolContext,
): OpeningToolState {
  const { tool, label, subject, title, onlyInAWall, bottomKey, standard, byClick } = description;
  const { scene, on, elevation, handleChange } = context;
  const meshStore = useMeshStore();
  const units = useUnits();
  const format = useMemo(() => infoboxLengthFormat(units), [units]);
  const [anchor, setAnchor] = useSessionSetting(description.anchor);
  const toolPresets = useToolPresets({ tool, label, title, context });
  // The types with their values, and the previews of the fields.
  const attributes = useCadAttributeLists(on, scene);
  const { loaded } = toolPresets;
  const next = useMemo(
    () => (loaded === null ? null : nextOpening(description, loaded, attributes)),
    [description, loaded, attributes],
  );
  // The place under the pointer, and the place of the first click, which waits for the second.
  const [over, setOver] = useState<OpeningPlace | null>(null);
  const [placed, setPlaced] = useState<OpeningPlace | null>(null);
  const [typed, setTyped] = useState("");

  const value = (key: string) => valueOf(next?.values ?? [], key)?.value ?? null;
  const length = (key: string) => {
    const found = value(key);
    return typeof found === "number" ? found : (standard[key] ?? 0);
  };
  const width = length("width");
  const height = length("height");
  // Its edges measured from the reference of its height, as its values name them.
  const atTop = value(HEIGHT_ANCHOR) === "top";
  const bottom = atTop ? roundCoordinate(length(HEAD_HEIGHT) - height) : length(bottomKey);
  const top = roundCoordinate(bottom + height);

  /** The centre of the opening whose anchor point lies `distance` along its wall. */
  const centreAt = (distance: number) =>
    anchor === "left" ? distance + width / 2 : anchor === "right" ? distance - width / 2 : distance;
  const centreOf = (place: OpeningPlace) => centreAt(place.distance);
  /** The anchor point of an opening whose centre lies at `centre`. */
  const distanceOf = (centre: number) =>
    anchor === "left" ? centre - width / 2 : anchor === "right" ? centre + width / 2 : centre;
  /**
   * The edges above the floor of `wall` with the centre at `centre`; `null` where the scene does
   * not tell the reference of the height there.
   */
  const edgesAt = (wall: SceneWall, centre: number): OpeningEdges | null => {
    const above = referenceAboveFloor(
      value(HEIGHT_REFERENCE),
      wall,
      centre,
      scene,
      elevation,
      (meshKey) => meshStore.geometry(meshKey),
    );
    return above === null
      ? null
      : { bottom: roundCoordinate(bottom + above), top: roundCoordinate(top + above) };
  };
  /** The other openings of `wall`. */
  const neighboursOf = (wall: SceneWall) =>
    (scene.openings ?? []).filter((opening) => opening.hostId === wall.entityId);
  /**
   * The opening of the wall the one at `place` would overlap; `null` for none, and where its
   * edges are not known: then the kernel decides on „Anlegen“.
   */
  const overlapped = (place: OpeningPlace): SceneOpening | null => {
    const centre = centreOf(place);
    const edges = edgesAt(place.wall, centre);
    if (edges === null) {
      return null;
    }
    return (
      neighboursOf(place.wall).find(
        (opening) =>
          centre - width / 2 < opening.centerDistance + opening.width / 2 - 1e-9 &&
          opening.centerDistance - opening.width / 2 < centre + width / 2 - 1e-9 &&
          sameHeight(edges, opening),
      ) ?? null
    );
  };

  /** The place at `pointer` over a wall of the scene; `null` beside every wall. */
  const placeAt = (pointer: ViewportPointer): OpeningPlace | null => {
    const wallId = wallUnder(pointer.point, 0, scene.walls, true);
    const wall = scene.walls.find((candidate) => candidate.entityId === wallId);
    if (wall === undefined) {
      return null;
    }
    const { along } = alongAndAcross(wall, pointer.point);
    const snapped = snapOpening({
      centre: centreAt(roundToMillimetres(along)),
      width,
      edgesAt: (centre) => edgesAt(wall, centre),
      wallLength: wallLength(wall),
      neighbours: neighboursOf(wall),
    });
    return {
      wall,
      distance: roundToMillimetres(distanceOf(snapped.centre)),
      ...(snapped.snap === null ? {} : { snap: snapped.snap }),
      reference: snapped.reference,
    };
  };

  /** The first click, or Enter in the tracker: the place, unless it overlaps an opening. */
  const place = (at: OpeningPlace) => {
    if (overlapped(at) === null) {
      setPlaced(at);
      setTyped("");
    }
  };

  /** The distance the tracker shows at `at`: from its reference, from the start of the wall. */
  const shownDistance = (at: OpeningPlace) =>
    distanceShown(
      centreOf(at),
      width,
      anchor,
      at.reference ?? FROM_WALL_START,
      neighboursOf(at.wall),
    ) ?? at.distance;

  const shown = placed ?? over;
  const blocking = shown === null || placed !== null ? null : overlapped(shown);
  const startValues =
    next === null
      ? label
      : `${label} ${lengthText(width, units)} × ${lengthText(height, units)} ${lengthSymbol(units)}`;

  const field: PointerField | null =
    placed === null && over !== null
      ? {
          fields: ["length"] satisfies TrackerField[],
          texts: { ...EMPTY_TEXTS, length: typed },
          live: { ...EMPTY_TEXTS, length: lengthText(shownDistance(over), units) },
          focus: "length",
          invalid: new Set(),
          onChange: (_, text) => setTyped(text),
          onTab: () => {},
          onEnter: () => {
            const parsed = parseLength(typed, units);
            const centre =
              parsed === null
                ? null
                : centreForDistance(
                    parsed,
                    width,
                    anchor,
                    over.reference ?? FROM_WALL_START,
                    neighboursOf(over.wall),
                  );
            if (centre !== null) {
              place({ wall: over.wall, distance: roundToMillimetres(distanceOf(centre)) });
            }
          },
          onEscape: () => setTyped(""),
          readOnly: typed === "",
        }
      : null;

  /**
   * Saves `chosen` as the parameter `key` of the presets. With another anchor of the height the
   * edge it fixes goes along, so that the next opening stays at its height, as the kernel keeps
   * a placed one (`keep_fixed_edge`).
   */
  const change = (key: string, chosen: ParameterValue | null) =>
    toolPresets.changeAll([
      { key, value: chosen },
      ...(key === HEIGHT_ANCHOR
        ? [chosen === "top" ? { key: HEAD_HEIGHT, value: top } : { key: bottomKey, value: bottom }]
        : []),
    ]);

  return {
    units,
    format,
    toolPresets,
    create: (send) =>
      toolPresets.create(async (backend, presets) => {
        // Asked for in its turn: those of the render may not be loaded yet, or be of the state
        // before the last change.
        const types =
          typeof valueOf(presets.parameters, "typeRef")?.value === "string"
            ? await backend.cadAttributes()
            : null;
        const { values } = nextOpening(
          description,
          presets,
          types?.status === "ok" ? types.data : null,
        );
        handleChange(await send(backend, [...values]));
      }),
    anchor,
    width,
    value,
    length,
    startValues,
    anchorField: anchorField(`${tool}-anchor`, anchor, setAnchor),
    fields:
      !on || loaded === null || next === null
        ? []
        : nextOpeningFields(loaded.list, next, byClick, format, change, attributes),
    placed,
    centreOf,
    onPointer: (pointer) => {
      const at = placeAt(pointer);
      setOver(at);
      if (pointer.kind === "click" && at !== null) {
        place(at);
      }
      return at;
    },
    release: () => {
      setPlaced(null);
      return placed !== null;
    },
    preview:
      shown === null
        ? []
        : [
            ...openingPreview(shown.wall, centreOf(shown), width),
            ...(shown.snap === undefined || placed !== null
              ? []
              : [snapMarker(shown.wall, shown.snap)]),
          ],
    hint:
      blocking !== null
        ? `Hier nicht: ${subject} würde die Öffnung ${blocking.entityId} überschneiden.`
        : over !== null
          ? `${startValues}: in die Wand klicken.`
          : onlyInAWall,
    live:
      shown === null
        ? null
        : `Abstand ${lengthText(shownDistance(shown), units)} ${lengthSymbol(units)}`,
    field,
  };
}

/** The key of what the height of the opening is measured from, e.g. `slabTop`. */
const HEIGHT_REFERENCE = "heightReference";

/** The key of the anchor of the height: which edge of the opening its value fixes. */
const HEIGHT_ANCHOR = "heightAnchor";

/** The key of the height of the top edge, which applies with the anchor at the top. */
const HEAD_HEIGHT = "headHeight";

/** What the next opening gets, see {@link nextOpening}. */
interface NextOpening {
  readonly values: readonly ParameterSetting[];
  /** Its type: how the note names it, and the keys of the values it gives; `null` without one. */
  readonly type: { readonly label: string; readonly keys: ReadonlySet<string> } | null;
  /** Whether it names a type whose values are not loaded yet. */
  readonly loading: boolean;
}

/**
 * The values „Anlegen“ gives the next opening of the tool described, like the kernel
 * (`create_opening`, ADR 0015): with a type in the presets those of the type, which `attributes`
 * has with its standard values, whatever the presets hold besides; the rest from the presets, as
 * all of them with a type the project lacks. A length that applies only with another field,
 * which the presets therefore may have no value for, has its value of `standard`; the head
 * height without one follows from the standard bottom edge and the height.
 */
function nextOpening(
  { typeKind, bottomKey, standard }: OpeningToolDescription,
  { parameters, list }: LoadedPresets,
  attributes: readonly CadAttributeList[] | null,
): NextOpening {
  const typeRef = valueOf(parameters, "typeRef")?.value;
  const entry =
    typeof typeRef !== "string"
      ? undefined
      : attributes
          ?.find(({ kind }) => kind === typeKind)
          ?.entries.find(({ id }) => id === typeRef);
  const ofType = entry?.values ?? [];
  const height = valueOf(parameters, "height")?.value;
  const values = parameters.map(({ key, value: preset }): ParameterSetting => {
    const typeValue = valueOf(ofType, key);
    const value = typeValue === undefined ? preset : typeValue.value;
    if (value !== null) {
      return { key, value };
    }
    return key === HEAD_HEIGHT && typeof height === "number"
      ? { key, value: roundCoordinate(standard[bottomKey] + height) }
      : { key, value: standard[key] ?? null };
  });
  const options = valueOf(list, "typeRef")?.options ?? [];
  return {
    values,
    type:
      entry === undefined
        ? null
        : {
            label: options.find(({ value }) => value === entry.id)?.label ?? entry.name,
            keys: new Set(entry.values.map(({ key }) => key)),
          },
    loading: typeof typeRef === "string" && attributes === null,
  };
}

/**
 * The fields of the Infobox for the next opening `next` with the parameter list `list`: those of
 * a selected one ({@link windowFields}) but those `byClick` and those of a corner window, which
 * the method „Eckfenster“ has for itself. A new value goes to `change`; what the type gives is
 * read only. None while the values of the type are not loaded.
 */
function nextOpeningFields(
  list: readonly ParameterDefinition[],
  { values, type, loading }: NextOpening,
  byClick: readonly string[],
  format: LengthFormat,
  change: (key: string, value: ParameterValue | null) => Promise<void>,
  attributes: readonly CadAttributeList[] | null,
): InfoboxField[] {
  if (loading) {
    return [];
  }
  const shown = values.map(({ key, value }) => ({ key, value, varied: false }));
  return list
    .filter(({ key, group }) => group !== "corner" && !byClick.includes(key))
    // What the kernel computes is in the list, but not in the presets.
    .filter(({ key }) => valueOf(values, key) !== undefined)
    .flatMap((parameter) => {
      const fields = windowFields([parameter], shown, format, change, attributes);
      return type !== null && type.keys.has(parameter.key)
        ? fields.map((field) => readOnlyField(field, `Wert aus dem Typ ${type.label}`))
        : fields;
    });
}

/**
 * The opening `width` wide with its centre `centre` along `wall`, in plan: the rectangle of its
 * chord across the wall, from its right face to its left one.
 */
export function openingPreview(wall: SceneWall, centre: number, width: number): PreviewShape[] {
  const [right, left] = facesAcrossAxis(wall);
  const length = wallLength(wall);
  const from = Math.max(0, centre - width / 2);
  const to = Math.min(length, centre + width / 2);
  const point = (along: number, across: number) => {
    const [x, y] = pointBeside(wall, along, across);
    return { x, y };
  };
  return [
    {
      kind: "polygon",
      points: [point(from, right), point(to, right), point(to, left), point(from, left)],
    },
  ];
}

/** The anchor points of the field „Ankerpunkt“, in its order, each a symbol button. */
const OPENING_ANCHORS: readonly {
  readonly value: OpeningAnchor;
  readonly label: string;
  readonly icon: ActionIcon;
}[] = [
  { value: "left", label: "Linke Kante", icon: "anchor-left" },
  { value: "center", label: "Mitte", icon: "anchor-center" },
  { value: "right", label: "Rechte Kante", icon: "anchor-right" },
];

/**
 * The field „Ankerpunkt“ `id` of the tool of a window or door: symbol buttons for the left
 * edge, the centre and the right edge, `anchor` chosen; a new one goes to `onChoose`, for the
 * session.
 */
function anchorField(
  id: string,
  anchor: OpeningAnchor,
  onChoose: (anchor: OpeningAnchor) => void,
): InfoboxField {
  return {
    kind: "choice",
    id,
    label: "Ankerpunkt",
    value: anchor,
    options: OPENING_ANCHORS.map(({ value, label, icon }) => ({ value, label, icon })),
    onChoose: (value) => {
      const chosen = OPENING_ANCHORS.find((option) => option.value === value);
      if (chosen !== undefined) {
        onChoose(chosen.value);
      }
    },
  };
}

/** The marker of `snap` at its place along `wall`, on the axis. */
function snapMarker(wall: SceneWall, snap: OpeningSnapFound): PreviewShape {
  const [x, y] = pointBeside(wall, snap.along, 0);
  return { kind: "snapMarker", snap: snap.kind, point: { x, y }, text: snap.text };
}
