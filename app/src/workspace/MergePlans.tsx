import { useEffect, useMemo, useRef, useState } from "react";

import type {
  MergeModelScene,
  MergeScene,
  MergeScenes,
  MergeState,
  ProjectStorey,
  SceneMesh,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import {
  ModelViewportView,
  ViewportView,
  type ModelCamera,
  type ViewportCamera,
  type ViewportMarks,
} from "../viewport";
import "./MergePlans.css";

/** The scale of the plans before any of them showed all, as a new viewport has it. */
const DEFAULT_PIXELS_PER_METRE = 50;

/** One of the views of a merge: the target, the incoming branch or the result. */
type MergeSide = "target" | "incoming" | "result";

/** The choice of a view for 3D (#379); every other choice is the ID of a Storey. */
const THREE_D = "3d";

/** An answer of the core for the state `merge` of a merge, kept until the next answer. */
interface Kept<T> {
  readonly merge: MergeState;
  readonly data: T;
}

/**
 * The views of the tab „Merge“ (#368, ADR 0016), only to look at: the target and the incoming
 * branch after the answers so far, each coloured against the common state (green created,
 * yellow updated, red dashed deleted, grey once an answer confirmed it; taken back or not
 * taken a component stands as in the common state again), and the result once both steps are
 * done. In step 1 and 2 the two branches stand side by side as a splitscreen; once the result
 * is there it is the large view on the left, the two branches one above the other beside it
 * (#378). The button at the top right of each view shows it alone in the tab and back again,
 * as does Escape. At its top left each view chooses on its own what it shows (#379): the floor
 * plan of one of the Storeys `storeys`, at first the first of them, or 3D, all Storeys of its
 * state coloured the same way, deleted components red and translucent. The floor plans share
 * one view and the 3D views one camera: zooming or moving one moves all of the same kind. The
 * components `highlighted` are those of the current entry; each new `focus` moves all views
 * to the middle of its components. A click on a component goes to `onPick`. The core draws
 * them anew after every answer (`merge`), and only what a view shows: the floor plans of a
 * Storey and the 3D view of a side once one view asks for them, then from memory until the
 * next answer.
 */
export function MergePlans({
  merge,
  storeys,
  highlighted,
  focus,
  onPick,
}: {
  merge: MergeState;
  storeys: readonly ProjectStorey[];
  highlighted: ReadonlySet<string>;
  focus: { readonly entityIds: readonly string[]; readonly signal: number } | null;
  onPick: (entityId: string) => void;
}) {
  const backend = useBackend();
  const [chosen, setChosen] = useState<Record<MergeSide, string>>(() => {
    const first = storeys[0]?.id ?? "";
    return { target: first, incoming: first, result: first };
  });
  // The floor plans by Storey and the 3D views by side, each of the merge it was asked for.
  const [plans, setPlans] = useState<ReadonlyMap<string, Kept<MergeScenes>>>(() => new Map());
  const [models, setModels] = useState<ReadonlyMap<MergeSide, Kept<MergeModelScene | null>>>(
    () => new Map(),
  );
  const asked = useRef<{ merge: MergeState; keys: Set<string> }>({ merge, keys: new Set() });
  const [view, setView] = useState<ViewportCamera | null>(null);
  const [camera, setCamera] = useState<ModelCamera | null>(null);
  const [fullScreen, setFullScreen] = useState<MergeSide | null>(null);

  // The result first: once it is there it is the large view on the left.
  const present: MergeSide[] =
    merge.result === null ? ["target", "incoming"] : ["result", "target", "incoming"];
  const alone = present.includes(fullScreen as MergeSide) ? fullScreen : null;
  const shownSides = present.filter((side) => alone === null || side === alone);
  const planOf = (side: MergeSide): MergeScene | null =>
    chosen[side] === THREE_D ? null : (plans.get(chosen[side])?.data[side] ?? null);
  const modelOf = (side: MergeSide): MergeModelScene | null =>
    chosen[side] === THREE_D ? (models.get(side)?.data ?? null) : null;
  const latest = useRef({ merge, shownSides, planOf, modelOf, view, camera });
  latest.current = { merge, shownSides, planOf, modelOf, view, camera };

  // Only what the views shown need: the floor plans of their Storeys, the 3D views of sides.
  const wanted = [
    ...new Set(
      shownSides.map((side) =>
        chosen[side] === THREE_D ? `model:${side}` : `plan:${chosen[side]}`,
      ),
    ),
  ].join(" ");
  useEffect(() => {
    if (asked.current.merge !== merge) {
      asked.current = { merge, keys: new Set() };
    }
    const keys = asked.current.keys;
    for (const key of wanted.split(" ")) {
      if (key === "" || keys.has(key)) {
        continue;
      }
      keys.add(key);
      const [kind, id] = [key.slice(0, key.indexOf(":")), key.slice(key.indexOf(":") + 1)];
      if (kind === "plan") {
        void backend.mergeScene(id).then((result) => {
          if (result.status === "ok" && latest.current.merge === merge) {
            setPlans((before) => new Map(before).set(id, { merge, data: result.data }));
          }
        });
      } else {
        const side = id as MergeSide;
        void backend.mergeModelScene(side).then((result) => {
          if (result.status === "ok" && latest.current.merge === merge) {
            setModels((before) => new Map(before).set(side, { merge, data: result.data }));
          }
        });
      }
    }
  }, [backend, merge, wanted]);

  useEffect(() => {
    if (focus === null) {
      return;
    }
    const { shownSides, planOf, modelOf, view, camera } = latest.current;
    const plan = boxOf(
      shownSides.flatMap((side) => {
        const scene = planOf(side);
        return scene === null ? [] : [...scene.scene.meshes, ...scene.deletedMeshes];
      }),
      focus.entityIds,
    );
    if (plan !== null) {
      setView({
        centre: { x: (plan.min[0] + plan.max[0]) / 2, y: (plan.min[1] + plan.max[1]) / 2 },
        pixelsPerMetre: view?.pixelsPerMetre ?? DEFAULT_PIXELS_PER_METRE,
      });
    }
    const model = boxOf(
      shownSides.flatMap((side) => {
        const scene = modelOf(side);
        return scene === null ? [] : [...scene.scene.meshes, ...scene.deletedMeshes];
      }),
      focus.entityIds,
    );
    if (model !== null && camera !== null) {
      const middle = (axis: 0 | 1 | 2) => (model.min[axis] + model.max[axis]) / 2;
      setCamera({ ...camera, target: [middle(0), middle(1), middle(2)] });
    }
  }, [focus]);

  useEffect(() => {
    if (fullScreen === null) {
      return;
    }
    const back = (event: KeyboardEvent) => {
      if (event.key === "Escape") {
        setFullScreen(null);
      }
    };
    document.addEventListener("keydown", back);
    return () => document.removeEventListener("keydown", back);
  }, [fullScreen]);

  const highestFirst = [...storeys].sort((a, b) => b.elevation - a.elevation);
  const names: Record<MergeSide, string> = {
    result: "Ergebnis",
    target: `${merge.target} (Ziel)`,
    incoming: `${merge.source} (hereinkommend)`,
  };
  const arrangement = alone !== null ? "full" : merge.result === null ? "split" : "result";
  return (
    <div className="merge-plans">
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
            highlighted={highlighted}
            view={view}
            onView={setView}
            camera={camera}
            onCamera={setCamera}
            onPick={onPick}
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
 * `model` with the marks of its components once the core sent it; at the top right the button
 * that switches between `fullScreen` and the splitscreen.
 */
function MergePlan({
  name,
  storeys,
  choice,
  onChoose,
  plan,
  model,
  highlighted,
  view,
  onView,
  camera,
  onCamera,
  onPick,
  fullScreen,
  onFullScreen,
}: {
  name: string;
  storeys: readonly ProjectStorey[];
  choice: string;
  onChoose: (choice: string) => void;
  plan: MergeScene | null;
  model: MergeModelScene | null;
  highlighted: ReadonlySet<string>;
  view: ViewportCamera | null;
  onView: (view: ViewportCamera) => void;
  camera: ModelCamera | null;
  onCamera: (camera: ModelCamera) => void;
  onPick: (entityId: string) => void;
  fullScreen: boolean;
  onFullScreen: (on: boolean) => void;
}) {
  const planMarks = useMemo(
    (): ViewportMarks | null =>
      plan === null
        ? null
        : {
            marks: plan.marks,
            meshes: [...plan.scene.meshes, ...plan.deletedMeshes],
            outlines: [...plan.scene.outlines, ...plan.deletedOutlines],
          },
    [plan],
  );
  const modelMarks = useMemo(
    (): ViewportMarks | null =>
      model === null
        ? null
        : { marks: model.marks, meshes: [...model.scene.meshes, ...model.deletedMeshes] },
    [model],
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
          label={`Grundriss ${name}`}
          scene={plan.scene}
          marks={planMarks}
          highlighted={highlighted}
          pointerStyle="arrow"
          view={view}
          onView={onView}
          onPick={picked}
        />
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
 * The box around the meshes of the components `entityIds` among `meshes`, its corners in
 * project coordinates (metres); `null` if none of them has a mesh.
 */
function boxOf(
  meshes: readonly SceneMesh[],
  entityIds: readonly string[],
): { min: Point; max: Point } | null {
  const min: Point = [Infinity, Infinity, Infinity];
  const max: Point = [-Infinity, -Infinity, -Infinity];
  for (const mesh of meshes.filter(({ entityId }) => entityIds.includes(entityId))) {
    for (let index = 0; index + 2 < mesh.positions.length; index += 3) {
      for (const axis of [0, 1, 2] as const) {
        min[axis] = Math.min(min[axis], mesh.positions[index + axis]);
        max[axis] = Math.max(max[axis], mesh.positions[index + axis]);
      }
    }
  }
  return min[0] > max[0] ? null : { min, max };
}

/** A point in project coordinates (metres). */
type Point = [number, number, number];
