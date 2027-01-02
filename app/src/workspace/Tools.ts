import { useEffect, useMemo, useRef, useState } from "react";

import type {
  ProjectState,
  ProjectStorey,
  SceneMesh,
  SceneOutline,
  SceneOpening,
  SceneSlab,
  SceneStair,
  SceneWall,
} from "../backend/BackendClient";
import { useBackendActivity, useLockReason, useMeshStore } from "../backend/BackendContext";
import { useAction, useInfobox, useLayoutContract } from "../layout/contract";
import { useShortcuts, type Shortcuts } from "../shortcuts/useShortcuts";
import type {
  PreviewShape,
  ProjectPoint,
  ViewportDrag,
  ViewportHotspot,
  ViewportPointer,
} from "../viewport";
import { refused, type ChangeHandler } from "./Changes";
import type { ContextMenuItem } from "./ContextMenu";
import { useClipboardActions } from "./Clipboard";
import { useCommentDialog } from "./CommentDialog";
import { useDetailComponents, useNestableComponents, useUndrawnIds } from "./ComponentListSource";
import { useOpenIssueDialog } from "./IssueDialog";
import { useContextPick, type ViewAppearance } from "./ContextPick";
import { drawingAid, snapRadiusAt, snapsToPoints } from "./DrawingAid";
import { useEditActions } from "./EditActions";
import { type EyedropperAction, useEyedropper } from "./Eyedropper";
import { useHostPick } from "./HostPick";
import type { InputAids } from "./InputAids";
import { useLayerEntries } from "./LayerEntries";
import { markedOf, touchedBy, useMarquee, useMarqueeSubjects } from "./Marquee";
import { usePartInfobox } from "./PartInfobox";
import type { PetPaletteEntry } from "./PetPalette";
import { useObjectSettingsDialog, useToolPresetsDialog } from "./ObjectSettingsDialog";
import { REFERENCE_SIDE_ACTION } from "./ReferenceSide";
import { useSelectSame } from "./SelectSame";
import {
  SELECTION_METHOD,
  componentIds,
  useSelection,
  type SelectableScene,
  type Selection,
} from "./Selection";
import { useSelectionOfHosts } from "./SelectedDetails";
import { useSessionSetting } from "./SessionSettings";
import {
  DEFAULT_TOOL,
  TOOLS,
  type SegmentChoice,
  type ToolDescription,
  type ToolId,
  type ToolInstance,
} from "./ToolRegistry";
import { methodField } from "./ToolMethod";
import type { PointerField } from "./PointerField";
import {
  EMPTY_TRACK,
  keptAt,
  trackElapsed,
  trackLeft,
  trackMoved,
  wallUnder,
  type TrackState,
} from "./Track";
import { useUserOriginAction } from "./UserOriginAction";
import { useWallInfobox } from "./WallInfobox";
import { useSlabInfobox } from "./SlabInfobox";
import { useStairInfobox } from "./StairInfobox";
import { useWindowInfobox } from "./WindowInfobox";

export type { SegmentChoice } from "./ToolRegistry";

/** The tools of the Tool Registry, each with what it may say of itself. */
const REGISTRY: readonly ToolDescription[] = TOOLS;

/** The place of the tool `id` in {@link TOOLS}. */
function indexOf(id: ToolId): number {
  return REGISTRY.findIndex((description) => description.id === id);
}

/** What the tools give the view: what to show besides the scene, and where the pointer goes. */
export interface Tools {
  /** The IDs to show highlighted: the selection, and the walls „Messen“ measures. */
  readonly highlighted: ReadonlySet<string>;
  /** The selection, e.g. for the panel *Suchen & Auswählen* (see `SelectionTarget.ts`). */
  readonly selection: Selection;
  /**
   * Those of `entityIds` that touch the Markierungsbereich, all without one: what Strg+A,
   * *Suchen & Auswählen* and „Alle gleichen auswählen“ may select.
   */
  readonly within: (entityIds: readonly string[]) => readonly string[];
  /**
   * The preview of the tool that is on: the axis of the wall being drawn, the segments and
   * the grey area of „Messen“, the area being drawn with „Markierungsbereich“, or with „Auswahl“
   * the rectangle being dragged, the line and outlines of a move, the walls with the new
   * end of a corner move or the two halves of a wall being split.
   */
  readonly preview: readonly PreviewShape[];
  /**
   * The kept points of the track, shown with every tool and Edit Action until Escape or the
   * end of the tool clears them (#573).
   */
  readonly keptPoints: readonly ProjectPoint[];
  /**
   * The Eingabefeld am Zeiger of the wall being drawn, of a move or of a corner move, if open
   * (see `useWallTool`, `MoveAction.ts`, `CornerAction.ts`), or the tracker of
   * „Messen“ while it measures (see `useMeasureTool`).
   */
  readonly pointerField: PointerField | null;
  /**
   * The entries of the Pet Palette while it is open, beside the click on a hotspot of the
   * selection that opened it; `null` while it is closed.
   */
  readonly petPalette: readonly PetPaletteEntry[] | null;
  /**
   * The palette „Segment“ while a Polywand is being drawn, from its first point on (#202):
   * the Segmentart of the next piece and how to choose another; `null` otherwise.
   */
  readonly segmentPalette: SegmentChoice | null;
  /**
   * The Pipette or Spritze a click would use now, which the pointer shows (#199); `null`
   * if none.
   */
  readonly pointerTool: EyedropperAction | null;
  /** Hands the tools the pointer of the viewport, in project coordinates. */
  readonly onPointer: (pointer: ViewportPointer) => void;
  /**
   * Hands the tools the ID of a clicked component, `null` beside every one, the click and
   * the hotspots under the pointer.
   */
  readonly onPick: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => void;
  /** Hands the tools the IDs of the components under the pointer, on each change. */
  readonly onHover: (entityIds: readonly string[]) => void;
  /** The pointer left the viewport: the track rests on no point any longer (#451). */
  readonly onLeave: () => void;
  /** Hands the tools a drag of the viewport. */
  readonly onDrag: (drag: ViewportDrag) => void;
  /** Hands the tools the ID of a double-clicked component, `null` beside every one. */
  readonly onDoublePick: (entityId: string | null) => void;
  /**
   * Hands the tools a right click, like {@link onPick}. Whether the context menu opens,
   * with {@link contextMenu} for the selection.
   */
  readonly onContextPick: (
    entityId: string | null,
    pointer: ViewportPointer,
    hotspots: readonly ViewportHotspot[],
  ) => boolean;
  /**
   * The entries of the context menu: „Löschen“, „Bezugsseite“, „Schnittpunkt“,
   * „Eigenschaften“, „Darstellung in dieser View…“, „Alle gleichen auswählen“ and the Layer entries (see
   * {@link useContextPick}).
   */
  readonly contextMenu: readonly ContextMenuItem[];
}

/**
 * The tools of the floor plan of the Storey `storeyId`, which shows `scene`: the tool model
 * and the selection, outside the viewport, so that another view (the 3D view of M3) can
 * take them over. The tools are those of the Tool Registry ({@link TOOLS}); exactly one is
 * on, {@link DEFAULT_TOOL} („Auswahl“) at the start. This hook holds which one, calls the
 * `use` of every tool in the order of the list on every render, and hands the pointer, the
 * clicks, the double clicks, the drags and Escape to the instance of the tool on; preview,
 * hint, Live-Anzeige, Eingabefeld am Zeiger, palette, infobox and pointer are those of that
 * instance. It never asks which tool is on by name. The answers of the backend to their
 * changes go to `handleChange`.
 *
 * While the calling component is mounted, the tools offer themselves as their actions (once
 * more on one goes back to „Auswahl“, a double click opens its Werkzeug-Voreinstellungen if it
 * has some) and listen to their keys (see {@link useShortcuts}), e.g. Q „Auswahl“, W „Wand“,
 * M „Messen“. The key of a tool that lies over the tool on (see
 * {@link ToolDescription.liesOver}) lays it over that one instead, e.g. M with „Wand“ on
 * (#164): Escape, its key and action and those of the tool beneath go back to it. Choosing a
 * tool, „Auswahl“ included, cancels a begun Edit Action and „Benutzerursprung setzen“; another
 * tool drops what the one on has begun, and starts itself (see {@link ToolInstance.start}).
 *
 * The Edit Actions of the selection, sub-tools of „Auswahl“, come from their list (see
 * `EditActions.ts`, {@link useEditActions}) and start only under a tool that edits the
 * selection ({@link ToolDescription.editsSelection}): from a click on a hotspot of the
 * selection the first there, e.g. „Verschieben“ on the body, „Ecke verschieben“ at an end
 * point of a wall's axis, „Wand teilen“ on its reference line, with the Pet Palette of all
 * there beside that click (see {@link Tools.petPalette}); from their keys, e.g. Strg+E
 * „Drehen“, Strg+M „Spiegeln“, Strg+U „Multiplizieren“, with a selection; and from the context
 * menu, e.g. „Löschen“, „Bezugsseite“, „Schnittpunkt“. Escape, Rückgängig and choosing a tool
 * cancel the one on. Strg while moving, rotating or mirroring makes a copy instead, Strg+Alt
 * one per click until Escape („Kopie mit Strg“, see `Copying.ts`); the copies are selected
 * afterwards. Entf and Backspace delete the selection (see `Deletion.ts`); the answers of
 * the actions done at once go to `handleChange` as well.
 *
 * The action „Benutzerursprung setzen“ makes the next click, with every snap, the user
 * origin (Benutzerursprung), which goes to `onUserOriginChange` (see
 * {@link useUserOriginAction}); until then the clicks set nothing else, and Escape, before
 * every other step, cancels it, like choosing a tool. „Benutzerursprung zurücksetzen“ hands
 * on `null`, the project zero point. Neither goes to the backend nor into the history.
 *
 * The tools hold the track (Spur) of the temporary guide lines for their tab (see
 * `Track.ts`): resting 500 ms on a snap point keeps it (at most two), going over a straight
 * wall marks it; the drawing aid of every tool gets them with `aids` and snaps onto their
 * track lines. Escape clears the kept points first (after cancelling „Benutzerursprung
 * setzen“; ending „Messen“ clears them with it), and so do the end of a tool (a change to the
 * project, a measurement of walls) and choosing a tool; a new tab starts without them. With
 * Alt or „Fang“ off nothing is kept.
 *
 * Escape takes back one step, the first in its order that does something: „Benutzerursprung
 * setzen“; a tool laid over another, back to that one; the steps of the tool on (see
 * {@link ToolInstance.escape}); then that tool back to „Auswahl“. Each new value of
 * `cancelInputSignal` (with each Rückgängig and Wiederholen) drops what every tool has begun
 * and a begun Edit Action, so none goes on on another state. A right click cancels at once
 * all of that and then does nothing else; otherwise, with a tool that edits the selection on
 * a component, it opens the context menu (see {@link useContextPick}).
 *
 * The infobox shows the field „Methode“ of the tool on (see {@link ToolInstance.method}), its
 * other fields, e.g. the values of the next wall, and those of a tool laid over it; then, with
 * exactly one component selected, its values, e.g. thickness, height and Reference Side of a
 * wall (see {@link useWallInfobox}, not with „Wand“ on, which shows the next wall instead), and a
 * change there cancels a begun Edit Action first. Strg+T opens the settings of the selection, without one the
 * Werkzeug-Voreinstellungen of the tool on, if it has some; with „Auswahl“ on there is nothing
 * to open, as in 3D.
 *
 * Strg+A switches to „Auswahl“ and selects every component of the Storey, only those that
 * touch the Markierungsbereich of the floor plan if there is one (see `useMarquee`); so do
 * *Suchen & Auswählen* and „Alle gleichen auswählen“ (see {@link Tools.within}). The same rule
 * limits „Verschieben“, „Kopieren“ and „Ausschneiden“ (see {@link useMarqueeSubjects}).
 */
export function useTools({
  storeyId,
  savedViewId = null,
  scene,
  cancelInputSignal,
  aids,
  onUserOriginChange,
  handleChange,
  storeys,
  onChanged,
  appearance,
}: {
  storeyId: string;
  /** The Saved View whose floor plan it is (#599); left out for that of a Storey. */
  savedViewId?: string | null;
  scene: SelectableScene & {
    readonly meshes: readonly SceneMesh[];
    readonly outlines: readonly SceneOutline[];
    readonly walls: readonly SceneWall[];
    /** The slabs of the view (#303); none where the scene has none. */
    readonly slabs?: readonly SceneSlab[] | null;
    /** The windows and doors of the view (#331); none where the scene has none. */
    readonly openings?: readonly SceneOpening[] | null;
    /** The stairs of the view (#609); none where the scene has none. */
    readonly stairs?: readonly SceneStair[] | null;
  };
  cancelInputSignal: number;
  /**
   * The state of the input aids (Eingabehilfen), handed on unchanged to the wall tool,
   * „Messen“ and the Edit Actions of „Auswahl“.
   */
  aids: InputAids;
  /** Takes a new user origin (Benutzerursprung), `null` for the project zero point. */
  onUserOriginChange: (userOrigin: ProjectPoint | null) => void;
  handleChange: ChangeHandler;
  /** „Darstellung in dieser View…“ of the context menu (#592). */
  appearance: ViewAppearance;
  /** The Storeys of the project, for the popup „Auf Geschoss“ and the elevation of this one. */
  storeys: readonly ProjectStorey[];
  /**
   * Takes the project state of the dialogs the tools open, e.g. the settings dialog, which
   * show the messages of the core themselves.
   */
  onChanged: (state: ProjectState) => void;
}): Tools {
  const contract = useLayoutContract();
  const activity = useBackendActivity();
  const meshStore = useMeshStore();
  // Why nothing of the project can be changed now, while a long action runs (#502).
  const locked = useLockReason();
  // The tool on, and the one laid over it, e.g. „Messen“ over „Wand“ (#164).
  const [tool, setTool] = useState<ToolId>(DEFAULT_TOOL);
  const [over, setOver] = useState<ToolId | null>(null);
  const shownId = over ?? tool;
  // Whether the tool that would take the clicks draws, and so takes none now.
  const draws = REGISTRY[indexOf(shownId)].draws !== undefined;
  const shownLocked = locked !== null && draws;
  const editable = REGISTRY[indexOf(tool)].editsSelection === true;
  const [selectionMethod] = useSessionSetting(SELECTION_METHOD);
  // What the project has on the Storey without a drawing, e.g. a Freiform (#554).
  const undrawn = useUndrawnIds(storeyId, savedViewId);
  const nestable = useNestableComponents();
  const details = useDetailComponents();
  // While on, the clicks name the host of „In Block aufnehmen“ (#642) and reach no tool.
  const hostPick = useHostPick();
  const selection = useSelection(scene, selectionMethod, undrawn);
  const [marquee] = useMarquee(storeyId);
  // The track of this tab; the tools get it with the input aids.
  const [track, setTrack] = useState<TrackState>(EMPTY_TRACK);
  const { points: keptPoints, wall: trackWall } = track;
  const tracked = useMemo(
    (): InputAids => ({ ...aids, track: { points: keptPoints, wall: trackWall } }),
    [aids, keptPoints, trackWall],
  );
  const shownKeptPoints = useMemo(() => keptPoints.map(({ point }) => point), [keptPoints]);
  /** The end of a tool: its change to the project, which clears the track; an error does not. */
  const finished: ChangeHandler = (result) => {
    if (result.status === "ok") {
      setTrack(EMPTY_TRACK);
    }
    return handleChange(result);
  };
  // What touches the Markierungsbereich, which Strg+A and the searches keep to.
  const marked = useMemo(
    () =>
      marquee === null
        ? null
        : touchedBy(marquee.points, scene, meshStore.geometry),
    [marquee, scene, meshStore],
  );
  const within = (entityIds: readonly string[]) => markedOf(marked, entityIds);
  // What „Verschieben“, „Kopieren“ and „Ausschneiden“ take of the selection.
  const limited = useMarqueeSubjects(
    useSelectionOfHosts(selection, { details, nestable, openings: scene.openings ?? undefined }),
    within,
    marquee,
  );
  const userOrigin = useUserOriginAction({
    walls: scene.walls,
    aids: tracked,
    onSet: onUserOriginChange,
  });
  // The Edit Actions of the selection, which start only under a tool that edits it.
  const {
    edits,
    petPalette,
    closePetPalette,
    contextMenu,
    run: runEditAction,
  } = useEditActions({
    selection,
    walls: scene.walls,
    slabs: scene.slabs ?? undefined,
    openings: scene.openings ?? undefined,
    nestable,
    stairs: scene.stairs ?? undefined,
    details,
    aids: tracked,
    handleChange: finished,
    handleCommand: handleChange,
    startable: editable && !userOrigin.active,
    subjects: limited.subjects,
    storeys,
    onChanged,
  });
  const cancelEdit = edits.cancel;

  // Once the pointer has rested long enough on its snap point, the track keeps it.
  const keepAt = keptAt(track);
  useEffect(() => {
    if (keepAt === null) {
      return;
    }
    const timer = setTimeout(
      () => setTrack((current) => trackElapsed(current, Date.now())),
      Math.max(0, keepAt - Date.now()),
    );
    return () => clearTimeout(timer);
  }, [keepAt]);

  /** Hands the track the pointer: the snap point under it and the wall it lies over. */
  const trackPointer = (pointer: ViewportPointer) => {
    // Like the drawing aid: with „Fang“ off or Alt, no point snaps and no wall is tracked.
    const pointSnap = snapsToPoints(tracked, pointer);
    const aid = pointSnap
      ? drawingAid({
          pointer: { point: pointer.point, pixelsPerMetre: pointer.pixelsPerMetre },
          walls: scene.walls,
          aids: tracked,
        })
      : null;
    const radius = snapRadiusAt(tracked.environment, pointer.pixelsPerMetre);
    const time = Date.now();
    setTrack((current) =>
      trackMoved(current, {
        snap: aid?.snap == null ? null : { point: aid.point.point, snap: aid.snap },
        wall: pointSnap ? wallUnder(pointer.point, radius, scene.walls) : undefined,
        time,
      }),
    );
  };

  /** Clears the kept points. Whether there were any. */
  const clearTrack = () => {
    setTrack(EMPTY_TRACK);
    return keptPoints.length > 0;
  };
  /** Opens the settings dialog for the components `entityIds`, e.g. walls, slabs, windows. */
  const openSettings = useObjectSettingsDialog(onChanged, selection.select);
  // The dialog „Werkzeug-Voreinstellungen“, which each tool opens for its own.
  useToolPresetsDialog();
  /** Opens the dialog „Kommentar“ for the components `entityIds` (#383). */
  const openComment = useCommentDialog(handleChange);
  /** Opens the dialog „Neues Issue“ for the components `entityIds` (#412). */
  const openIssue = useOpenIssueDialog();

  // The instances of the last render, and how to switch tools then: the Pipette takes the
  // values into the Werkzeug-Voreinstellungen of the tool that has them and switches it on.
  const latestInstances = useRef<readonly ToolInstance[]>([]);
  const latestSwitchTo = useRef<(next: ToolId) => void>(() => {});
  const eyedropper = useEyedropper({
    walls: scene.walls,
    slabs: scene.slabs ?? [],
    openings: scene.openings ?? [],
    stairs: scene.stairs ?? [],
    savePresets: (kind, settings) => {
      const presets = latestInstances.current.find(({ presets }) => presets?.tool === kind)?.presets;
      return presets === undefined
        ? Promise.resolve({
            status: "error",
            error: { message: `Das Werkzeug „${kind}“ hat keine Einstellungen.` },
          })
        : presets.savePresets(settings);
    },
    onPicked: (tool) => latestSwitchTo.current(tool.id as ToolId),
    handleChange,
  });
  // The component under the pointer, as the last move reported it (#199).
  const [hoveredId, setHoveredId] = useState<string | null>(null);

  const instances: ToolInstance[] = [];
  for (const description of REGISTRY) {
    const beneath = over === description.id ? instances[indexOf(tool)] : undefined;
    instances.push(
      description.use({
        storeyId,
        savedViewId,
        elevation: storeys.find(({ id }) => id === storeyId)?.elevation,
        storeys,
        scene,
        aids: tracked,
        handleChange: finished,
        selection,
        on: tool === description.id,
        active: shownId === description.id && !shownLocked,
        settingOrigin: userOrigin.active,
        beneath:
          beneath === undefined
            ? null
            : {
                name: REGISTRY[indexOf(tool)].action.label,
                takeLength: beneath.takeLength ?? null,
                back: () => endOver(),
              },
        edits,
        details,
        eyedropper,
        hovered: hoveredId,
        clearTrack,
        openSettings,
      }),
    );
  }
  latestInstances.current = instances;
  // The tool on, the one laid over it, and the one that takes the clicks and keys.
  const current = instances[indexOf(tool)];
  const overInstance = over === null ? null : instances[indexOf(over)];
  const shown = overInstance ?? current;
  // Those of the tool on stay beneath the one laid over it, e.g. of „Wand“ under „Messen“.
  useInfobox([
    ...(current.method === undefined ? [] : [methodField(current.method)]),
    ...current.infobox,
    ...(overInstance?.infobox ?? []),
  ]);

  /** Ends the tool laid over another, back to that one as it was. Whether one lay over it. */
  const endOver = () => {
    if (over === null) {
      return false;
    }
    instances[indexOf(over)].cancel();
    setOver(null);
    return true;
  };

  /**
   * Switches `next` on; what the tool switched off had begun is dropped. A begun Edit Action ends
   * with any choice, also of „Auswahl“ while it is on.
   */
  const switchTo = (next: ToolId) => {
    hostPick.cancel();
    cancelEdit();
    userOrigin.cancel();
    clearTrack();
    endOver();
    if (next === tool) {
      return;
    }
    for (const instance of instances) {
      instance.cancel();
    }
    instances[indexOf(next)].start?.();
    setTool(next);
  };
  latestSwitchTo.current = switchTo;

  /** The key of `description`: lays it over the tool on if it may, else switches it on. */
  const choose = (description: ToolDescription) => {
    if (description.draws !== undefined && refused(activity.refusal(), handleChange)) {
      return;
    }
    if (description.liesOver?.includes(tool) === true) {
      // „Benutzerursprung setzen“ ends, as with a tool.
      userOrigin.cancel();
      setOver(description.id as ToolId);
    } else {
      switchTo(description.id as ToolId);
    }
  };

  // The list never changes, so the actions are offered in the same order on every render.
  for (const [index, description] of REGISTRY.entries()) {
    const id = description.id as ToolId;
    const presets = instances[index].presets;
    useAction({
      ...description.action,
      group: "tool",
      changesProject: description.draws !== undefined,
      pressed: shownId === id,
      run: () => (over === id ? endOver() : switchTo(shownId === id ? DEFAULT_TOOL : id)),
      // After the two clicks, which switched it on and off again.
      doubleRun:
        presets === undefined
          ? undefined
          : () => {
              switchTo(id);
              presets.open();
            },
    });
  }
  useAction({
    id: "set-user-origin",
    label: "Benutzerursprung setzen",
    title: "Benutzerursprung setzen: der nächste Klick wird zum Nullpunkt",
    group: "snap",
    icon: "user-origin",
    pressed: userOrigin.active,
    run: () => (userOrigin.active ? userOrigin.cancel() : userOrigin.start()),
  });
  useAction({
    id: "reset-user-origin",
    label: "Benutzerursprung zurücksetzen",
    title: "Benutzerursprung zurücksetzen: zurück zum Projekt-Nullpunkt",
    group: "snap",
    icon: "user-origin-reset",
    disabled: tracked.userOrigin === null,
    run: () => {
      userOrigin.cancel();
      onUserOriginChange(null);
    },
  });

  /**
   * What Escape takes back, in this order: „Benutzerursprung setzen“; a tool laid over
   * another, back to that one, with the kept points of the track; the steps of the tool on;
   * that tool, back to „Auswahl“. Each says whether it did something. „Benutzerursprung
   * setzen“ comes first, as an action that takes every click, so Escape never leaves it on while
   * it clears something else.
   */
  const escapeSteps: (() => boolean)[] = [
    userOrigin.cancel,
    () => {
      if (!endOver()) {
        return false;
      }
      clearTrack();
      return true;
    },
    () => shown.escape(),
    () => {
      if (tool === DEFAULT_TOOL) {
        return false;
      }
      switchTo(DEFAULT_TOOL);
      return true;
    },
  ];
  const toolKeys: Shortcuts = Object.fromEntries(
    REGISTRY.flatMap((description) =>
      description.shortcut === null ? [] : [[description.shortcut, () => choose(description)]],
    ),
  );
  useShortcuts({
    ...toolKeys,
    // Every component of the Storey in the Markierungsbereich, with „Auswahl“, which works
    // on the selection.
    "Ctrl+A": () => {
      switchTo(DEFAULT_TOOL);
      selection.select(within(componentIds(scene)));
    },
    // Escape closes the Pet Palette whichever step it takes back.
    Escape: () => {
      closePetPalette();
      escapeSteps.some((step) => step());
    },
    // The settings of the selection; without one the presets of the active tool, which only a
    // tool that draws a component has: with „Auswahl“ on there is nothing to open, as in 3D.
    "Ctrl+T": () => {
      cancelEdit();
      if (selection.ids.size > 0) {
        openSettings([...selection.ids]);
      } else {
        current.presets?.open();
      }
    },
  });
  // Runs on each new signal, with the tools of that render.
  useEffect(() => {
    for (const instance of instances) {
      instance.cancel();
    }
    endOver();
    cancelEdit();
    userOrigin.cancel();
  }, [cancelInputSignal]);

  const { comparable, selectSame } = useSelectSame({
    storeyId,
    savedViewId,
    walls: scene.walls,
    selection,
    within,
    handleChange,
  });
  const layers = useLayerEntries({ walls: scene.walls, handleChange });
  // Kopieren, Ausschneiden and Einfügen (#325), with „Auswahl“, which takes the pasted ones.
  const clipboard = useClipboardActions({
    storeyId,
    scenes: [{ ...scene, storeyId }],
    selection,
    undrawn,
    subjects: limited.subjects,
    before: () => switchTo(DEFAULT_TOOL),
    handleChange,
  });
  const contextPick = useContextPick({
    cancels: [
      userOrigin.cancel,
      hostPick.cancel,
      endOver,
      ...instances.map((instance) => instance.cancel),
    ],
    clearTrack,
    selecting: editable,
    selection,
    details,
    actions: contextMenu,
    openSettings,
    appearance,
    comparable,
    selectSame,
    clipboard,
    comment: openComment,
    issue: openIssue,
    layers,
  });

  // The kinds the tool on shows the next one of instead of the selected.
  const hidden = REGISTRY[indexOf(tool)].draws?.hidesInfoboxOf ?? [];
  // The fields of the infobox for the selected wall; „Wand“ on shows the next wall instead.
  useWallInfobox({
    selection,
    walls: scene.walls,
    hidden: hidden.includes("wall"),
    onChange: cancelEdit,
    switchReferenceSide: () => runEditAction(REFERENCE_SIDE_ACTION),
    handleChange,
  });

  // The fields of the infobox for the selected slab (#305).
  useSlabInfobox({
    selection,
    slabs: scene.slabs,
    onChange: cancelEdit,
    handleChange,
  });

  // The fields of the infobox for the selected window (#332); „Fenster“ and „Tür“ on show the
  // next one instead.
  useWindowInfobox({
    selection,
    openings: scene.openings,
    hidden: hidden.includes("window"),
    onChange: cancelEdit,
    handleChange,
  });

  // The fields of the infobox for the selected stair (#609); „Treppe“ on shows the next one instead.
  useStairInfobox({
    selection,
    stairs: scene.stairs,
    hidden: hidden.includes("stair"),
    onChange: cancelEdit,
    handleChange,
  });

  // The fields of the infobox for the selected detail promoted out of a window or door (#648).
  usePartInfobox({
    selection,
    hidden: hidden.includes("window"),
    onChange: cancelEdit,
    handleChange,
  });

  // With „Messen“ on, the walls it measures are highlighted besides the selection.
  const shownHighlighted = shown.highlighted;
  const highlighted = useMemo(
    (): ReadonlySet<string> =>
      shownHighlighted === undefined || shownHighlighted.size === 0
        ? selection.ids
        : new Set([...selection.ids, ...shownHighlighted]),
    [selection.ids, shownHighlighted],
  );

  // Why a limited command did not start stands over the hint of the tool, not of an Edit Action.
  const limitedHint = edits.editing === undefined ? limited.hint : null;
  const hint = locked ?? userOrigin.hint ?? hostPick.hint ?? limitedHint ?? shown.hint;
  useEffect(() => {
    contract.setStatus("hint", hint);
    return () => contract.setStatus("hint", null);
  }, [contract, hint]);

  // The Live-Anzeige of the tool on, also beneath one laid over it; empty without one.
  const live = overInstance?.live ?? current.live ?? null;
  useEffect(() => {
    contract.setStatus("live", live);
    return () => contract.setStatus("live", null);
  }, [contract, live]);

  // From the first moment of a long action on, before `locked` shows it, nothing that would end
  // what is begun reaches the tool: it stays and goes on afterwards (#502).
  const waits = () => refused(activity.refusal(), handleChange);
  const changing =
    draws || (REGISTRY[indexOf(shownId)].editsSelection === true && edits.editing !== undefined);
  const field = shown.field ?? null;

  return {
    highlighted,
    selection,
    within,
    // While „Benutzerursprung setzen“ is on, the pointer and its click go to it alone.
    preview: userOrigin.active ? userOrigin.preview : hostPick.on ? [] : shown.preview,
    keptPoints: shownKeptPoints,
    pointerField:
      field === null || !changing
        ? field
        : {
            ...field,
            onEnter: () => {
              if (!waits()) {
                field.onEnter();
              }
            },
          },
    petPalette,
    segmentPalette: userOrigin.active ? null : (overInstance?.palette ?? current.palette ?? null),
    pointerTool: shown.pointerTool,
    onPointer: (pointer) => {
      if (userOrigin.active) {
        userOrigin.onPointer(pointer);
        return;
      }
      if (hostPick.on) {
        return;
      }
      if (pointer.kind === "click" && draws && locked === null && waits()) {
        return;
      }
      trackPointer(pointer);
      eyedropper.onPointer(pointer);
      if (!shownLocked) {
        shown.onPointer(pointer);
      }
    },
    onPick: (entityId, pointer, hotspots) => {
      if (userOrigin.active) {
        return;
      }
      if (hostPick.on) {
        hostPick.pick(entityId);
        return;
      }
      if (shownLocked) {
        return;
      }
      shown.onPick?.(entityId, pointer, hotspots);
    },
    onDoublePick: (entityId) => {
      if (!shownLocked && !hostPick.on) {
        shown.onDoublePick?.(entityId);
      }
    },
    onHover: (entityIds) => {
      setHoveredId(entityIds[0] ?? null);
      for (const instance of instances) {
        instance.onHover?.(entityIds);
      }
    },
    onLeave: () => setTrack(trackLeft),
    onDrag: (drag) => {
      if (!hostPick.on) {
        shown.onDrag?.(drag);
      }
    },
    onContextPick: contextPick.onContextPick,
    contextMenu: contextPick.contextMenu,
  };
}
