import { useEffect } from "react";

import type { ProjectState, ProjectStorey, ProjectView } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import { useProject } from "../project/ProjectContext";
import { useAiPreview } from "./AiOpenSet";
import { placeOf } from "./CommentBubbles";
import { useUndrawnComponents } from "./ComponentListSource";
import type { SelectionTargets } from "./SelectionTarget";
import "./StoreySwitcher.css";

/**
 * The ID of the floor plan View of the Storey `storeyId` among `views` (#577). A project from
 * before has none: the ID of the Storey stands for it, which stays as long as the Storey does.
 */
export function floorPlanViewId(
  views: readonly ProjectView[] | undefined,
  storeyId: string,
): string {
  const view = views?.find((view) => view.viewType === "floorPlan" && view.storeyId === storeyId);
  return view?.id ?? storeyId;
}

/** Id of the registration of the floor plan View `viewId` (see {@link floorPlanViewId}), its tab. */
export function floorPlanId(viewId: string): string {
  return `floor-plan:${viewId}`;
}

/**
 * The Storey switcher at the edge of a floor plan: the Storeys of the project, the highest
 * on top, the one of the plan (`currentId`) marked. A click opens the tab of the floor plan
 * of that Storey, the one of its View among `views`, through the layout contract and makes it
 * active, also a closed one.
 */
export function StoreySwitcher({
  storeys,
  views,
  currentId,
}: {
  storeys: readonly ProjectStorey[];
  views: readonly ProjectView[] | undefined;
  currentId: string;
}) {
  const { openTab } = useLayoutContract();
  const highestFirst = [...storeys].sort((a, b) => b.elevation - a.elevation);
  return (
    <nav className="storey-switcher" aria-label="Geschoss wechseln">
      {highestFirst.map((storey) => (
        <button
          key={storey.id}
          type="button"
          className="storey-switcher-item"
          title={storey.name}
          aria-current={storey.id === currentId ? "true" : undefined}
          onClick={() => openTab(floorPlanId(floorPlanViewId(views, storey.id)))}
        >
          {storey.name}
        </button>
      ))}
    </nav>
  );
}

/**
 * Lets `targets` show a component of another Storey than the floor plan shown on the floor
 * plan of its Storey (Story 42, {@link SelectionTargets.show}): its Storey is the one whose
 * scene has it, or for one no view draws (#554) that of the Bauteil-Liste, or else
 * that of the preview of an open AI Change Set, which alone has a component a proposal would
 * create (#522), and its floor plan opens like a click in the {@link StoreySwitcher}. It shows
 * nothing itself.
 */
export function StoreySwitching({ targets }: { targets: SelectionTargets }): null {
  const scenes = useProject(scenesOf);
  const views = useProject(viewsOf);
  const { openTab } = useLayoutContract();
  const undrawn = useUndrawnComponents();
  const preview = useAiPreview();
  useEffect(
    () =>
      targets.switchStoreysWith({
        storeyOf: (entityId) =>
          [...scenes, ...(preview?.scenes ?? [])].find(
            (scene) => placeOf(scene, entityId) !== null,
          )?.storeyId ??
          undrawn.get(entityId) ??
          null,
        showFloorPlan: (storeyId) => openTab(floorPlanId(floorPlanViewId(views, storeyId))),
      }),
    [targets, scenes, views, undrawn, preview, openTab],
  );
  return null;
}

const scenesOf = (project: ProjectState) => project.scenes;
const viewsOf = (project: ProjectState) => project.views;
