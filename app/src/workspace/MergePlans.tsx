import { useEffect, useMemo, useRef, useState } from "react";

import type {
  MergeScene,
  MergeScenes,
  MergeState,
  ProjectStorey,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { SymbolButton } from "../layout/SymbolButton";
import { ViewportView, type ViewportCamera, type ViewportMarks } from "../viewport";
import "./MergePlans.css";

/** The scale of the plans before any of them showed all, as a new viewport has it. */
const DEFAULT_PIXELS_PER_METRE = 50;

/** One of the views of a merge: the target, the incoming branch or the result. */
type MergeSide = "target" | "incoming" | "result";

/**
 * The floor plans of the tab „Merge“ (#368, ADR 0016), only to look at: the target and the
 * incoming branch after the answers so far, each coloured against the common state (green
 * created, yellow updated, red dashed deleted, grey once an answer confirmed it; taken back or
 * not taken a component stands as in the common state again), and the result once both steps
 * are done. In step 1 and 2 the two branches stand side by side as a splitscreen; once the
 * result is there it is the large view on the left, the two branches one above the other
 * beside it (#378). The button at the top right of each view shows it alone in the tab and
 * back again, as does Escape. They share one Storey, chosen with their own switcher, and one
 * view: zooming or moving one moves all. The components `highlighted` are those of the
 * current entry; each new `focus` moves all plans to the middle of its components. A click on
 * a component goes to `onPick`. The core draws them anew after every answer (`merge`).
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
  const [fullScreen, setFullScreen] = useState<MergeSide | null>(null);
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
  // The result first: once it is there it is the large view on the left.
  const sides: { key: MergeSide; name: string; side: MergeScene }[] =
    scenes === null
      ? []
      : [
          ...(scenes.result === null
            ? []
            : [{ key: "result" as const, name: "Ergebnis", side: scenes.result }]),
          { key: "target", name: `${merge.target} (Ziel)`, side: scenes.target },
          { key: "incoming", name: `${merge.source} (hereinkommend)`, side: scenes.incoming },
        ];
  const alone = sides.some(({ key }) => key === fullScreen) ? fullScreen : null;
  const arrangement =
    alone !== null ? "full" : scenes === null || scenes.result === null ? "split" : "result";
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
        <div className={`merge-plans-row merge-plans-row--${arrangement}`}>
          {sides
            .filter(({ key }) => alone === null || key === alone)
            .map(({ key, name, side }) => (
              <MergePlan
                key={key}
                name={name}
                side={side}
                highlighted={highlighted}
                view={view}
                onView={setView}
                onPick={onPick}
                fullScreen={alone === key}
                onFullScreen={(on) => setFullScreen(on ? key : null)}
              />
            ))}
        </div>
      )}
    </div>
  );
}

/**
 * One view of a merge, `name` e.g. „main (Ziel)“: its floor plan with the marks of its
 * components, the name at the top left and at the top right the button that switches between
 * `fullScreen` and the splitscreen.
 */
function MergePlan({
  name,
  side,
  highlighted,
  view,
  onView,
  onPick,
  fullScreen,
  onFullScreen,
}: {
  name: string;
  side: MergeScene;
  highlighted: ReadonlySet<string>;
  view: ViewportCamera | null;
  onView: (view: ViewportCamera) => void;
  onPick: (entityId: string) => void;
  fullScreen: boolean;
  onFullScreen: (on: boolean) => void;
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
    <div className="merge-plan" role="group" aria-label={name}>
      <ViewportView
        label={`Grundriss ${name}`}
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
      <div className="merge-plan-head">
        <span className="merge-plan-caption">{name}</span>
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
