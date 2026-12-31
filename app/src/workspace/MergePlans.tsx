import { useEffect, useMemo, useRef, useState } from "react";

import type {
  ErrorMessage,
  MergeModelScene,
  MergeScene,
  MergeSceneSide,
  MergeScenes,
  MergeState,
  ProjectStorey,
  Result,
  SceneMesh,
} from "../backend/BackendClient";
import { useBackend, useMeshStore, useWithMeshes } from "../backend/BackendContext";
import { keysOfMeshes, keysOfPlans, type MeshStore } from "../backend/MeshStore";
import { useTabLifetime } from "../layout/contract";
import { SymbolButton } from "../layout/SymbolButton";
import { useAnswerEffect } from "../project/ProjectContext";
import {
  ModelViewportView,
  ViewportView,
  type ModelCamera,
  type ViewportCamera,
  type ViewportCompareColours,
  type ViewportMarks,
  type ViewportModelMarks,
} from "../viewport";
import "./MergePlans.css";

/** The scale of the plans before any of them showed all, as a new viewport has it. */
const DEFAULT_PIXELS_PER_METRE = 50;

/** The choice of a view for 3D (#379); every other choice is the ID of a Storey. */
const THREE_D = "3d";

/** What a view shown needs of the core: the floor plans of a Storey or the 3D view of a side. */
type Wanted =
  | { readonly kind: "plan"; readonly storeyId: string }
  | { readonly kind: "model"; readonly side: MergeSceneSide };

/** The same text for the same {@link Wanted}, to ask for each only once per answer. */
function wantedKey(wanted: Wanted): string {
  return wanted.kind === "plan" ? `plan ${wanted.storeyId}` : `model ${wanted.side}`;
}

/** What the view of `side` needs that chose `choice`. */
function wantedOf(side: MergeSceneSide, choice: string): Wanted {
  return choice === THREE_D ? { kind: "model", side } : { kind: "plan", storeyId: choice };
}

/** An answer of the core for the state `merge` of a merge, kept until the next answer. */
interface Kept<T> {
  readonly merge: MergeState;
  readonly data: T;
}

/** The answers of the core: the floor plans by Storey and the 3D views by side. */
interface Answers {
  readonly plans: ReadonlyMap<string, Kept<MergeScenes>>;
  readonly models: ReadonlyMap<MergeSceneSide, Kept<MergeModelScene | null>>;
}

/** Before the first answer. */
const NO_ANSWERS: Answers = { plans: new Map(), models: new Map() };

/**
 * The views of the tab „Merge“ (#368, ADR 0016), only to look at: the target and the incoming
 * branch after the answers so far, each coloured against the common state in the diff palette
 * `compareColors` of the Compare Mode (added, changed, deleted dashed, unchanged once an answer
 * confirmed it; taken back or not taken a component stands as in the common state again), and the result once both steps are
 * done. In step 1 and 2 the two branches stand side by side as a splitscreen; once the result
 * is there it is the large view on the left, the two branches one above the other beside it
 * (#378). The button at the top right of each view shows it alone in the tab and back again,
 * as does Escape within the tab. At its top left each view chooses on its own what it shows
 * (#379): the floor plan of one of the Storeys `storeys`, at first that of `storeyId` (the floor
 * plan shown last in the workspace), else the Erdgeschoss or the lowest, or 3D, all Storeys of its
 * state coloured the same way, deleted components translucent. The floor plans share
 * one view and the 3D views one camera: zooming or moving one moves all of the same kind. The
 * components `highlighted` are those of the current entry; each new `focus` moves all views
 * to the middle of its components. A click on a component goes to `onPick`. The core draws
 * them anew after every answer (`merge`), and only what a view shows: the floor plans of a
 * Storey and the 3D view of a side once one view asks for them, then from memory until the
 * next answer; it shows them once the mesh store has their triangles or meshes (#622, #662). If the
 * core gives none, the view says why; then, and if they cannot be fetched, the next state of the
 * project asks again.
 */
export function MergePlans({
  merge,
  storeys,
  storeyId,
  highlighted,
  focus,
  onPick,
  compareColors,
}: {
  merge: MergeState;
  storeys: readonly ProjectStorey[];
  storeyId: string | null;
  highlighted: ReadonlySet<string>;
  focus: { readonly entityIds: readonly string[]; readonly signal: number } | null;
  onPick: (entityId: string) => void;
  compareColors: ViewportCompareColours;
}) {
  const backend = useBackend();
  const meshStore = useMeshStore();
  const [chosen, setChosen] = useState<Record<MergeSceneSide, string>>(() => {
    const first = startStorey(storeys, storeyId);
    return { target: first, incoming: first, result: first };
  });
  // The floor plans by Storey and the 3D views by side, each of the merge it was asked for.
  const [answers, setAnswers] = useState(NO_ANSWERS);
  // Why the core gave no answer, by the {@link wantedKey}, of the merge it was asked for.
  const [refusals, setRefusals] = useState<ReadonlyMap<string, Kept<string>>>(() => new Map());
  const asked = useRef<{ merge: MergeState; keys: Set<string> }>({ merge, keys: new Set() });
  const [view, setView] = useState<ViewportCamera | null>(null);
  const [camera, setCamera] = useState<ModelCamera | null>(null);
  const [fullScreen, setFullScreen] = useState<MergeSceneSide | null>(null);

  // The result first: once it is there it is the large view on the left.
  const present: MergeSceneSide[] =
    merge.result === null ? ["target", "incoming"] : ["result", "target", "incoming"];
  const alone = fullScreen !== null && present.includes(fullScreen) ? fullScreen : null;
  const shownSides = present.filter((side) => alone === null || side === alone);

  // Only what the views shown need: the floor plans of their Storeys, the 3D views of sides.
  const wanted = shownSides.map((side) => wantedOf(side, chosen[side]));
  // Stands for `wanted`, which is new with every render.
  const wantedKeys = wanted.map(wantedKey).join(" ");
  const failed = useAnswerEffect([], (failed) => {
    if (asked.current.merge !== merge) {
      asked.current = { merge, keys: new Set() };
    }
    const keys = asked.current.keys;
    // Takes the answer to what `key` names, unless the merge has gone on.
    const take = <T,>(
      key: string,
      result: Result<T, ErrorMessage>,
      keep: (before: Answers, answer: Kept<T>) => Answers,
    ) => {
      if (latest.current.merge !== merge) {
        return;
      }
      if (result.status === "ok") {
        setAnswers((before) => keep(before, { merge, data: result.data }));
        setRefusals((before) => without(before, key));
      } else {
        setRefusals((before) => new Map(before).set(key, { merge, data: result.error.message }));
        keys.delete(key);
        failed();
      }
    };
    for (const item of wanted) {
      const key = wantedKey(item);
      if (keys.has(key)) {
        continue;
      }
      keys.add(key);
      if (item.kind === "plan") {
        const { storeyId } = item;
        void backend.mergeScene(storeyId).then((result) =>
          take(key, result, ({ plans, models }, answer) => ({
            plans: new Map(plans).set(storeyId, answer),
            models,
          })),
        );
      } else {
        const { side } = item;
        void backend.mergeModelScene(side).then((result) =>
          take(key, result, ({ plans, models }, answer) => ({
            plans,
            models: new Map(models).set(side, answer),
          })),
        );
      }
    }
  }, [backend, merge, wantedKeys]);
  const shown = useWithMeshes(answers, keysOf, NO_ANSWERS, (missing) => {
    // Without the answers whose meshes are missing, which would keep every later one from being
    // shown; the next state asks for them again.
    setAnswers((now) => (now === missing ? latest.current.shown : now));
    asked.current.keys.clear();
    failed();
  });
  const { plans, models } = shown;
  const planOf = (side: MergeSceneSide): MergeScene | null =>
    chosen[side] === THREE_D ? null : (plans.get(chosen[side])?.data[side] ?? null);
  const modelOf = (side: MergeSceneSide): MergeModelScene | null =>
    chosen[side] === THREE_D ? (models.get(side)?.data ?? null) : null;
  const latest = useRef({ merge, shown, shownSides, planOf, modelOf, view, camera });
  latest.current = { merge, shown, shownSides, planOf, modelOf, view, camera };
  const refusalOf = (side: MergeSceneSide): string | null => {
    const refusal = refusals.get(wantedKey(wantedOf(side, chosen[side])));
    return refusal?.merge === merge ? refusal.data : null;
  };

  useEffect(() => {
    if (focus === null) {
      return;
    }
    const { shownSides, planOf, modelOf, view, camera } = latest.current;
    const plan = boxAround(
      shownSides.flatMap((side) => {
        const scene = planOf(side);
        return scene === null
          ? []
          : [...scene.scene.outlines, ...scene.deletedOutlines]
              .filter(({ entityId }) => focus.entityIds.includes(entityId))
              .flatMap(({ points }) => points.map(([x, y]): Point => [x, y, 0]));
      }),
    );
    if (plan !== null) {
      setView({
        centre: { x: (plan.min[0] + plan.max[0]) / 2, y: (plan.min[1] + plan.max[1]) / 2 },
        pixelsPerMetre: view?.pixelsPerMetre ?? DEFAULT_PIXELS_PER_METRE,
      });
    }
    const model = boxAround(
      shownSides.flatMap((side) => {
        const scene = modelOf(side);
        return scene === null
          ? []
          : [...scene.scene.meshes, ...scene.deletedMeshes]
              .filter(({ entityId }) => focus.entityIds.includes(entityId))
              .flatMap((mesh) => cornersOf(mesh, meshStore));
      }),
    );
    if (model !== null && camera !== null) {
      const middle = (axis: 0 | 1 | 2) => (model.min[axis] + model.max[axis]) / 2;
      setCamera({ ...camera, target: [middle(0), middle(1), middle(2)] });
    }
  }, [focus]);

  // Escape ends the full screen only from within the tab, unless something in it handled it
  // already, and goes no further.
  const onKeyDown = (event: React.KeyboardEvent) => {
    if (event.key === "Escape" && alone !== null && !event.defaultPrevented) {
      setFullScreen(null);
      event.preventDefault();
      event.stopPropagation();
    }
  };

  const highestFirst = [...storeys].sort((a, b) => b.elevation - a.elevation);
  const names: Record<MergeSceneSide, string> = {
    result: "Ergebnis",
    target: `${merge.target} (Ziel)`,
    incoming: `${merge.source} (hereinkommend)`,
  };
  const arrangement = alone !== null ? "full" : merge.result === null ? "split" : "result";
  return (
    // Focusable, so that a click into a view brings the focus, and with it Escape, into the tab.
    <div className="merge-plans" tabIndex={-1} onKeyDown={onKeyDown}>
      <div className={`merge-plans-row merge-plans-row--${arrangement}`}>
        {shownSides.map((side) => (
          <MergePlan
            key={side}
            name={names[side]}
            storeys={highestFirst}
            choice={chosen[side]}
            onChoose={(choice) => setChosen((before) => ({ ...before, [side]: choice }))}
            plan={planOf(side)}
            model={modelOf(side)}
            refusal={refusalOf(side)}
            highlighted={highlighted}
            view={view}
            onView={setView}
            camera={camera}
            onCamera={setCamera}
            onPick={onPick}
            compareColors={compareColors}
            fullScreen={alone === side}
            onFullScreen={(on) => setFullScreen(on ? side : null)}
          />
        ))}
      </div>
    </div>
  );
}

/**
 * One view of a merge, `name` e.g. „main (Ziel)“: at its top left the choice of what it shows
 * (#379), a Storey of `storeys` or 3D, and its name; the floor plan `plan` or the 3D view
 * `model` with the marks of its components once the core sent it, or why it did not (`refusal`); at
 * the top right the button that switches between `fullScreen` and the splitscreen.
 */
function MergePlan({
  name,
  storeys,
  choice,
  onChoose,
  plan,
  model,
  refusal,
  highlighted,
  view,
  onView,
  camera,
  onCamera,
  onPick,
  compareColors,
  fullScreen,
  onFullScreen,
}: {
  name: string;
  storeys: readonly ProjectStorey[];
  choice: string;
  onChoose: (choice: string) => void;
  plan: MergeScene | null;
  model: MergeModelScene | null;
  refusal: string | null;
  highlighted: ReadonlySet<string>;
  view: ViewportCamera | null;
  onView: (view: ViewportCamera) => void;
  camera: ModelCamera | null;
  onCamera: (camera: ModelCamera) => void;
  onPick: (entityId: string) => void;
  compareColors: ViewportCompareColours;
  fullScreen: boolean;
  onFullScreen: (on: boolean) => void;
}) {
  const meshStore = useMeshStore();
  const openUntil = useTabLifetime();
  const planMarks = useMemo(
    (): ViewportMarks | null =>
      plan === null
        ? null
        : {
            colours: compareColors,
            marks: plan.marks,
            outlines: [...plan.scene.outlines, ...plan.deletedOutlines],
            planKeys: [...(plan.scene.planKeys ?? []), ...(plan.deletedPlanKeys ?? [])],
          },
    [plan, compareColors],
  );
  const modelMarks = useMemo(
    (): ViewportModelMarks | null =>
      model === null
        ? null
        : {
            colours: compareColors,
            marks: model.marks,
            meshes: [...model.scene.meshes, ...model.deletedMeshes],
          },
    [model, compareColors],
  );
  const picked = (entityId: string | null) => {
    if (entityId !== null) {
      onPick(entityId);
    }
  };
  return (
    <div className="merge-plan" role="group" aria-label={name}>
      {choice === THREE_D ? (
        model === null ? null : (
          <ModelViewportView
            label={`3D ${name}`}
            scene={model.scene}
            geometryOf={meshStore.geometry}
            marks={modelMarks}
            highlighted={highlighted}
            pointerStyle="arrow"
            camera={camera}
            onCamera={onCamera}
            onPick={picked}
          />
        )
      ) : plan === null ? null : (
        <ViewportView
          // Each Storey has buffers of its own, which stay while another one is shown.
          key={choice}
          label={`Grundriss ${name}`}
          scene={plan.scene}
          planGeometryOf={meshStore.planGeometry}
          keep={{ until: openUntil, as: `${choice} ${name}` }}
          marks={planMarks}
          highlighted={highlighted}
          pointerStyle="arrow"
          view={view}
          onView={onView}
          onPick={picked}
        />
      )}
      {refusal === null ? null : (
        <p className="merge-plan-refusal" role="alert">
          {refusal}
        </p>
      )}
      <div className="merge-plan-head">
        <div className="merge-plan-title">
          <select
            className="field-input merge-plan-view"
            aria-label="Ansicht"
            title="Ansicht: Grundriss eines Geschosses oder 3D"
            value={choice}
            onChange={(event) => onChoose(event.target.value)}
          >
            {storeys.map((storey) => (
              <option key={storey.id} value={storey.id}>
                {storey.name}
              </option>
            ))}
            <option value={THREE_D}>3D</option>
          </select>
          <span className="merge-plan-caption">{name}</span>
        </div>
        <SymbolButton
          icon={fullScreen ? "split-screen" : "full-screen"}
          name={fullScreen ? "Splitscreen" : "Vollbild"}
          size={16}
          className="btn merge-plan-full"
          onClick={() => onFullScreen(!fullScreen)}
        />
      </div>
    </div>
  );
}

/**
 * The Storey a view shows at first: `storeyId` if the project has it, else the Erdgeschoss
 * (elevation 0) or the lowest Storey; `""` without any.
 */
function startStorey(storeys: readonly ProjectStorey[], storeyId: string | null): string {
  const shown = storeys.find((storey) => storey.id === storeyId);
  const lowestFirst = [...storeys].sort((a, b) => a.elevation - b.elevation);
  return (shown ?? lowestFirst.find((storey) => storey.elevation === 0) ?? lowestFirst[0])?.id ?? "";
}

/** `map` without `key`; the same map if it has none. */
function without<T>(map: ReadonlyMap<string, T>, key: string): ReadonlyMap<string, T> {
  return map.has(key) ? new Map([...map].filter(([other]) => other !== key)) : map;
}

/**
 * The keys of what `answers` show, with the deleted components: the triangles of the floor plans
 * and the meshes of the 3D views.
 */
function keysOf({ plans, models }: Answers): Iterable<string> {
  const sides = [...plans.values()]
    .flatMap(({ data }) => [data.target, data.incoming, data.result])
    .filter((side) => side !== null);
  const inThreeD = [...models.values()].map(({ data }) => data).filter((side) => side !== null);
  return [
    ...keysOfPlans(...sides.flatMap((side) => [side.scene.planKeys, side.deletedPlanKeys])),
    ...keysOfMeshes(...inThreeD.flatMap((side) => [side.scene.meshes, side.deletedMeshes])),
  ];
}

/** The box around `points`, by its corners; `null` without any. */
function boxAround(points: readonly Point[]): { min: Point; max: Point } | null {
  if (points.length === 0) {
    return null;
  }
  const min: Point = [Infinity, Infinity, Infinity];
  const max: Point = [-Infinity, -Infinity, -Infinity];
  for (const point of points) {
    for (const axis of [0, 1, 2] as const) {
      min[axis] = Math.min(min[axis], point[axis]);
      max[axis] = Math.max(max[axis], point[axis]);
    }
  }
  return { min, max };
}

/** The corners of `mesh`, as far as `meshStore` has its geometry. */
function cornersOf({ meshKey }: SceneMesh, meshStore: MeshStore): Point[] {
  const positions = meshStore.geometry(meshKey)?.positions ?? [];
  return Array.from({ length: Math.floor(positions.length / 3) }, (_, index): Point => [
    positions[3 * index],
    positions[3 * index + 1],
    positions[3 * index + 2],
  ]);
}

/** A point in project coordinates (metres). */
type Point = [number, number, number];
