import {
  useCallback,
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from "react";

import type {
  CompareScene,
  ModelBranch,
  ProjectState,
  ProjectStorey,
  SavedViewSetting,
  ViewRegion,
} from "../backend/BackendClient";
import { useMeshStore, useShownPlans } from "../backend/BackendContext";
import { isPending, planPlace, plansShownAt } from "../backend/ShownPlans";
import { useLayoutContract, useStatusChoice, useTabLifetime } from "../layout/contract";
import { useProject } from "../project/ProjectContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import {
  ViewportView,
  type PreviewShape,
  type ProjectPoint,
  type ViewportCamera,
  type ViewportHandle,
  type ViewportLineWeight,
  type ViewportPointer,
} from "../viewport";
import { useAiPreview } from "./AiOpenSet";
import type { ChangeHandler } from "./Changes";
import { CommentBubbles, placeOf } from "./CommentBubbles";
import { COMMENTS_PANEL } from "./CommentsPanel";
import { CompareHead } from "./CompareHead";
import { useViewportComparison, type Compared, type ViewCompare } from "./CompareMode";
import { ContextMenu } from "./ContextMenu";
import type { InputAids } from "./InputAids";
import { useCancelInputSignal, type InputCancelling } from "./InputCancelling";
import { marqueeOutline, useMarquee } from "./Marquee";
import { OverlayChoice, overlayBranches, useOverlays } from "./Overlays";
import { paperScaleOptions } from "./PaperScales";
import { PetPalette } from "./PetPalette";
import { PointerInput } from "./PointerInput";
import { usePointerState } from "./PointerState";
import { projectViews } from "./SavedViews";
import { SegmentPalette } from "./SegmentPalette";
import { useReveal, useSelectionTarget, type SelectionTargets } from "./SelectionTarget";
import { branchColour } from "./BranchViews";
import { useShownRegion, viewportRegion, type ShownRegion } from "./ShownRegion";
import { planSceneOf, sceneBelow } from "./StoreyScenes";
import { floorPlanViewId, StoreySwitcher } from "./StoreySwitcher";
import { useTools } from "./Tools";
import { useOpenViewAppearance } from "./ViewAppearanceDialog";
import { ViewDisplay, viewDisplayOf } from "./ViewDisplay";
import { ViewHead } from "./ViewHead";
import { ViewPending } from "./ViewPending";
import "./FloorPlan.css";

/** Title of the floor plan of `storey`, e.g. „Grundriss Erdgeschoss“. */
export function floorPlanTitle(storey: ProjectStorey): string {
  return `Grundriss ${storey.name}`;
}

/**
 * The floor plan of a Storey: its walls from above, as the plan of its scene cuts them,
 * which it reads from the project store (#627), over the floor plan of the Storey
 * below in pale („Durchscheinen“), which nothing can select or snap to. It
 * is no Project Record. It holds
 * the tools for its Storey (see {@link useTools}): „Auswahl“, whose selection it shows
 * highlighted, „Wand“ and the changes on the selection, whose answers from the backend go
 * to `handleChange`. Each signal of `inputCancelling` (with each Rückgängig and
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
 * keeps it while the tab is not shown and nothing goes to the backend. Beside it the button
 * „Darstellung“ folds out what the view shown is drawn with, a Saved View or the floor plan of the
 * Storey (see {@link ViewDisplay}, #593); another setting goes to `onSettingChange`, and the scene
 * drawn with it comes with the state. Its tools hand the
 * input aids `aids` (Eingabehilfen, e.g. the switch „Fang“, which the caller holds for every
 * tab) on unchanged to the drawing aid; it draws the construction grid of their working
 * environment while it is visible. The Eingabefeld
 * am Zeiger of the wall tool stands over the plan beside the pointer (see {@link PointerInput},
 * {@link usePointerState}). The Pet Palette of the
 * tools stands beside the click that opened it (see {@link PetPalette}).
 * The button „Alles zeigen“ over its top right corner and the key Pos1 show the whole scene
 * in the middle again. With a `region` (Ausschnitt), that of the Saved View it shows (#584), it
 * opens with that instead, goes there with each other one, and the button „Ausschnitt zeigen“
 * goes back to it; zooming and moving change nothing but the view, and `shownRegion` can be asked
 * what it shows. The status bar offers its paper scale „Maßstab“ (`paperScale`,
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
 * Its head ({@link ViewHead}, a strip over the plan) has the parts of the Compare Mode
 * ({@link CompareHead}, #386, #394): while `compare` is on, which the caller keeps for the tab,
 * the plan is drawn in the colours of its comparison, the Working Changes against the base the
 * head chose and names. The tools work on as before; what was deleted comes from the base and
 * cannot be hit.
 *
 * While it is shown, the core draws it before all others ({@link useShownPlans}, #667). Until a
 * floor plan that is not drawn yet is there, a hint says so in the place of an empty plan; it shows
 * all of the plan once that comes.
 */
export function FloorPlan({
  label,
  storey,
  savedViewId = null,
  storeys,
  inputCancelling,
  aids,
  onUserOriginChange,
  handleChange,
  onChanged,
  lineWeight,
  onLineWeightChange,
  selectionTargets,
  onSettingChange,
  paperScale,
  onPaperScaleChange,
  region = null,
  shownRegion,
  compare,
  onShowThread,
  branches,
  overlaid,
  seenBranches,
  onOverlaidChange,
  headPart,
}: {
  /** The name of the drawing; left out, the title of the floor plan of `storey`. */
  label?: string;
  storey: ProjectStorey;
  /** The Saved View the plan shows, by which searches, overlays and new walls go (#599, #593). */
  savedViewId?: string | null;
  storeys: readonly ProjectStorey[];
  inputCancelling: InputCancelling;
  aids: InputAids;
  onUserOriginChange: (userOrigin: ProjectPoint | null) => void;
  handleChange: ChangeHandler;
  onChanged: (state: ProjectState) => void;
  lineWeight: ViewportLineWeight;
  onLineWeightChange: (lineWeight: ViewportLineWeight) => void;
  selectionTargets: SelectionTargets;
  /**
   * Takes what the plan is drawn with from now on, for the Saved View or the floor plan View with
   * the ID given (#581, #583); the scene drawn with it comes with the state.
   */
  onSettingChange: (viewId: string, setting: SavedViewSetting) => Promise<void>;
  /** The paper scale of the tab, 1:`paperScale`, which the caller keeps while it is open (#193). */
  paperScale: number;
  onPaperScaleChange: (paperScale: number) => void;
  /** The part of the plan its Saved View shows (#584); `null` or left out, the whole plan. */
  region?: ViewRegion | null;
  /** Where the plan offers the part it shows now, for „Ausschnitt übernehmen“ (#584). */
  shownRegion: ShownRegion;
  /** The Compare Mode of the plan (#386), which the caller keeps for the tab. */
  compare: ViewCompare<CompareScene & Compared>;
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
  /** A further part at the end of the head, e.g. of the Saved View the tab shows (#581). */
  headPart?: ReactNode;
}) {
  const contract = useLayoutContract();
  const meshStore = useMeshStore();
  const openUntil = useTabLifetime();
  const scene = useProject((project) => planSceneOf(project, storey.id, savedViewId));
  const underlay = useProject((project) => sceneBelow(project, storey, savedViewId));
  const place = useProject((project) => planPlace(project, storey.id, savedViewId));
  const pending = useProject((project) => isPending(project, place));
  useShownPlans(useMemo(() => plansShownAt(place), [place]), false);
  const project = useProject(projectViews);
  const display = viewDisplayOf(project, storey.id, savedViewId, scene.penSetId, onSettingChange);
  const cancelInputSignal = useCancelInputSignal(inputCancelling);
  const [marquee, setMarquee] = useMarquee(storey.id);
  // The View of this Storey, whose View Overrides „Darstellung in dieser View…“ sets (#592).
  const view = project.views?.find(({ id }) => id === floorPlanViewId(project.views, storey.id));
  const openAppearance = useOpenViewAppearance();
  // The preview of an open AI Change Set (#223) on this Storey, as this view shows it (#593),
  // drawn over the plan.
  const aiPreview = useAiPreview();
  const proposal =
    (savedViewId === null
      ? aiPreview?.scenes.find((scene) => scene.storeyId === storey.id)
      : aiPreview?.viewScenes?.find(({ viewId }) => viewId === savedViewId)?.scene) ?? null;
  const tools = useTools({
    storeyId: storey.id,
    savedViewId,
    scene,
    cancelInputSignal,
    aids,
    onUserOriginChange,
    handleChange,
    storeys,
    onChanged,
    appearance: {
      open: (entityIds) => {
        if (view !== undefined) {
          openAppearance({ viewId: view.id, entityIds });
        }
      },
      impossible: view === undefined ? "Das Geschoss hat noch keine View im Projekt." : null,
    },
  });
  // The components a panel or an entry of the AI last moved the plan to (#347, #522).
  const [revealed, reveal] = useReveal((entityId) => placeOf(scene, entityId));
  useSelectionTarget(
    selectionTargets,
    storey.id,
    tools.selection,
    tools.within,
    reveal,
    savedViewId,
  );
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
  // The user origin and the Markierungsbereich, if set, in the preview of every tool. An
  // opening that reaches beyond its wall has no sign in the plan (ADR 0018).
  const preview = useMemo(
    (): readonly PreviewShape[] => [
      ...(userOrigin === null ? [] : [{ kind: "userOrigin", point: userOrigin } as const]),
      ...(marquee === null ? [] : [marqueeOutline(marquee.points)]),
      ...tools.preview,
    ],
    [userOrigin, marquee, tools.preview],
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
    options: paperScaleOptions(paperScale),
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
  // The region of the Saved View and the one shown (#584).
  const viewport = useRef<ViewportHandle>(null);
  useShownRegion(
    shownRegion,
    useCallback(() => viewport.current?.region() ?? null, []),
  );
  // The Compare Mode in the colours of the working environment.
  const viewportComparison = useViewportComparison(compare, aids.environment.compareColors);
  // The overlaid branches as thin lines under the plan (#392), and the branches to choose.
  const overlays = useOverlays({
    storeyId: storey.id,
    savedViewId,
    overlaid,
    seen: seenBranches,
  });
  // Where the last right click was on the screen, and where the context menu is open.
  const rightClick = useRef({ x: 0, y: 0 });
  const [menu, setMenu] = useState<{ x: number; y: number } | null>(null);
  // What the plan shows, for the bubbles of the Comment Threads (#388).
  const [camera, setCamera] = useState<ViewportCamera | null>(null);
  const showThread = useCallback(
    (threadId: string) => {
      onShowThread(threadId);
      contract.showPanel(COMMENTS_PANEL);
    },
    [onShowThread, contract],
  );

  return (
    <div className="floor-plan">
      <ViewHead>
        <CompareHead compare={compare} branches={branches} />
        <OverlayChoice
          branches={overlayBranches(branches, null)}
          overlaid={overlaid}
          colourOf={(branch) => branchColour(seenBranches, branch)}
          onChange={onOverlaidChange}
        />
        {headPart}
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
          ref={viewport}
          label={label ?? floorPlanTitle(storey)}
          scene={scene}
          pending={pending}
          planGeometryOf={meshStore.planGeometry}
          keep={{ until: openUntil }}
          underlay={underlay}
          overlays={overlays}
          preview={preview}
          keptPoints={tools.keptPoints}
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
          onLeave={tools.onLeave}
          onDrag={tools.onDrag}
          onScale={followScale}
          showAllSignal={showAllSignal}
          region={region === null ? null : viewportRegion(region)}
          reveal={revealed}
          onView={setCamera}
        />
        {pending && <ViewPending>Der Grundriss wird gezeichnet …</ViewPending>}
        <CommentBubbles
          storeyId={storey.id}
          savedViewId={savedViewId}
          camera={camera}
          onShow={showThread}
        />
        <div className="floor-plan-navigation">
          <button type="button" className="btn" title="Alles zeigen (Pos1)" onClick={showAll}>
            Alles zeigen
          </button>
          {region !== null && (
            <button
              type="button"
              className="btn"
              title="Ausschnitt der Saved View zeigen"
              onClick={() => viewport.current?.showRegion(viewportRegion(region))}
            >
              Ausschnitt zeigen
            </button>
          )}
          <ThinLinesSwitch
            thin={lineWeight === "thin"}
            onToggle={() => onLineWeightChange(lineWeight === "thin" ? "pen" : "thin")}
          />
          <ViewDisplay {...display} />
          {marquee !== null && (
            <button type="button" className="btn" onClick={() => setMarquee(null)}>
              Markierungsbereich entfernen
            </button>
          )}
        </div>
        <StoreySwitcher storeys={storeys} views={project.views} currentId={storey.id} />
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
