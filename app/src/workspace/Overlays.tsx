import { useEffect, useMemo, useState } from "react";

import type { ModelBranch, StoreyScene } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { ViewportOverlay } from "../viewport";
import { branchColour } from "./BranchViews";
import "./Overlays.css";

/**
 * The Model Branches a view can overlay (#392): those with a commit, bar `own`, the branch the
 * view shows (`null`: the current one), by name. Read anew with every new `reload`.
 */
export function useOverlayBranches(own: string | null, reload: unknown): readonly string[] {
  const backend = useBackend();
  const [branches, setBranches] = useState<readonly ModelBranch[]>([]);
  useEffect(() => {
    let current = true;
    void backend.branches().then((result) => {
      if (current && result.status === "ok") {
        setBranches(result.data);
      }
    });
    return () => {
      current = false;
    };
  }, [backend, reload]);
  return useMemo(() => {
    const shown = own ?? branches.find((branch) => branch.current)?.name ?? null;
    return branches
      .filter((branch) => branch.commitId !== null && branch.name !== shown)
      .map((branch) => branch.name)
      .sort((a, b) => a.localeCompare(b));
  }, [branches, own]);
}

/**
 * The floor plans of the Storey `storeyId` on the branches `overlaid`, as the overlays of a
 * viewport, each in the colour of its branch (see {@link branchColour} with `seen`): from the
 * state of the last commit of the branch (`branchScene`, no checkout), anew with every new
 * `reload`. A branch the core gives no plan for, e.g. one without that Storey, draws nothing.
 */
export function useOverlays({
  storeyId,
  overlaid,
  seen,
  reload,
}: {
  storeyId: string;
  overlaid: readonly string[];
  seen: readonly string[];
  reload: unknown;
}): readonly ViewportOverlay[] {
  const backend = useBackend();
  const [scenes, setScenes] = useState<ReadonlyMap<string, StoreyScene>>(() => new Map());
  const wanted = overlaid.join("\n");
  useEffect(() => {
    let current = true;
    const branches = wanted === "" ? [] : wanted.split("\n");
    void Promise.all(
      branches.map(async (branch) => {
        const result = await backend.branchScene(branch, storeyId);
        return [branch, result.status === "ok" ? result.data : null] as const;
      }),
    ).then((answers) => {
      if (current) {
        setScenes(
          new Map(
            answers.flatMap(([branch, scene]) => (scene === null ? [] : [[branch, scene] as const])),
          ),
        );
      }
    });
    return () => {
      current = false;
    };
  }, [backend, storeyId, wanted, reload]);
  return useMemo(
    () =>
      overlaid.flatMap((branch): ViewportOverlay[] => {
        const scene = scenes.get(branch);
        return scene === undefined
          ? []
          : [
              {
                id: branch,
                colour: branchColour(seen, branch),
                meshes: scene.meshes,
                outlines: scene.outlines,
              },
            ];
      }),
    [overlaid, scenes, seen],
  );
}

/**
 * The choice „Überlagern“ in the head of a view (#392): each of `branches` as a box with a
 * swatch in the colour of its branch (`colourOf`); `overlaid` are ticked, another tick or
 * untick goes to `onChange` with the new list in the order they were ticked. Without a branch
 * to choose it shows nothing.
 */
export function OverlayChoice({
  branches,
  overlaid,
  colourOf,
  onChange,
}: {
  branches: readonly string[];
  overlaid: readonly string[];
  colourOf: (branch: string) => string;
  onChange: (overlaid: readonly string[]) => void;
}) {
  if (branches.length === 0) {
    return null;
  }
  return (
    <div className="overlay-choice" role="group" aria-label="Überlagern">
      <span className="overlay-choice-title" aria-hidden="true">
        Überlagern
      </span>
      {branches.map((branch) => (
        <label key={branch} className="overlay-choice-entry">
          <input
            type="checkbox"
            checked={overlaid.includes(branch)}
            onChange={(event) =>
              onChange(
                event.target.checked
                  ? [...overlaid, branch]
                  : overlaid.filter((other) => other !== branch),
              )
            }
          />
          <span
            className="overlay-choice-swatch"
            style={{ background: colourOf(branch) }}
            aria-hidden="true"
          />
          {branch}
        </label>
      ))}
    </div>
  );
}
