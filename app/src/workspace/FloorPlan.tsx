import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
  type PointerEvent,
} from "react";

import type {
  ProjectPenSet,
  ProjectStorey,
  ProjectUnits,
  StoreyScene,
} from "../backend/BackendClient";
import { useLayoutContract, useStatusChoice } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ViewportView,
  type PreviewShape,
  type ProjectPoint,
  type ViewportLineWeight,
  type ViewportPointer,
} from "../viewport";
import { useAiPreview } from "./AiOpenSet";
import type { ChangeHandler } from "./Changes";
import { ContextMenu } from "./ContextMenu";
import { fromUserOrigin, type InputAids } from "./InputAids";
import { marqueeOutline, type Marquee, type MarqueeSettings } from "./Marquee";
import type { SettingsTarget } from "./ObjectSettingsDialog";
import { PetPalette } from "./PetPalette";
import { PointerInput } from "./PointerInput";
import { SegmentPalette } from "./SegmentPalette";
import type { SelectionMethod } from "./Selection";
import { useSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import type { MultiplyTarget } from "./MultiplyDialog";
import type { StoreyMoveTarget } from "./StoreyMoveDialog";
import { StoreySwitcher } from "./StoreySwitcher";
import { useTools } from "./Tools";
import type { WallMethod } from "./WallMethods";
import { lengthSymbol, lengthText, useUnits } from "./Units";
import "./FloorPlan.css";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the display meshes of `scene`,
 * which comes with the project state from the backend, over the floor plan of the Storey
 * below in pale (`sceneBelow`, „Durchscheinen“), which nothing can select or snap to. It
 * is no Project Record. It holds
 * the tools for its Storey (see {@link useTools}): „Auswahl“, whose selection it shows
 * highlighted, „Wand“ and the changes on the selection, whose answers from the backend go
 * to `handleChange`. Each new value of `cancelInputSignal` (with each Rückgängig and
 * Wiederholen) drops what the tools have begun. The status bar shows the pointer in
 * project coordinates from the user origin of `aids` (Benutzerursprung, the project zero
 * point without one), in the length unit of the project; the user origin shows in the plan
 * as a preview shape of its own, and the tools set it anew through `onUserOriginChange`
 * (the action „Benutzerursprung setzen“, see {@link useTools}), which the caller keeps for
 * every tab. A double click on a wall or Strg+T with a
 * selection hands the walls to `onOpenSettings` and opens the settings dialog. It draws its
 * lines in `lineWeight`; the switch „Dünne Linien“ beside „Alles zeigen“ hands the other one
 * to `onLineWeightChange`. The line weight belongs to the tab, not to the project, so the caller
 * keeps it while the tab is not shown and nothing goes to the backend. Beside it the choice
 * „Stiftset“ lists `penSets` and shows the one `scene` is drawn with; another goes to
 * `onPenSetChange`, and the backend draws the scene with it for the session (#185). Its tools hand the
 * input aids `aids` (Eingabehilfen, e.g. the switch „Fang“, which the caller holds for every
 * tab) on unchanged to the drawing aid; it draws the construction grid of their working
 * environment while it is visible. The Eingabefeld
 * am Zeiger of the wall tool stands over the plan beside the pointer (see {@link PointerInput});
 * `wallMethod` is the method, which the caller keeps for every
 * tab and the session, and a new one from the infobox goes to `onWallMethodChange`. The Pet Palette of the
 * tools stands beside the click that opened it (see {@link PetPalette}).
 * The button „Alles zeigen“ over its top right corner and the key Pos1 show the whole scene
 * in the middle again. The status bar offers its paper scale „Maßstab“ (`paperScale`,
 * which the caller keeps while the tab is open; another goes to `onPaperScaleChange`, #193),
 * the reference of pen widths and patterns bound to paper, and shows the zoom beside it in
 * percent of the paper size at that scale (96 CSS px per inch), anew after every zoom. Over
 * its top left corner the {@link StoreySwitcher} lists the `storeys` of the project. A right
 * click on a component opens the context menu of the tools at the pointer (see
 * {@link useTools}); it closes when the plan goes, e.g. with another tab. While it is shown, its selection is the one `selectionTargets` hands to
 * the panel *Suchen & Auswählen*.
 *
 * Its Markierungsbereich `marquee`, which the caller keeps for the tab, shows dashed in the
 * plan with every tool; the tools draw a new one and Escape removes it (see {@link useTools}),
 * and so does the button „Markierungsbereich entfernen“ over the top right corner, there while
 * it is; each hands the new one to `onMarqueeChange`. `marqueeSettings` are the fields of the
 * tool „Markierungsbereich“, kept for every tab and the session. *Suchen & Auswählen* selects
 * only what touches it.
 */
export function FloorPlan({
  storey,
  storeys,
  scene,
  sceneBelow = null,
  cancelInputSignal,
  aids,
  onUserOriginChange,
  selectionMethod,
  onSelectionMethodChange,
  handleChange,
  onOpenSettings,
  onOpenStoreyMove,
  onOpenMultiply,
  lineWeight,
  onLineWeightChange,
  wallMethod,
  onWallMethodChange,
  selectionTargets,
  marquee,
  onMarqueeChange,
  marqueeSettings,
  onMarqueeSettingsChange,
  penSets,
  onPenSetChange,
  paperScale,
  onPaperScaleChange,
}: {
  storey: ProjectStorey;
  storeys: readonly ProjectStorey[];
  scene: StoreyScene;
  /** The scene of the Storey below, shown pale under `scene`; `null` or left out: none. */
  sceneBelow?: StoreyScene | null;
  cancelInputSignal: number;
  aids: InputAids;
  onUserOriginChange: (userOrigin: ProjectPoint | null) => void;
  /** How a rectangle of „Auswahl“ selects (Auswahlmethode), kept for the session. */
  selectionMethod: SelectionMethod;
  onSelectionMethodChange: (method: SelectionMethod) => void;
  handleChange: ChangeHandler;
  onOpenSettings: (target: SettingsTarget) => void;
  /** Takes the selection for the popup „Auf Geschoss“ before it opens. */
  onOpenStoreyMove: (target: StoreyMoveTarget) => void;
  /** Takes what OK in the dialog „Multiplizieren“ starts, before it opens. */
  onOpenMultiply: (target: MultiplyTarget) => void;
  lineWeight: ViewportLineWeight;
  onLineWeightChange: (lineWeight: ViewportLineWeight) => void;
  /** The Konstruktionsmethode of the wall tool, which the caller keeps for every tab. */
  wallMethod: WallMethod;
  onWallMethodChange: (method: WallMethod) => void;
  selectionTargets: SelectionTargets;
  /** The Markierungsbereich of the tab; `null` for none. */
  marquee: Marquee | null;
  onMarqueeChange: (marquee: Marquee | null) => void;
  marqueeSettings: MarqueeSettings;
  onMarqueeSettingsChange: (settings: MarqueeSettings) => void;
  /** The Pen Sets of the project, to choose the one the plan is drawn with (#185). */
  penSets: readonly ProjectPenSet[];
  /** Takes the Pen Set chosen for the plan; the scene drawn with it comes back as `scene`. */
  onPenSetChange: (penSetId: string) => void;
  /** The paper scale of the tab, 1:`paperScale`, which the caller keeps while it is open (#193). */
  paperScale: number;
  onPaperScaleChange: (paperScale: number) => void;
}) {
  const contract = useLayoutContract();
  const units = useUnits();
  // The preview of an open AI Change Set (#223) on this Storey, drawn over the plan.
  const proposal = useAiPreview()?.scenes.find((scene) => scene.storeyId === storey.id) ?? null;
  const tools = useTools({
    storeyId: storey.id,
    scene,
    cancelInputSignal,
    aids,
    onUserOriginChange,
    selectionMethod,
    onSelectionMethodChange,
    handleChange,
    onOpenSettings,
    onOpenStoreyMove,
    onOpenMultiply,
    wallMethod,
    onWallMethodChange,
    marquee,
    onMarqueeChange,
    marqueeSettings,
    onMarqueeSettingsChange,
  });
  useSelectionTarget(selectionTargets, storey.id, tools.selection, tools.within);
  // The last pointer over the plan, whose coordinates the status bar shows from the user
  // origin: anew with every move and at once when the user origin changes.
  const [lastPoint, setLastPoint] = useState<ProjectPoint | null>(null);
  const { userOrigin } = aids;
  useEffect(() => {
    if (lastPoint !== null) {
      contract.setStatus(
        "coordinates",
        formatCoordinates(fromUserOrigin(lastPoint, userOrigin), units),
      );
    }
  }, [contract, lastPoint, userOrigin, units]);
  const followPointer = (pointer: ViewportPointer) => {
    setLastPoint(pointer.point);
    tools.onPointer(pointer);
  };
  // Where the pointer is over the plan, in px from its top left corner, for the field there.
  const [pointerAt, setPointerAt] = useState<{ left: number; top: number } | null>(null);
  const trackPointer = (event: PointerEvent<HTMLDivElement>) => {
    const bounds = event.currentTarget.getBoundingClientRect();
    setPointerAt({ left: event.clientX - bounds.left, top: event.clientY - bounds.top });
  };
  // Where the last click in the plan was, in px from its top left corner, for the Pet
  // Palette, which a click there opens; a click on the palette itself is none in the plan.
  const [clickAt, setClickAt] = useState<{ left: number; top: number } | null>(null);
  const trackClick = (event: MouseEvent<HTMLDivElement>) => {
    if (
      event.target instanceof Element &&
      event.target.closest(".pet-palette, .segment-palette") !== null
    ) {
      return;
    }
    const bounds = event.currentTarget.getBoundingClientRect();
    setClickAt({ left: event.clientX - bounds.left, top: event.clientY - bounds.top });
  };
  // Where the palette „Segment“ stands while it is open: at the click that set the first point
  // of the Polywand, which it does not leave as the pointer moves on (#202).
  const segmentOpen = tools.segmentPalette !== null;
  const [segmentAt, setSegmentAt] = useState<{ left: number; top: number } | null>(null);
  useLayoutEffect(() => {
    setSegmentAt(segmentOpen ? (at) => at ?? clickAt : null);
  }, [segmentOpen, clickAt]);
  // The user origin and the Markierungsbereich, if set, in the preview of every tool.
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(userOrigin === null ? [] : [{ kind: "userOrigin", point: userOrigin } as const]),
      ...(marquee === null ? [] : [marqueeOutline(marquee.points)]),
      ...tools.preview,
    ],
    [userOrigin, marquee, tools.preview],
  );
  // The crosshair sits on the point the tool snapped to, which its snap marker names (#198).
  const pointerSnap = useMemo(
    () => preview.find((shape) => shape.kind === "snapMarker")?.point ?? null,
    [preview],
  );
  // The paper scale in the status bar, and the zoom beside it in percent of the paper size,
  // anew after every zoom and with every other paper scale (#193).
  useStatusChoice({
    label: "Maßstab",
    title: "Maßstab des Grundrisses: Bezug für Stiftdicken und Muster auf Papier",
    value: String(paperScale),
    options: PAPER_SCALES.map((scale) => ({ value: String(scale), label: `1:${scale}` })),
    onChoose: (value) => onPaperScaleChange(Number(value)),
  });
  const pixelsPerMetre = useRef<number | null>(null);
  const showZoom = () => {
    if (pixelsPerMetre.current !== null) {
      contract.setStatus("zoom", formatZoom(pixelsPerMetre.current, paperScale));
    }
  };
  const followScale = (scale: number) => {
    pixelsPerMetre.current = scale;
    showZoom();
  };
  useEffect(showZoom);
  // The coordinates and the zoom hold only while the plan is there.
  useEffect(
    () => () => {
      contract.setStatus("coordinates", null);
      contract.setStatus("zoom", null);
    },
    [contract],
  );
  // „Alles zeigen“: the button at the plan and Pos1.
  const [showAllSignal, setShowAllSignal] = useState(0);
  const showAll = () => setShowAllSignal((signal) => signal + 1);
  useShortcuts({ Home: showAll });
  // Where the last right click was on the screen, and where the context menu is open.
  const rightClick = useRef({ x: 0, y: 0 });
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);

  return (
    // A right click reaches this before the viewport, which reports it without its place on
    // the screen.
    <div
      className="floor-plan"
      onPointerMove={trackPointer}
      onClickCapture={trackClick}
      onContextMenuCapture={(event) => {
        rightClick.current = { x: event.clientX, y: event.clientY };
      }}
    >
      <ViewportView
        label={floorPlanTitle(storey)}
        scene={scene}
        underlay={sceneBelow}
        preview={preview}
        highlighted={tools.highlighted}
        proposed={proposal}
        lineWeight={lineWeight}
        paperScale={paperScale}
        grid={aids.environment.grid.visible ? aids.environment.grid : null}
        pointerStyle={aids.environment.pointer.style}
        pointerSnap={pointerSnap}
        pointerTool={tools.pointerTool}
        onPick={tools.onPick}
        onDoublePick={tools.onDoublePick}
        onContextPick={(entityId, pointer, hotspots) => {
          if (tools.onContextPick(entityId, pointer, hotspots)) {
            setMenu(rightClick.current);
          }
        }}
        onPointer={followPointer}
        onHover={tools.onHover}
        onDrag={tools.onDrag}
        onScale={followScale}
        showAllSignal={showAllSignal}
      />
      <div className="floor-plan-navigation">
        <button type="button" className="btn" title="Alles zeigen (Pos1)" onClick={showAll}>
          Alles zeigen
        </button>
        <ThinLinesSwitch
          thin={lineWeight === "thin"}
          onToggle={() => onLineWeightChange(lineWeight === "thin" ? "pen" : "thin")}
        />
        <PenSetChoice
          penSets={penSets}
          chosen={scene.penSetId ?? penSets[0]?.id ?? ""}
          onChoose={onPenSetChange}
        />
        {marquee !== null && (
          <button type="button" className="btn" onClick={() => onMarqueeChange(null)}>
            Markierungsbereich entfernen
          </button>
        )}
      </div>
      <StoreySwitcher storeys={storeys} currentId={storey.id} />
      {tools.pointerField !== null && <PointerInput field={tools.pointerField} at={pointerAt} />}
      {tools.petPalette !== null && <PetPalette entries={tools.petPalette} at={clickAt} />}
      {tools.segmentPalette !== null && (
        <SegmentPalette
          chosen={tools.segmentPalette.chosen}
          onChoose={tools.segmentPalette.choose}
          at={segmentAt}
        />
      )}
      {menu !== null && (
        <ContextMenu {...menu} items={tools.contextMenu} onClose={() => setMenu(null)} />
      )}
    </div>
  );
}

/** The paper scales „Maßstab“ offers, 1:n by n, as in Archicad (#193). */
const PAPER_SCALES: readonly number[] = [1, 2, 5, 10, 20, 25, 50, 100, 200, 250, 500, 1000];

/** CSS pixels per metre at 1:1: 96 per inch of 25.4 mm. */
const SCREEN_PIXELS_PER_METRE = 96 / 0.0254;

/**
 * The zoom of a view at `pixelsPerMetre` for the status bar, as in Archicad in percent of the
 * paper size at the paper scale 1:`paperScale` (96 CSS px per inch), e.g. „132 %“ at 50 px
 * per metre and 1:100.
 */
function formatZoom(pixelsPerMetre: number, paperScale: number): string {
  return `${Math.round((pixelsPerMetre * paperScale * 100) / SCREEN_PIXELS_PER_METRE)} %`;
}

/**
 * The switch „Dünne Linien“ at the plan: a symbol with the tooltip, pressed while every line
 * is drawn 1 px wide. The symbol is a thin line over a wide one.
 */
function ThinLinesSwitch({ thin, onToggle }: { thin: boolean; onToggle: () => void }) {
  return (
    <button
      type="button"
      className="btn floor-plan-switch"
      aria-label="Dünne Linien"
      title="Dünne Linien: alle Linien 1 px statt der Stiftbreite"
      aria-pressed={thin}
      onClick={onToggle}
    >
      <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true">
        <line x1="2" y1="5" x2="14" y2="5" stroke="currentColor" strokeWidth="1" />
        <line x1="2" y1="11" x2="14" y2="11" stroke="currentColor" strokeWidth="3" />
      </svg>
    </button>
  );
}

/**
 * The choice „Stiftset“ at the plan (#185): the Pen Sets of the project by name, `chosen`
 * the one the plan is drawn with; another goes to `onChoose`. Until Saved Views (M14) the
 * choice holds for the session, not in the project.
 */
function PenSetChoice({
  penSets,
  chosen,
  onChoose,
}: {
  penSets: readonly ProjectPenSet[];
  chosen: string;
  onChoose: (penSetId: string) => void;
}) {
  return (
    <select
      className="field-input floor-plan-pen-set"
      aria-label="Stiftset"
      title="Stiftset, mit dem der Grundriss gezeichnet wird"
      value={chosen}
      onChange={(event) => onChoose(event.target.value)}
    >
      {penSets.map((penSet) => (
        <option key={penSet.id} value={penSet.id}>
          {penSet.name}
        </option>
      ))}
    </select>
  );
}

/**
 * `point` for the status bar, in the length unit of `units` with its decimals, e.g.
 * „x 1.23 m · y -0.50 m“ for (1.2346, −0.5002) in m with two decimals.
 */
function formatCoordinates({ x, y }: ProjectPoint, units: ProjectUnits): string {
  const unit = lengthSymbol(units);
  return `x ${lengthText(x, units)} ${unit} · y ${lengthText(y, units)} ${unit}`;
}
