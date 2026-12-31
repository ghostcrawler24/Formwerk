import { useMemo, useRef, useState } from "react";

import type { ModelBranch, StoreyScene } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAnswerEffect, useProject } from "../project/ProjectContext";
import type { ViewportOverlay } from "../viewport";
import { branchColour } from "./BranchViews";
import "./Overlays.css";

/**
 * The Model Branches a view can overlay (#392): those of `branches` with a commit, bar `own`, the
 * branch the view shows (`null`: the current one), by name.
 */
export function overlayBranches(branches: readonly ModelBranch[], own: string | null): string[] {
  const shown = own ?? branches.find((branch) => branch.current)?.name ?? null;
  return branches
    .filter((branch) => branch.commitId !== null && branch.name !== shown)
    .map((branch) => branch.name)
    .sort((a, b) => a.localeCompare(b));
}

/**
 * The floor plans of the Storey `storeyId` on the branches `overlaid`, as the overlays of a
 * viewport, each in the colour of its branch (see {@link branchColour} with `seen`): from the
 * state of the last commit of the branch (`branchScene`, no checkout), anew whenever that
 * may be another one; over the plan of a Saved View (`savedViewId`) as that is shown (#599). A
 * branch the core gives no plan for, e.g. one without that Storey, draws nothing, and the next
 * state asks again for it alone.
 */
export function useOverlays({
  storeyId,
  savedViewId = null,
  overlaid,
  seen,
}: {
  storeyId: string;
  savedViewId?: string | null;
  overlaid: readonly string[];
  seen: readonly string[];
}): readonly ViewportOverlay[] {
  const backend = useBackend();
  const [scenes, setScenes] = useState<ReadonlyMap<string, StoreyScene>>(() => new Map());
  const wanted = overlaid.join("\n");
  // With what the Saved View is shown, also after „Speichern“ is undone.
  const shown = useProject(
    (project) => project.savedViews?.find(({ id }) => id === savedViewId)?.shown,
  );
  /** The branches the core gave no plan for. */
  const missing = useRef<readonly string[]>([]);
  useAnswerEffect(
    ["repository"],
    (failed, again) => {
      let current = true;
      const all = wanted === "" ? [] : wanted.split("\n");
      const branches = again ? missing.current : all;
      void Promise.all(
        branches.map(async (branch) => {
          const result = await backend.branchScene(branch, storeyId, savedViewId);
          return [branch, result.status === "ok" ? result.data : null] as const;
        }),
      ).then((answers) => {
        if (current) {
          const found = answers.flatMap(([branch, scene]) =>
            scene === null ? [] : [[branch, scene] as const],
          );
          if (!again || found.length > 0) {
            setScenes((before) => new Map([...(again ? before : []), ...found]));
          }
          missing.current = answers.flatMap(([branch, scene]) => (scene === null ? [branch] : []));
          if (missing.current.length > 0) {
            failed();
          }
        }
      });
      return () => {
        current = false;
      };
    },
    [backend, storeyId, savedViewId, shown, wanted],
  );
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
                outlines: scene.outlines,
                planKeys: scene.planKeys,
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
