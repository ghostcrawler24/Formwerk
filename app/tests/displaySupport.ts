import type {
  DisplayChange,
  ErrorMessage,
  ProjectState,
  Result,
  SavedViewSetting,
  StoreyScene,
} from "../src/backend/BackendClient";
import { LastState } from "../src/backend/DisplayChange";
import type { MockBackendClient } from "../src/backend/MockBackendClient";

/*
 * Another setting of a view answers only with what is drawn otherwise (#666). A test that asks the
 * mock directly, without the guard of the app, reads the state after it with these.
 */

/** `state` as the core sends it: the lists the mock leaves out where they are empty. */
export function complete(state: ProjectState): ProjectState {
  const of = (scene: StoreyScene): StoreyScene => ({
    ...scene,
    slabs: scene.slabs ?? [],
    openings: scene.openings ?? [],
    stairs: scene.stairs ?? [],
    penSetId: scene.penSetId ?? null,
  });
  return {
    ...state,
    scenes: state.scenes.map(of),
    viewScenes: state.viewScenes?.map(({ viewId, scene, sceneBelow }) => ({
      viewId,
      scene: of(scene),
      sceneBelow: sceneBelow == null ? undefined : of(sceneBelow),
    })),
    savedViews: state.savedViews ?? [],
    scenesBelow: state.scenesBelow?.map(({ storeyId, scene }) => ({ storeyId, scene: of(scene) })),
  };
}

/** The state of the project once `changed`, a setting of a view, is done, or its error. */
async function stateAfter(
  backend: MockBackendClient,
  changed: Promise<Result<DisplayChange, ErrorMessage>>,
): Promise<Result<ProjectState, ErrorMessage>> {
  const answer = await changed;
  return answer.status === "error" ? answer : backend.projectState();
}

/** Shows the view `id` with `settings`; the state after it. */
export const showView = (backend: MockBackendClient, id: string, settings: SavedViewSetting[]) =>
  stateAfter(backend, backend.changeSavedView(id, settings));

/** Shows in 3D what the Umbau-Filter `filterId` keeps; the state after it. */
export const showInModel = (backend: MockBackendClient, filterId: string) =>
  stateAfter(backend, backend.chooseRenovationFilter(filterId));

/** The state of the project in the data of an answer, alone or as `state` or `project`. */
function stateIn(data: unknown): ProjectState | null {
  if (typeof data !== "object" || data === null) {
    return null;
  }
  const { state, project } = data as { state?: unknown; project?: unknown };
  const found = "scenes" in data ? data : (state ?? project);
  return typeof found === "object" && found !== null && "scenes" in found
    ? (found as ProjectState)
    : null;
}

/**
 * Answers in their order with the whole state in the place of a {@link DisplayChange}, put into the
 * one before it as in the app, without asking the backend.
 */
export function wholeAnswers(): (
  answer: Result<unknown, ErrorMessage>,
) => Result<unknown, ErrorMessage> {
  const last = new LastState();
  return (answer) => {
    if (answer.status === "error" || typeof answer.data !== "object" || answer.data === null) {
      return answer;
    }
    if ("basedOn" in answer.data) {
      const state = last.after(answer.data as DisplayChange);
      if (state === null) {
        throw new Error("the change names something no answer before it had");
      }
      return { status: "ok", data: state };
    }
    const state = stateIn(answer.data);
    if (state !== null) {
      last.take(state);
    }
    return answer;
  };
}
