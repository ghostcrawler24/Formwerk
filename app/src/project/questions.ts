import type {
  CadAttributeList,
  CommentThread,
  ComponentEntry,
  ModelBranch,
  ParameterDefinition,
} from "../backend/BackendClient";
import type { Question } from "./ProjectStore";

/*
 * The questions to the core that more than one part of the UI asks, for `useLoad` (#628): each is
 * asked once per state, however many need the answer.
 */

/** The Bauteil-Liste of the project. */
export const COMPONENT_LIST: Question<ComponentEntry[]> = {
  key: "componentList",
  of: ["components"],
  keep: true,
  ask: (backend) => backend.componentList(),
};

/** The CAD Attributes of the project. */
export const CAD_ATTRIBUTES: Question<CadAttributeList[]> = {
  key: "cadAttributes",
  of: ["attributes"],
  ask: (backend) => backend.cadAttributes(),
};

/** The Comment Threads of the project. */
export const COMMENT_THREADS: Question<CommentThread[]> = {
  key: "commentThreads",
  of: ["comments"],
  ask: (backend) => backend.commentThreads(),
};

/** The Model Branches of the project. */
export const BRANCHES: Question<ModelBranch[]> = {
  key: "branches",
  of: ["repository"],
  ask: (backend) => backend.branches(),
};

/** Whether the Remote of the project lies on GitHub. */
export const REMOTE_ON_GITHUB: Question<boolean> = {
  key: "remoteOnGithub",
  of: ["repository"],
  ask: (backend) => backend.remoteOnGithub(),
};

/** The parameter list of the components of the type `objectType`. */
export const parameterListOf = (objectType: string): Question<ParameterDefinition[]> => ({
  key: `parameterList ${objectType}`,
  of: ["attributes"],
  keep: true,
  ask: (backend) => backend.parameterList(objectType),
});
