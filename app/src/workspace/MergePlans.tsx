import { useEffect, useMemo, useRef, useState } from "react";

import type {
  MergeScene,
  MergeScenes,
  MergeState,
  ProjectStorey,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { ViewportView, type ViewportCamera, type ViewportMarks } from "../viewport";
import "./MergePlans.css";

/** The scale of the plans before any of them showed all, as a new viewport has it. */
const DEFAULT_PIXELS_PER_METRE = 50;

/**
 * The three floor plans of the tab „Merge“ (#368, ADR 0016), side by side and only to look
 * at: the target and the incoming branch after the answers so far, each coloured against the
 * common state (green created, yellow updated, red dashed deleted, grey once an answer
 * confirmed it; taken back or not taken a component stands as in the common state again), and
 * the result once both steps are done. They share one Storey, chosen with their own switcher,
 * and one view: zooming or moving one moves all. The components `highlighted` are those of
 * the current entry; each new `focus` moves all three plans to the middle of its components.
 * A click on a component goes to `onPick`. The core draws them anew after every answer
 * (`merge`).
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
  const [storeyId, setStoreyId] = useState(() => storeys[0]?.id ?? "");
  const [scenes, setScenes] = useState<MergeScenes | null>(null);
  const [view, setView] = useState<ViewportCamera | null>(null);
  const latest = useRef({ scenes, view });
  latest.current = { scenes, view };

  useEffect(() => {
    let current = true;
    void backend.mergeScene(storeyId).then((result) => {
      if (current && result.status === "ok") {
        setScenes(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, merge, storeyId]);

  useEffect(() => {
    const { scenes, view } = latest.current;
    const centre = scenes === null || focus === null ? null : centreOf(scenes, focus.entityIds);
    if (centre !== null) {
      setView({ centre, pixelsPerMetre: view?.pixelsPerMetre ?? DEFAULT_PIXELS_PER_METRE });
    }
  }, [focus]);

  const highestFirst = [...storeys].sort((a, b) => b.elevation - a.elevation);
  const plan = (label: string, side: MergeScene) => (
    <MergePlan
      label={label}
      side={side}
      highlighted={highlighted}
      view={view}
      onView={setView}
      onPick={onPick}
    />
  );
  return (
    <div className="merge-plans">
      <nav className="merge-plans-storeys" aria-label="Geschoss der Grundrisse">
        {highestFirst.map((storey) => (
          <button
            key={storey.id}
            type="button"
            className="merge-plans-storey"
            aria-current={storey.id === storeyId ? "true" : undefined}
            onClick={() => setStoreyId(storey.id)}
          >
            {storey.name}
          </button>
        ))}
      </nav>
      {scenes === null ? null : (
        <div className="merge-plans-row">
          {plan(`Grundriss ${merge.target} (Ziel)`, scenes.target)}
          {plan(`Grundriss ${merge.source} (hereinkommend)`, scenes.incoming)}
          {scenes.result === null ? (
            <div className="merge-plan merge-plan-waiting">
              <p>Das Ergebnis erscheint, wenn Schritt 1 und Schritt 2 fertig sind.</p>
            </div>
          ) : (
            plan("Grundriss Ergebnis", scenes.result)
          )}
        </div>
      )}
    </div>
  );
}

/** One floor plan of a merge, with the marks of its components. */
function MergePlan({
  label,
  side,
  highlighted,
  view,
  onView,
  onPick,
}: {
  label: string;
  side: MergeScene;
  highlighted: ReadonlySet<string>;
  view: ViewportCamera | null;
  onView: (view: ViewportCamera) => void;
  onPick: (entityId: string) => void;
}) {
  const marks = useMemo(
    (): ViewportMarks => ({
      marks: side.marks,
      meshes: [...side.scene.meshes, ...side.deletedMeshes],
      outlines: [...side.scene.outlines, ...side.deletedOutlines],
    }),
    [side],
  );
  return (
    <div className="merge-plan">
      <ViewportView
        label={label}
        scene={side.scene}
        marks={marks}
        highlighted={highlighted}
        pointerStyle="arrow"
        view={view}
        onView={onView}
        onPick={(entityId) => {
          if (entityId !== null) {
            onPick(entityId);
          }
        }}
      />
      <span className="merge-plan-caption">{label.replace(/^Grundriss /, "")}</span>
    </div>
  );
}

/** The middle of the components `entityIds` in any of the plans, from above; `null` if none has a mesh. */
function centreOf(
  scenes: MergeScenes,
  entityIds: readonly string[],
): { x: number; y: number } | null {
  const sides = [scenes.target, scenes.incoming, ...(scenes.result === null ? [] : [scenes.result])];
  const meshes = sides
    .flatMap((side) => [...side.scene.meshes, ...side.deletedMeshes])
    .filter((mesh) => entityIds.includes(mesh.entityId));
  let [minX, minY, maxX, maxY] = [Infinity, Infinity, -Infinity, -Infinity];
  for (const mesh of meshes) {
    for (let index = 0; index + 1 < mesh.positions.length; index += 3) {
      minX = Math.min(minX, mesh.positions[index]);
      maxX = Math.max(maxX, mesh.positions[index]);
      minY = Math.min(minY, mesh.positions[index + 1]);
      maxY = Math.max(maxY, mesh.positions[index + 1]);
    }
  }
  return minX > maxX ? null : { x: (minX + maxX) / 2, y: (minY + maxY) / 2 };
}
