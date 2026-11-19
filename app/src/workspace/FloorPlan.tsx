import { useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent } from "react";

import type {
  CompareScene,
  ModelBranch,
  ProjectPenSet,
  RenovationFilter,
  ProjectState,
  ProjectStorey,
  StoreyScene,
} from "../backend/BackendClient";
import { useLayoutContract, useStatusChoice } from "../layout/contract";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ViewportView,
  type PreviewShape,
  type ProjectPoint,
  type ViewportCamera,
  type ViewportLineWeight,
  type ViewportPointer,
} from "../viewport";
import { useAiPreview } from "./AiOpenSet";
import { CHANGES_PANEL } from "./ChangesPanel";
import type { ChangeHandler } from "./Changes";
import { CommentBubbles, placeOf } from "./CommentBubbles";
import { COMMENTS_PANEL } from "./CommentsPanel";
import { CompareChoice } from "./CompareChoice";
import { compareCaption, type Compared, type CompareSettings } from "./CompareMode";
import { ContextMenu } from "./ContextMenu";
import type { InputAids } from "./InputAids";
import { marqueeOutline, useMarquee } from "./Marquee";
import { OverlayChoice, overlayBranches, useOverlays } from "./Overlays";
import { PetPalette } from "./PetPalette";
import { PointerInput } from "./PointerInput";
import { usePointerState } from "./PointerState";
import { SegmentPalette } from "./SegmentPalette";
import { useSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { branchColour } from "./BranchViews";
import { StoreySwitcher } from "./StoreySwitcher";
import { useTools } from "./Tools";
import { CompareSwitch } from "./CompareSwitch";
import { NotesSwitch } from "./NotesPanel";
import { ViewHead } from "./ViewHead";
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
 * every tab. A double click on a wall or Strg+T with a selection opens the settings dialog
 * for the walls; it and the other dialogs of the tools hand a new project state to
 * `onChanged`. It draws its
 * lines in `lineWeight`; the switch „Dünne Linien“ beside „Alles zeigen“ hands the other one
 * to `onLineWeightChange`. The line weight belongs to the tab, not to the project, so the caller
 * keeps it while the tab is not shown and nothing goes to the backend. Beside it the choice
 * „Stiftset“ lists `penSets` and shows the one `scene` is drawn with; another goes to
 * `onPenSetChange`, and the backend draws the scene with it for the session (#185). Beside it
 * the choice „Umbau-Filter“ shows `renovationFilter` and hands another to
 * `onRenovationFilterChange` (#326). Its tools hand the
 * input aids `aids` (Eingabehilfen, e.g. the switch „Fang“, which the caller holds for every
 * tab) on unchanged to the drawing aid; it draws the construction grid of their working
 * environment while it is visible. The Eingabefeld
 * am Zeiger of the wall tool stands over the plan beside the pointer (see {@link PointerInput},
 * {@link usePointerState}). The Pet Palette of the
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
 * Its Markierungsbereich, kept for the session (see {@link useMarquee}), shows dashed in the
 * plan with every tool; the tools draw a new one and Escape removes it (see {@link useTools}),
 * and so does the button „Markierungsbereich entfernen“ over the top right corner, there while
 * it is. *Suchen & Auswählen* selects only what touches it. The settings of the tools for the
 * session, e.g. the Konstruktionsmethode of the wall tool, come with `useSessionSetting`, not
 * as props.
 *
 * Its head ({@link ViewHead}, a strip over the plan) has the switch *Vergleich* (#386): while `comparing`, which
 * the caller keeps for the tab and changes on `onCompareChange`, the plan is drawn in the
 * colours of `comparison`, the Working Changes against the base of `compareSettings`, which
 * the head names, and the panel *Änderungen* is shown when it is switched on. The tools work
 * on as before; what was deleted comes from the base and cannot be hit. Beside the switch the
 * head chooses the base and „Geändert violett“ (#394, {@link CompareChoice}), which go to
 * `onCompareSettingsChange`.
 */
export function FloorPlan({
  storey,
  storeys,
  scene,
  sceneBelow = null,
  cancelInputSignal,
  aids,
  onUserOriginChange,
  handleChange,
  onChanged,
  lineWeight,
  onLineWeightChange,
  selectionTargets,
  penSets,
  onPenSetChange,
  renovationFilter,
  onRenovationFilterChange,
  paperScale,
  onPaperScaleChange,
  comparing,
  comparison,
  onCompareChange,
  project,
  onShowThread,
  branches,
  overlaid,
  seenBranches,
  onOverlaidChange,
  compareSettings,
  onCompareSettingsChange,
}: {
  storey: ProjectStorey;
  storeys: readonly ProjectStorey[];
  scene: StoreyScene;
  /** The scene of the Storey below, shown pale under `scene`; `null` or left out: none. */
  sceneBelow?: StoreyScene | null;
  cancelInputSignal: number;
  aids: InputAids;
  onUserOriginChange: (userOrigin: ProjectPoint | null) => void;
  handleChange: ChangeHandler;
  onChanged: (state: ProjectState) => void;
  lineWeight: ViewportLineWeight;
  onLineWeightChange: (lineWeight: ViewportLineWeight) => void;
  selectionTargets: SelectionTargets;
  /** The Pen Sets of the project, to choose the one the plan is drawn with (#185). */
  penSets: readonly ProjectPenSet[];
  /** Takes the Pen Set chosen for the plan; the scene drawn with it comes back as `scene`. */
  onPenSetChange: (penSetId: string) => void;
  /** The Umbau-Filter of the session, which hides components in the plan and in 3D (#326). */
  renovationFilter: RenovationFilter;
  /** Takes the Umbau-Filter chosen; the scenes without the hidden components come back. */
  onRenovationFilterChange: (filter: RenovationFilter) => void;
  /** The paper scale of the tab, 1:`paperScale`, which the caller keeps while it is open (#193). */
  paperScale: number;
  onPaperScaleChange: (paperScale: number) => void;
  /** Whether the plan is in the Compare Mode (#386), which the caller keeps for the tab. */
  comparing: boolean;
  /** The comparison of the plan while `comparing`; `null` until the core answers. */
  comparison: (CompareScene & Compared) | null;
  onCompareChange: (comparing: boolean) => void;
  /** The open project, whose Comment Threads the plan shows as bubbles (#388). */
  project: ProjectState;
  /** Takes the ID of the thread whose bubble was clicked; the panel Kommentare is shown. */
  onShowThread: (threadId: string) => void;
  /** The Model Branches of the project, to overlay (#392) and compare with (#394). */
  branches: readonly ModelBranch[];
  /**
   * The Model Branches the plan overlays (#392), which the caller keeps for the tab, in the
   * order they were chosen, and `seenBranches` the branches in the order they first appeared
   * in a view, for their colours; the head's choice „Überlagern“ hands a new list to
   * `onOverlaidChange`.
   */
  overlaid: readonly string[];
  seenBranches: readonly string[];
  onOverlaidChange: (overlaid: readonly string[]) => void;
  /** The base and the display of the changed of the Compare Mode of the tab (#394). */
  compareSettings: CompareSettings;
  onCompareSettingsChange: (settings: CompareSettings) => void;
}) {
  const contract = useLayoutContract();
  const [marquee, setMarquee] = useMarquee(storey.id);
  // The preview of an open AI Change Set (#223) on this Storey, drawn over the plan.
  const proposal = useAiPreview()?.scenes.find((scene) => scene.storeyId === storey.id) ?? null;
  const tools = useTools({
    storeyId: storey.id,
    scene,
    cancelInputSignal,
    aids,
    onUserOriginChange,
    handleChange,
    storeys,
    onChanged,
  });
  // The point of the project the plan was last moved to by the panel *Prüfung* (#347).
  const [centreOn, setCentreOn] = useState<{ point: ProjectPoint; signal: number } | null>(null);
  useSelectionTarget(selectionTargets, storey.id, tools.selection, tools.within, (entityId) => {
    const point = placeOf(scene, entityId);
    if (point !== null) {
      setCentreOn((last) => ({ point, signal: (last?.signal ?? 0) + 1 }));
    }
  });
  const { userOrigin } = aids;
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
  // The warning signs of the openings that do not fit their walls (#347), the user origin and
  // the Markierungsbereich, if set, in the preview of every tool.
  const warnings = useMemo(
    (): readonly PreviewShape[] =>
      (scene.openings ?? []).flatMap((opening) =>
        opening.warning
          ? [
              {
                kind: "warningSign",
                point: placeOf(scene, opening.entityId) ?? { x: 0, y: 0 },
                text: `${opening.entityId} passt nicht in die Wand`,
              } as const,
            ]
          : [],
      ),
    [scene],
  );
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...warnings,
      ...(userOrigin === null ? [] : [{ kind: "userOrigin", point: userOrigin } as const]),
      ...(marquee === null ? [] : [marqueeOutline(marquee.points)]),
      ...tools.preview,
    ],
    [warnings, userOrigin, marquee, tools.preview],
  );
  // The pointer, its place over the plan and its coordinates in the status bar (#197).
  const pointer = usePointerState({ aids, preview, tool: tools.pointerTool });
  const followPointer = (moved: ViewportPointer) => {
    pointer.follow(moved);
    tools.onPointer(moved);
  };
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
  // The zoom holds only while the plan is there.
  useEffect(() => () => contract.setStatus("zoom", null), [contract]);
  // „Alles zeigen“: the button at the plan and Pos1.
  const [showAllSignal, setShowAllSignal] = useState(0);
  const showAll = () => setShowAllSignal((signal) => signal + 1);
  useShortcuts({ Home: showAll });
  // The Compare Mode in the colours of the comparison; switched on, the panel „Änderungen“
  // comes into sight, once its registration is there.
  const viewportComparison = useMemo(
    () =>
      comparing && comparison !== null
        ? {
            colours: aids.environment.compareColors,
            changedAsOverlay: compareSettings.changedAsOverlay,
            marks: comparison.marks,
            baseMeshes: comparison.baseMeshes,
            baseOutlines: comparison.baseOutlines,
          }
        : null,
    [comparing, comparison, aids.environment.compareColors, compareSettings.changedAsOverlay],
  );
  const [switchedOn, setSwitchedOn] = useState(false);
  useEffect(() => {
    if (switchedOn && comparing) {
      setSwitchedOn(false);
      contract.showPanel(CHANGES_PANEL);
    }
  }, [switchedOn, comparing, contract]);
  // The overlaid branches as thin lines under the plan (#392), and the branches to choose.
  const overlays = useOverlays({
    storeyId: storey.id,
    overlaid,
    seen: seenBranches,
    reload: scene,
  });
  // Where the last right click was on the screen, and where the context menu is open.
  const rightClick = useRef({ x: 0, y: 0 });
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  // What the plan shows, for the bubbles of the Comment Threads (#388).
  const [camera, setCamera] = useState<ViewportCamera | null>(null);

  return (
    <div className="floor-plan">
      <ViewHead>
        <CompareSwitch
          on={comparing}
          caption={comparing ? compareCaption(comparison) : null}
          onToggle={() => {
            setSwitchedOn(!comparing);
            onCompareChange(!comparing);
          }}
        >
          <CompareChoice
            settings={compareSettings}
            onChange={onCompareSettingsChange}
            reload={comparison}
          />
        </CompareSwitch>
        <OverlayChoice
          branches={overlayBranches(branches, null)}
          overlaid={overlaid}
          colourOf={(branch) => branchColour(seenBranches, branch)}
          onChange={onOverlaidChange}
        />
        {comparing && <NotesSwitch />}
      </ViewHead>
      {/* A right click reaches this before the viewport, which reports it without its place on
          the screen. */}
      <div
        className="floor-plan-view"
        onPointerMove={pointer.onPlanMove}
        onClickCapture={trackClick}
        onContextMenuCapture={(event) => {
          rightClick.current = { x: event.clientX, y: event.clientY };
        }}
      >
        <ViewportView
          label={floorPlanTitle(storey)}
          scene={scene}
          underlay={sceneBelow}
          overlays={overlays}
          preview={preview}
          highlighted={tools.highlighted}
          proposed={proposal}
          comparison={viewportComparison}
          lineWeight={lineWeight}
          paperScale={paperScale}
          grid={aids.environment.grid.visible ? aids.environment.grid : null}
          pointerStyle={pointer.style}
          pointerSnap={pointer.snap}
          pointerTool={pointer.tool}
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
          centreOn={centreOn}
          onView={setCamera}
        />
        <CommentBubbles
          project={project}
          storey={storey}
          camera={camera}
          onShow={(threadId) => {
            onShowThread(threadId);
            contract.showPanel(COMMENTS_PANEL);
          }}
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
          <RenovationFilterChoice chosen={renovationFilter} onChoose={onRenovationFilterChange} />
          {marquee !== null && (
            <button type="button" className="btn" onClick={() => setMarquee(null)}>
              Markierungsbereich entfernen
            </button>
          )}
        </div>
        <StoreySwitcher storeys={storeys} currentId={storey.id} />
        {tools.pointerField !== null && <PointerInput field={tools.pointerField} at={pointer.at} />}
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

/** The entries of the choice „Umbau-Filter“ (#326), by the Renovation Status they keep. */
const RENOVATION_FILTERS: readonly { value: RenovationFilter; label: string }[] = [
  { value: "all", label: "Alle" },
  { value: "newAndExisting", label: "Neu und Bestand" },
  { value: "demolitionAndExisting", label: "Abbruch und Bestand" },
];

/**
 * The choice „Umbau-Filter“ at the plan (#326): `chosen` of „Alle“, „Neu und Bestand“ and
 * „Abbruch und Bestand“; another goes to `onChoose`. What it hides is missing in the plan and
 * in 3D and cannot be selected. Like the Pen Set it holds for the session, not in the project.
 */
function RenovationFilterChoice({
  chosen,
  onChoose,
}: {
  chosen: RenovationFilter;
  onChoose: (filter: RenovationFilter) => void;
}) {
  return (
    <select
      className="field-input floor-plan-pen-set"
      aria-label="Umbau-Filter"
      title="Umbau-Filter, nach dem Bauteile im Grundriss und in 3D gezeigt werden"
      value={chosen}
      onChange={(event) => onChoose(event.target.value as RenovationFilter)}
    >
      {RENOVATION_FILTERS.map(({ value, label }) => (
        <option key={value} value={value}>
          {label}
        </option>
      ))}
    </select>
  );
}
