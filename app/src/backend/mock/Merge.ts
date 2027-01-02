/*
 * The merge of the mock (#363), like the merge model of the kernel (`project-kernel`,
 * `merge/`, after the prototype `merge-kernel`, ADR 0016): the entries of step 1 (the changes
 * of the target since the common state) and of step 2 (the changes of the incoming branch,
 * measured against the target after step 1), the answers and the result. The mock has no
 * Project Records, so it compares the record-like values of its states (see `mockRecords` in
 * `WorkingChanges.ts`): a wall with its axis, height and thickness, an opening with the
 * kernel's paths as near as the scene allows; other components compare as a whole. The result
 * is a state of the mock: each component as the side its record comes from has it, a wall
 * changed by both sides with the values of both. A deletion against a change (#366) is one
 * question at the topmost deleted component; the mock has no joins to bring back.
 * A detail one side has as a `part` and the other in its opening is one entry at one place
 * (#647, `MergeDetails.ts`).
 * The repairs of the result (#369: fit, move, omit) apply to that state after each new
 * derivation, like `outcome.rs`.
 *
 * A new component both branches created with the same ID and different records stops the merge
 * at the start ({@link sameNewId}, ADR 0019); into `main` the target's own new Main IDs move up
 * instead ({@link moveOwnNewIds}, a Pull, #463). Finishing a merge into `main` gives every object
 * of the result with a Branch ID its Main ID ({@link switchToMainIds}, #458).
 *
 * A Comment Thread (#395), a Note (#384) and a View Override (#591) are an entry without host after
 * the 3D Objects, merged per field like their record (`entries` by key). The views of a merge draw
 * without View Overrides, so they show everything.
 */

import type {
  ChangedEntityKind,
  JsonValue,
  MergeAnswer,
  MergeAppliedFix,
  MergeEntry,
  MergeEntryStatus,
  MergeFix,
  MergeMark,
  MergeModelScene,
  MergeResultEntry,
  MergeScene,
  MergeSceneSide,
  MergeScenes,
  MergeState,
  ParameterConflict,
  ParameterState,
  SceneOpening,
  SceneWall,
  AllStoreysScene,
  StoreyScene,
} from "../bindings";
import { OPENING_DETAILS } from "../OpeningDetails";
import { roundCoordinate } from "../../plan/WallPlan";
import { componentsOf } from "../../viewport/MeshOwners";
import { fittedOpening } from "./changes/FitOpenings";
import { commentThreadOf, commentThreads } from "./Comments";
import { idForm } from "./Ids";
import { jsonOf, MergeDetails, onePartEach, openingKind, slotOf } from "./MergeDetails";
import { withTheirOpenings } from "./MeshParts";
import { noteOf, notes } from "./Notes";
import { EXCLUSIVE_FIELDS, MERGE_PLANS, savedViewOf, savedViews } from "./SavedViews";
import type { MockProjectState } from "./MockProject";
import { inRecordOrder, openingEnds, openingsOf } from "./Openings";
import { comparedValues, findOpening } from "./OpeningSettings";
import { partsOf, recordedDetail, withRecordedDetail } from "./PartDetails";
import { derivedState, rebuiltMesh } from "./Scene";
import { stairsOf, withStairs } from "./Stairs";
import { undrawnAmong } from "./Undrawn";
import { viewOverrideOf, viewOverrides, withoutOverrides, withViewOverrides } from "./ViewOverrides";
import type { MockWallParameters } from "./WallParameters";
import {
  listedAs,
  mockRecords,
  namedParameter,
  openingRecordPath,
  parameterChanges,
  sameJson,
  type MockRecord,
} from "./WorkingChanges";

/** The three states of a merge: the common one, the target (current branch), the incoming. */
export interface MockMergeSides {
  readonly base: MockProjectState;
  readonly target: MockProjectState;
  readonly incoming: MockProjectState;
}

export type Origin = keyof MockMergeSides;

/** A 3D Object or a Project Record without host of a side, with the side whose state has it. */
export interface SideRecord {
  readonly record: MockRecord;
  readonly origin: Origin;
}

export type Records = Map<string, SideRecord>;

/** The state a view of a merge shows, with the marks of its components (#368, #379). */
interface MarkedState {
  readonly state: MockProjectState;
  readonly marks: MergeMark[];
}

/** An entry before its status, with the hosts of its component. */
interface RawEntry {
  entry: MergeEntry;
  ancestors: string[];
  depth: number;
  /** Whether it is a Project Record without host, listed after the 3D Objects (#395). */
  withoutHost: boolean;
}

/**
 * A kind of Project Record without host the merge takes per field (#395): its kind in the Working
 * Changes, the prefix of its IDs and key of its counter, `state` with the merged records in place
 * of its own, and with its own renamed with their references (#458).
 */
interface RecordWithoutHost {
  readonly kind: ChangedEntityKind;
  readonly prefix: "comment" | "note" | "saved-view" | "override";
  readonly withRecords: (
    state: MockProjectState,
    records: readonly (readonly [string, JsonValue])[],
  ) => MockProjectState;
  readonly withRenamed: (state: MockProjectState, rename: (id: string) => string) => MockProjectState;
}

/**
 * One of {@link RECORDS_WITHOUT_HOST_KINDS}: `items` are those of a state, `withItems` puts
 * others in their place, `of` makes one of its merged record and `renamed` renames one. A state
 * without any stays as it is.
 */
function recordWithoutHost<T>({
  kind,
  prefix,
  items,
  withItems,
  of,
  renamed,
}: Pick<RecordWithoutHost, "kind" | "prefix"> & {
  readonly items: (state: MockProjectState) => readonly T[];
  readonly withItems: (state: MockProjectState, items: T[]) => MockProjectState;
  readonly of: (id: string, record: JsonValue) => T;
  readonly renamed: (item: T, rename: (id: string) => string) => T;
}): RecordWithoutHost {
  return {
    kind,
    prefix,
    withRecords: (state, records) =>
      records.length === 0 && items(state).length === 0
        ? state
        : withItems(
            state,
            records.map(([id, record]) => of(id, record)),
          ),
    withRenamed: (state, rename) =>
      items(state).length === 0
        ? state
        : withItems(
            state,
            items(state).map((item) => renamed(item, rename)),
          ),
  };
}

/**
 * The kinds of Project Record without host, like `RECORD_FOLDERS` of the kernel: the Comment
 * Threads (#395), their `objectRefs` following renamed components, the Notes (#384), the Saved
 * Views (#580), their View following its new ID, and the View Overrides (#591), which follow
 * their View and their component.
 */
export const RECORDS_WITHOUT_HOST_KINDS: readonly RecordWithoutHost[] = [
  recordWithoutHost({
    kind: "commentThread",
    prefix: "comment",
    items: commentThreads,
    withItems: (state, comments) => ({ ...state, comments }),
    of: commentThreadOf,
    renamed: (thread, rename) => ({
      ...thread,
      id: rename(thread.id),
      objectRefs: thread.objectRefs.map(rename),
    }),
  }),
  recordWithoutHost({
    kind: "note",
    prefix: "note",
    items: notes,
    withItems: (state, items) => ({ ...state, notes: items }),
    of: noteOf,
    renamed: (note, rename) => ({ ...note, id: rename(note.id) }),
  }),
  recordWithoutHost({
    kind: "savedView",
    prefix: "saved-view",
    items: ({ project }) => savedViews(project),
    withItems: (state, items) => ({ ...state, project: { ...state.project, savedViews: items } }),
    of: savedViewOf,
    renamed: ({ viewId, ...savedView }, rename) => ({
      ...savedView,
      id: rename(savedView.id),
      viewId: viewId === null ? null : rename(viewId),
    }),
  }),
  recordWithoutHost({
    kind: "viewOverride",
    prefix: "override",
    items: ({ project }) => viewOverrides(project),
    withItems: (state, overrides) => ({
      ...state,
      project: withViewOverrides(state.project, overrides),
    }),
    of: viewOverrideOf,
    renamed: (override, rename) => ({
      ...override,
      id: rename(override.id),
      viewId: rename(override.viewId),
      entityId: override.entityId === null ? null : rename(override.entityId),
    }),
  }),
];

/** The kinds of {@link RECORDS_WITHOUT_HOST_KINDS} in the Working Changes. */
const RECORDS_WITHOUT_HOST: ReadonlySet<ChangedEntityKind> = new Set(
  RECORDS_WITHOUT_HOST_KINDS.map(({ kind }) => kind),
);

/** No Undo Steps, for a state that only gives its diagnostics. */
const NO_HISTORY = { undo: null, undoSteps: [], redo: null };

/** The core's message for an answer of step 2 before step 1 is done. */
export const STEP_ONE_FIRST = "Erst Schritt 1 abschließen.";

/** Between the key of an entry and the path of a contradiction in the key of an answer (#365). */
const PARAMETER = "|";

/** The core's message while a step is open, for the finish and for a repair. */
export const NOT_DONE =
  "Der Merge lässt sich erst abschließen, wenn Schritt 1 und Schritt 2 fertig sind.";

/** The result before its repairs: its state and the components with an error in it. */
interface Unfixed {
  readonly state: MockProjectState;
  readonly ids: ReadonlySet<string>;
  readonly errors: ReadonlySet<string>;
}

/** The fields of the scene data of the mock that name a 3D Object. */
const REFERENCE_KEYS: ReadonlySet<string> = new Set(["entityId", "entityIds", "hostId", "wallId"]);

/** A merge of the incoming branch `source` into the current branch `target`. */
export class MockMerge {
  readonly #sides: MockMergeSides;
  readonly #records: Record<Origin, Records>;
  /** The details of openings a side has promoted (#647). */
  readonly #details: MergeDetails;
  /** The answers, `t:<key>` for step 1, `i:<key>` for step 2. */
  readonly #answers = new Map<string, MergeAnswer>();
  /** The repairs of the result by component, in the order given (#369). */
  #fixes: MergeAppliedFix[] = [];
  /** What the last answer or repair dropped. */
  #notes: string[] = [];

  /**
   * The merge of `sides`; see {@link sameNewId} for the check before it starts. `moved` are the
   * own Main IDs of the target that moved up on the start, old and new (#463).
   */
  constructor(
    readonly source: string,
    readonly target: string,
    readonly sourceCommit: string,
    readonly targetCommit: string,
    sides: MockMergeSides,
    readonly moved: readonly (readonly [string, string])[] = [],
    /** The Branch IDs of promoted details that went into another ID on the start (#647). */
    readonly onePartIds: readonly [string, string][] = [],
  ) {
    this.#sides = sides;
    this.#records = {
      base: objects(sides.base, "base"),
      target: objects(sides.target, "target"),
      incoming: objects(sides.incoming, "incoming"),
    };
    this.#details = new MergeDetails(sides, this.#records);
  }

  /** Both steps and, once they are done, the result, like `MergeSession::state`. */
  state(): MergeState {
    const { state } = this.#derive();
    return state;
  }

  /**
   * Answers the entry `key`, a contradiction per parameter under `<key>|<path>` with `target` or
   * `incoming` (#365); the core's message if it refuses, `null` otherwise.
   */
  answer(key: string, answer: MergeAnswer): string | null {
    const state = this.state();
    const stepOne = answer === "keep" || answer === "revert";
    if (!stepOne && !state.step1Done) {
      return STEP_ONE_FIRST;
    }
    const split = key.indexOf(PARAMETER);
    const entryKey = split < 0 ? key : key.slice(0, split);
    const path = split < 0 ? null : key.slice(split + 1);
    const unknown = `Einen Eintrag „${key}“ gibt es in diesem Merge nicht.`;
    const entry = (stepOne ? state.step1 : state.step2).find((candidate) => candidate.key === entryKey);
    if (entry === undefined) {
      return unknown;
    }
    if (entry.status.status === "locked" || entry.status.status === "dropped") {
      const blocker = entry.status.status === "locked" ? entry.status.blocker : entry.status.host;
      return `${entry.entityId} kommt erst nach ${blocker}.`;
    }
    const perParameter = answer === "target" || answer === "incoming";
    if (path === null && !perParameter && entry.conflicts.length > 0) {
      return `${entry.entityId} hat einen Widerspruch: pro Parameter „wie Ziel“ oder „wie hereinkommend“ wählen.`;
    }
    if (
      (path === null) === perParameter ||
      (path !== null && !entry.conflicts.some((conflict) => conflict.path === path))
    ) {
      return unknown;
    }
    this.#answers.set(`${stepOne ? "t:" : "i:"}${key}`, answer);
    if (stepOne) {
      this.#dropStaleStep2Answers();
    }
    this.#dropStaleFixes();
    return null;
  }

  /** „Alle behalten“: every open entry of step 1 is kept. */
  keepAll(): void {
    for (const entry of this.state().step1) {
      if (!decided(entry)) {
        this.#answers.set(`t:${entry.key}`, "keep");
      }
    }
    this.#dropStaleStep2Answers();
    this.#dropStaleFixes();
  }

  /** „Alle ohne Widerspruch übernehmen“, once step 1 is done. */
  takeAllWithoutConflict(): void {
    const { state } = this.#derive();
    if (!state.step1Done) {
      return;
    }
    for (const entry of state.step2) {
      if (!decided(entry) && entry.conflicts.length === 0 && entry.against.length === 0) {
        this.#answers.set(`i:${entry.key}`, "take");
      }
    }
    this.#dropStaleFixes();
  }

  /**
   * „Einpassen“, „Verschieben…“ or „Weglassen“ of the component `entityId` with an error in
   * the result, in place of an earlier repair of it, like `MergeSession::fix`; the core's
   * message if it is refused, `null` otherwise.
   */
  fix(entityId: string, fix: MergeFix): string | null {
    const { unfixed } = this.#derive();
    if (unfixed === null) {
      return NOT_DONE;
    }
    if (!unfixed.ids.has(entityId) || !unfixed.errors.has(entityId)) {
      return `${entityId} hat im Ergebnis keinen Fehler.`;
    }
    const fixed = withFix(unfixed.state, entityId, fix);
    if (typeof fixed === "string") {
      return `${entityId} lässt sich so nicht nachbessern: ${fixed}`;
    }
    this.#fixes = [...this.#fixes.filter((other) => other.entityId !== entityId), { entityId, fix }];
    this.#notes = [];
    return null;
  }

  /** The state of the mock the result makes; `null` while a step is open. */
  result(): MockProjectState | null {
    const derived = this.#derive();
    return derived.result;
  }

  /**
   * The floor plans of the Storey `storeyId` (#368), like `Orchestrator::merge_scene`: the
   * target with every entry of step 1 taken back or dropped as in the common state again, the
   * incoming branch likewise with the entries of step 2 not taken or dropped (once step 1 is
   * done), the result once both steps are done; each with the marks of its components against
   * the common state, and what it deleted drawn from the common state. The core's message for
   * an unknown Storey.
   */
  scenes(storeyId: string): MergeScenes | string {
    if (!this.#sides.base.project.storeys.some(({ id }) => id === storeyId)) {
      return `Einen Storey „${storeyId}“ gibt es nicht.`;
    }
    const common = sceneOf(this.#sides.base, storeyId);
    const side = ({ state, marks }: MarkedState) =>
      sideScene(sceneOf(state, storeyId), common, marks);
    const result = this.#marked("result");
    return {
      target: side(this.#marked("target")!),
      incoming: side(this.#marked("incoming")!),
      result: result === null ? null : side(result),
    };
  }

  /**
   * The 3D view of the side `side` (#379), like `Orchestrator::merge_model_scene`: all
   * Storeys of the state of {@link scenes} with the same marks, what it deleted drawn from
   * the common state; `null` for the result while a step is open. The mock's 3D scene has the
   * walls and openings of its floor plans, nothing else.
   */
  modelScene(side: MergeSceneSide): MergeModelScene | null {
    const marked = this.#marked(side);
    if (marked === null) {
      return null;
    }
    const scene = modelSceneOf(marked.state);
    const common = modelSceneOf(this.#sides.base);
    const shown = new Set([...scene.meshes, ...common.meshes].flatMap(componentsOf));
    const marks = marked.marks.filter(({ entityId }) => shown.has(entityId));
    const deleted = withTheirOpenings(
      new Set(marks.filter(({ change }) => change === "deleted").map(({ entityId }) => entityId)),
      common.meshes,
    );
    return {
      scene,
      deletedMeshes: common.meshes.filter(({ entityId }) => deleted.has(entityId)),
      marks,
    };
  }

  /**
   * The state the views of the side `side` show, with the marks of its components against
   * the common state: the target with every entry of step 1 taken back or dropped as in the
   * common state again, the incoming branch likewise with the entries of step 2 not taken or
   * dropped (once step 1 is done), the result once both steps are done; `null` before.
   */
  #marked(side: MergeSceneSide): MarkedState | null {
    const { base, target, incoming } = this.#records;
    const { state, result } = this.#derive();
    const marked = (
      shownState: MockProjectState,
      records: Records,
      items: readonly MergeEntry[],
    ): MarkedState => {
      const confirmed = new Set([
        ...items
          .filter(({ status }) => status.status === "decided" && ["keep", "take"].includes(status.answer))
          .flatMap((entry) => entry.shown),
        ...this.#details.confirmedHosts(items),
      ]);
      const marks = [...new Set([...base.keys(), ...records.keys()])]
        .sort(order)
        .flatMap((id): MergeMark[] => {
          const old = base.get(id);
          const now = records.get(id);
          const change =
            old === undefined ? "created" : now === undefined ? "deleted" : same(old, now) ? null : "updated";
          return change === null ? [] : [{ entityId: id, change, confirmed: confirmed.has(id) }];
        });
      return { state: shownState, marks };
    };
    if (side === "target") {
      const { afterStep1 } = this.#step1();
      return marked(resultState(this.#sides, target, afterStep1), afterStep1, state.step1);
    }
    if (side === "incoming") {
      const step2 = state.step1Done ? state.step2 : [];
      const apart = this.#details.step2(base, this.#step1().afterStep1, incoming);
      const notTaken = apart.incomingJoined(notTakenAsIn(apart.base, apart.incoming, step2));
      return marked(
        resultState({ ...this.#sides, target: this.#sides.incoming }, incoming, notTaken),
        notTaken,
        step2,
      );
    }
    return result === null || state.result === null
      ? null
      : {
          state: result,
          marks: state.result.entries.flatMap(({ entityId, operation }): MergeMark[] =>
            operation === "unchanged" ? [] : [{ entityId, change: operation, confirmed: false }],
          ),
        };
  }

  /** Drops, with a note, the repairs whose component has no error or is gone; see `fix`. */
  #dropStaleFixes(): void {
    this.#notes = [];
    const { unfixed } = this.#derive();
    if (unfixed === null) {
      return;
    }
    const notes: string[] = [];
    this.#fixes = this.#fixes.filter(({ entityId: id, fix }) => {
      const why = !unfixed.ids.has(id)
        ? "fehlt im Ergebnis"
        : !unfixed.errors.has(id)
          ? "hat im Ergebnis keinen Fehler mehr"
          : null;
      if (why !== null) {
        notes.push(`„${FIX_LABELS[fix.kind]}“ an ${id} entfällt: ${id} ${why}.`);
      }
      return why === null;
    });
    this.#notes = notes;
  }

  /** Drops the answers of step 2 whose entry or contradiction the changed step 1 took away. */
  #dropStaleStep2Answers(): void {
    const keys = new Set(
      this.state().step2.flatMap((entry) => [
        `i:${entry.key}`,
        ...entry.conflicts.map((conflict) => `i:${entry.key}${PARAMETER}${conflict.path}`),
      ]),
    );
    for (const key of [...this.#answers.keys()]) {
      if (key.startsWith("i:") && !keys.has(key)) {
        this.#answers.delete(key);
      }
    }
  }

  /** The entries of step 1 and the target after it, each detail in one place (#647). */
  #step1(): { step1: MergeEntry[]; afterStep1: Records } {
    const { base, target } = this.#records;
    const apart = this.#details.step1(base, target);
    const entries = sideEntries(apart.base, apart.target);
    apart.describe(entries);
    const step1 = withStatus(namedEntries(entries, base, target), this.#answers, "t:", removesInStep1);
    return { step1, afterStep1: apart.joined(targetAfterStep1(apart.base, apart.target, step1)) };
  }

  #derive(): {
    state: MergeState;
    result: MockProjectState | null;
    unfixed: Unfixed | null;
  } {
    const { base, target, incoming } = this.#records;
    const { step1, afterStep1 } = this.#step1();
    const apart = this.#details.step2(base, afterStep1, incoming);
    const entries = incomingEntries(apart.base, apart.target, apart.incoming);
    apart.describe(entries);
    namedEntries(entries, base, afterStep1, incoming);
    const step2 = withStatus(entries, this.#answers, "i:", removesInStep2);
    const step1Done = step1.every(decided);
    const step2Done = step1Done && step2.every(decided);
    let result: MockProjectState | null = null;
    let view: MergeState["result"] = null;
    let unfixed: Unfixed | null = null;
    if (step2Done) {
      const records = withoutOverridesOfGone(
        apart.joined(resultRecords(apart.base, apart.target, apart.incoming, step2), step2),
        [base, target, incoming],
      );
      const unfixedState = resultState(this.#sides, target, records);
      unfixed = {
        state: unfixedState,
        ids: new Set(mockRecords(unfixedState).keys()),
        errors: errorsOf(unfixedState),
      };
      let fixedState: MockProjectState = unfixedState;
      const fixes: MergeAppliedFix[] = [];
      for (const applied of this.#fixes) {
        const fixed: MockProjectState | string = unfixed.errors.has(applied.entityId)
          ? withFix(fixedState, applied.entityId, applied.fix)
          : "no error";
        if (typeof fixed !== "string") {
          fixedState = fixed;
          fixes.push(applied);
        }
      }
      result = fixedState;
      // A repaired result compares by its own records, like the kernel's records of it.
      const resultRecordsOf: Map<string, ResultRecord> =
        fixes.length === 0 ? records : objects(fixedState, "target");
      const shown = new Set([...step1, ...step2].flatMap((entry) => entry.shown));
      this.#details.changedHosts(shown, base, resultRecordsOf).forEach((id) => shown.add(id));
      // Checked like the kernel checks the project after a change.
      const report = derivedState(fixedState, MERGE_PLANS, undefined, NO_HISTORY).diagnostics;
      const errors = errorsOf(fixedState);
      // The 3D Objects first, then the records without host, like the kernel.
      const withoutHost = (id: string) =>
        Number(
          RECORDS_WITHOUT_HOST.has(
            (base.get(id) ?? target.get(id) ?? incoming.get(id))!.record.entityKind,
          ),
        );
      view = {
        entries: [...shown]
          .sort((left, right) => withoutHost(left) - withoutHost(right) || order(left, right))
          .flatMap((id) => resultEntry(id, base, resultRecordsOf)),
        report,
        canFinish: !report.some(({ severity }) => severity === "error"),
        fixes,
        fixable: [...errors]
          .filter((id) => mockRecords(fixedState).get(id)?.hostId != null)
          .sort(order),
      };
    }
    return {
      state: {
        source: this.source,
        target: this.target,
        step1,
        step2,
        step1Done,
        step2Done,
        result: view,
        notes: [...this.#notes],
      },
      result,
      unfixed,
    };
  }
}

/** The scene of the Storey `storeyId` in `state`, as the mock draws it. */
function sceneOf(state: MockProjectState, storeyId: string): StoreyScene {
  return derivedState(state, MERGE_PLANS, undefined, NO_HISTORY).scenes.find(
    (scene) => scene.storeyId === storeyId,
  )!;
}

/** All Storeys of `state` for the 3D view (#379). */
function modelSceneOf(state: MockProjectState): AllStoreysScene {
  return derivedState(state, MERGE_PLANS, undefined, NO_HISTORY).allStoreysScene;
}

/** The floor plan `scene` with the `marks` on its Storey; what it deleted from `common`. */
function sideScene(scene: StoreyScene, common: StoreyScene, marks: MergeMark[]): MergeScene {
  const ids = (of: StoreyScene) => [
    ...of.meshes.flatMap(componentsOf),
    ...of.walls.map(({ entityId }) => entityId),
  ];
  const onStorey = new Set([...ids(scene), ...ids(common)]);
  const shown = marks.filter(({ entityId }) => onStorey.has(entityId));
  const deleted = withTheirOpenings(
    new Set(shown.filter(({ change }) => change === "deleted").map(({ entityId }) => entityId)),
    common.meshes,
  );
  return {
    scene,
    deletedMeshes: common.meshes.filter(({ entityId }) => deleted.has(entityId)),
    deletedOutlines: common.outlines.filter(({ entityId }) => deleted.has(entityId)),
    marks: shown,
  };
}

/**
 * `side` with every component of an entry of step 2 not taken or dropped as in the common
 * state `base` again, or gone if it is new.
 */
function notTakenAsIn(base: Records, side: Records, step2: readonly MergeEntry[]): Records {
  const records = new Map(side);
  for (const entry of step2) {
    if (answerOf(entry) !== "skip" && entry.status.status !== "dropped") {
      continue;
    }
    for (const id of entry.shown) {
      const old = base.get(id);
      if (old === undefined) {
        records.delete(id);
      } else {
        records.set(id, old);
      }
    }
  }
  return records;
}

/** The names of the repairs in the core's notes. */
const FIX_LABELS: Record<MergeFix["kind"], string> = {
  fit: "Einpassen",
  move: "Verschieben",
  omit: "Weglassen",
};

/** The components with a Validation Error in `state`, as the kernel checks it. */
function errorsOf(state: MockProjectState): Set<string> {
  return new Set(
    derivedState(state, MERGE_PLANS, undefined, NO_HISTORY)
      .diagnostics.filter(({ severity }) => severity === "error")
      .flatMap(({ entityId }) => (entityId === null ? [] : [entityId])),
  );
}

/**
 * `state` with `fix` of the component `entityId`, like `outcome.rs`: an opening fitted into
 * its wall or moved along it without checking the change, or the component dropped with its
 * subblocks. The kernel's message for a repair that does not apply.
 */
function withFix(state: MockProjectState, entityId: string, fix: MergeFix): MockProjectState | string {
  if (fix.kind === "omit") {
    const records = new Map(
      [...mockRecords(state)].map(([id, record]) => [id, { record, origin: "target" as const }]),
    );
    const gone = new Set([entityId, ...descendants(entityId, records)]);
    const parameters = new Map(state.parameters);
    for (const id of gone) {
      parameters.delete(id);
    }
    const scenes = state.project.scenes.map((scene) => ({
      ...scene,
      walls: scene.walls.filter((wall) => !gone.has(wall.entityId)),
      meshes: scene.meshes.filter((mesh) => !gone.has(mesh.entityId)),
      slabs: scene.slabs?.filter((slab) => !gone.has(slab.entityId)),
      openings: scene.openings?.filter((opening) => !gone.has(opening.entityId)),
    }));
    const geometryHints = state.project.geometryHints.filter((hint) => !gone.has(hint.entityId));
    const project = withoutOverrides(
      state.project,
      (override) => override.entityId !== null && gone.has(override.entityId),
    );
    const stairs = state.stairs?.filter(({ id }) => !gone.has(id));
    return {
      ...state,
      project: { ...project, scenes, geometryHints },
      parameters,
      ...(stairs === undefined ? {} : { stairs }),
      // The values of a promoted detail stay at its opening (#647).
      components: state.components?.filter(({ id }) => !gone.has(id)),
    };
  }
  const found = findOpening(state, entityId);
  if (found === null) {
    return `invalid change: ${entityId} is no window or door of the project`;
  }
  const wall = found.scene.walls.find((candidate) => candidate.entityId === found.opening.hostId);
  if (wall === undefined) {
    return `invalid change: ${entityId} and its wall cannot be read to fit it into the wall`;
  }
  let opening = found.opening;
  if (fix.kind === "fit") {
    opening = fittedOpening(opening, wall);
  } else {
    if (!Number.isFinite(fix.centerDistance)) {
      return `invalid change: the centre of ${entityId} must be finite, not ${fix.centerDistance}`;
    }
    const centre = roundCoordinate(fix.centerDistance);
    opening = { ...opening, centerDistance: centre, ends: openingEnds(wall, centre, opening.width) };
  }
  const scenes = state.project.scenes.map((scene) =>
    scene.openings === undefined || scene.openings === null
      ? scene
      : {
          ...scene,
          openings: scene.openings.map((other) => (other.entityId === entityId ? opening : other)),
        },
  );
  return { ...state, project: { ...state.project, scenes } };
}

/** The 3D Objects and the Project Records without host of `state`, by ID. */
function objects(state: MockProjectState, origin: Origin): Records {
  const records: Records = new Map();
  for (const [id, record] of mockRecords(state)) {
    if (record.entityKind === "object3d" || RECORDS_WITHOUT_HOST.has(record.entityKind)) {
      records.set(id, { record, origin });
    }
  }
  return records;
}

/** Whether two sides have the same record. */
export function same(left: SideRecord | undefined, right: SideRecord | undefined): boolean {
  if (left === undefined || right === undefined) {
    return left === right;
  }
  return left.record.record !== null && right.record.record !== null
    ? sameJson(left.record.record, right.record.record)
    : left.record.text === right.record.text;
}

const order = (left: string, right: string) => (left < right ? -1 : left > right ? 1 : 0);

/** The order of the entries of a step: 3D Objects before records without host, hosts first, then by ID. */
const entryOrder = (left: RawEntry, right: RawEntry) =>
  Number(left.withoutHost) - Number(right.withoutHost) ||
  left.depth - right.depth ||
  order(left.entry.entityId, right.entry.entityId);

function decided(entry: MergeEntry): boolean {
  return entry.status.status === "decided" || entry.status.status === "dropped";
}

/**
 * `entries` with the parameters and contradictions of the promoted details named (#647), which
 * have none of the names of `sideEntries` yet where the detail stands elsewhere on a side.
 */
function namedEntries(entries: RawEntry[], ...sides: Records[]): RawEntry[] {
  for (const raw of entries) {
    const { entry } = raw;
    if (entry.name !== "Detail") {
      continue;
    }
    const named = { ...sides.flatMap((side) => side.get(entry.entityId) ?? [])[0]!.record };
    raw.entry = {
      ...entry,
      parameters: entry.parameters.map((parameter) => namedParameter(named, parameter)),
      conflicts: entry.conflicts.map((conflict) => namedParameter(named, conflict)),
    };
  }
  return entries;
}

/** The changes of `side` since `base`, one entry per component, hosts first, then by ID. */
function sideEntries(base: Records, side: Records): RawEntry[] {
  const deleted = [...base.keys()].filter((id) => !side.has(id));
  const entries: MergeEntry[] = [];
  const entry = (
    key: string,
    kind: MergeEntry["kind"],
    id: string,
    { record }: SideRecord,
    shown: string[],
    parameters: MergeEntry["parameters"],
  ): MergeEntry => ({
    key,
    kind,
    entityId: id,
    name: record.name,
    hostId: record.hostId,
    shown,
    parameters: parameters.map((parameter) => namedParameter(record, parameter)),
    conflicts: [],
    against: [],
    status: { status: "open" },
  });
  for (const id of deleted) {
    const record = base.get(id)!;
    if (record.record.hostId !== null && deleted.includes(record.record.hostId)) {
      continue;
    }
    const shown = [id, ...descendants(id, base).filter((other) => deleted.includes(other))];
    entries.push(entry(`del:${id}`, "deleted", id, record, shown, []));
  }
  for (const [id, record] of [...side].sort(([left], [right]) => order(left, right))) {
    const old = base.get(id);
    if (old === undefined) {
      entries.push(entry(`new:${id}`, "created", id, record, [id], []));
    } else if (!same(old, record)) {
      const parameters =
        old.record.record !== null && record.record.record !== null
          ? parameterChanges(old.record.record, record.record.record)
          : [];
      entries.push(entry(`chg:${id}`, "updated", id, record, [id], parameters));
    }
  }
  const both: Records = new Map([...base, ...side]);
  return entries
    .map((entry) => ({
      entry,
      ancestors: [
        ...new Set([...ancestors(entry.entityId, side), ...ancestors(entry.entityId, base)]),
      ],
      depth: ancestors(entry.entityId, both).length,
      withoutHost: RECORDS_WITHOUT_HOST.has(both.get(entry.entityId)!.record.entityKind),
    }))
    .sort(entryOrder);
}

/**
 * The entries with their status: hosts decide first, a removed host takes its subblocks. An
 * entry with contradictions has the answers per parameter and is taken once all are answered.
 */
function withStatus(
  entries: RawEntry[],
  answers: ReadonlyMap<string, MergeAnswer>,
  prefix: string,
  removes: (entry: MergeEntry) => boolean,
): MergeEntry[] {
  const out: MergeEntry[] = [];
  for (const { entry, ancestors: hosts } of entries) {
    const above = out.filter((other) => hosts.some((host) => other.shown.includes(host)));
    const forcedBy = above.find((other) => decided(other) && removes(other));
    const blocker = above.find((other) => !decided(other));
    const conflicts = entry.conflicts.map((conflict) => ({
      ...conflict,
      answer: answers.get(`${prefix}${entry.key}${PARAMETER}${conflict.path}`) ?? null,
    }));
    const answer =
      conflicts.length === 0
        ? answers.get(`${prefix}${entry.key}`)
        : conflicts.every((conflict) => conflict.answer !== null)
          ? "take"
          : undefined;
    const status: MergeEntryStatus =
      forcedBy !== undefined
        ? { status: "dropped", host: forcedBy.entityId }
        : blocker !== undefined
          ? { status: "locked", blocker: blocker.entityId }
          : answer === undefined
            ? { status: "open" }
            : { status: "decided", answer };
    out.push({ ...entry, conflicts, status });
  }
  return out;
}

function answerOf(entry: MergeEntry): MergeAnswer | null {
  return entry.status.status === "decided" ? entry.status.answer : null;
}

function removesInStep1(entry: MergeEntry): boolean {
  return (
    entry.status.status === "dropped" || (entry.kind === "created" && answerOf(entry) === "revert")
  );
}

function removesInStep2(entry: MergeEntry): boolean {
  return (
    entry.status.status === "dropped" ||
    ((entry.kind === "created" || entry.kind === "restore") && answerOf(entry) === "skip")
  );
}

/** The target after step 1: what was taken back stands as in the common state again. */
function targetAfterStep1(base: Records, target: Records, step1: MergeEntry[]): Records {
  const records = new Map(target);
  for (const entry of step1) {
    if (answerOf(entry) !== "revert" && entry.status.status !== "dropped") {
      continue;
    }
    for (const id of entry.shown) {
      const old = base.get(id);
      if (old === undefined) {
        records.delete(id);
      } else {
        records.set(id, old);
      }
    }
  }
  return records;
}

/**
 * The entries of step 2, measured against the target after step 1, with their contradictions;
 * what the incoming branch changed or added in a component the target deleted is one entry
 * `restore` at the topmost deleted component (#366).
 */
function incomingEntries(base: Records, target: Records, incoming: Records): RawEntry[] {
  const entries: RawEntry[] = [];
  const restores: RawEntry[] = [];
  for (const raw of sideEntries(base, incoming)) {
    const { entityId: id, kind, shown } = raw.entry;
    const root = kind === "deleted" ? null : deletedInTarget(raw, base, target);
    if (root !== null) {
      let restore = restores.find(({ entry }) => entry.entityId === root);
      if (restore === undefined) {
        restore = restoreEntry(root, base, target, incoming);
        restores.push(restore);
      }
      restore.entry = { ...restore.entry, against: [...restore.entry.against, ...shown] };
      continue;
    }
    // It does not depend on a host the target deleted after it had left it.
    raw.ancestors = raw.ancestors.filter((host) => target.has(host) || !base.has(host));
    if (kind === "deleted") {
      if (shown.every((other) => !target.has(other))) {
        continue;
      }
      raw.entry = {
        ...raw.entry,
        against: [
          ...shown.filter((other) => target.has(other) && !same(target.get(other), base.get(other))),
          ...descendants(id, target).filter(
            (other) => !shown.includes(other) && addedIn(id, other, base, target, incoming),
          ),
        ],
      };
    } else if (kind === "updated") {
      const conflicts: ParameterConflict[] = [];
      merged(base.get(id), target.get(id), incoming.get(id), conflicts);
      const record = (incoming.get(id) ?? target.get(id))!.record;
      raw.entry = {
        ...raw.entry,
        conflicts: conflicts.map((conflict) => namedParameter(record, conflict)),
      };
    } else if (kind === "created" && target.has(id)) {
      // The same object new on both sides (#453): each parameter they have differently is a
      // contradiction; other objects with the same new ID stop the merge at the start.
      const conflicts: ParameterConflict[] = [];
      merged(undefined, target.get(id), incoming.get(id), conflicts);
      raw.entry = {
        ...raw.entry,
        conflicts: conflicts.map((conflict) => namedParameter(incoming.get(id)!.record, conflict)),
      };
    }
    entries.push(raw);
  }
  return [...entries, ...restores].sort(entryOrder);
}

/**
 * Whether the target put `inside`, which sits in its component `id`, there since the common
 * state, in `id` or in something that goes with it: not what the incoming branch took out of
 * `id` before it deleted it, and not what sits in that.
 */
function addedIn(
  id: string,
  inside: string,
  base: Records,
  target: Records,
  incoming: Records,
): boolean {
  if (staysElsewhere(inside, base, incoming)) {
    return !ancestors(inside, base).includes(id);
  }
  const hosts = ancestors(inside, target);
  return !hosts.slice(0, hosts.indexOf(id)).some((host) => staysElsewhere(host, base, incoming));
}

/**
 * Whether the incoming branch still has the component `id` of the common state, though it
 * deleted the one the target has it in.
 */
function staysElsewhere(id: string, base: Records, incoming: Records): boolean {
  return base.has(id) && incoming.has(id);
}

/**
 * The topmost component of `base` the target deleted that `raw` changed or added something in,
 * or changed itself; one the target took out before it deleted its host is there still.
 */
function deletedInTarget(raw: RawEntry, base: Records, target: Records): string | null {
  const deleted = (id: string) => base.has(id) && !target.has(id);
  const { entityId: id, hostId } = raw.entry;
  let root: string;
  if (deleted(id)) {
    root = id;
  } else {
    if (target.has(id) && base.get(id)?.record.hostId === hostId) {
      return null;
    }
    const known = raw.ancestors.find((host) => base.has(host) || target.has(host));
    if (known === undefined || !deleted(known)) {
      return null;
    }
    root = known;
  }
  for (let host = base.get(root)!.record.hostId; host !== null && deleted(host); ) {
    root = host;
    host = base.get(root)!.record.hostId;
  }
  return root;
}

/**
 * The entry „gelöscht lassen“ or „wiederherstellen“ of `root`, with what restoring brings back:
 * all but what the target took out of it and still has.
 */
function restoreEntry(root: string, base: Records, target: Records, incoming: Records): RawEntry {
  const { record } = base.get(root)!;
  const hosts = ancestors(root, base);
  return {
    entry: {
      key: `res:${root}`,
      kind: "restore",
      entityId: root,
      name: record.name,
      hostId: record.hostId,
      shown: [root, ...descendants(root, incoming).sort(order)].filter(
        (id) =>
          incoming.has(id) &&
          (!target.has(id) || incoming.get(id)!.record.hostId !== base.get(id)?.record.hostId),
      ),
      parameters: [],
      conflicts: [],
      against: [],
      status: { status: "open" },
    },
    ancestors: hosts,
    depth: hosts.length,
    withoutHost: false,
  };
}

/** A record merged with a value of its own, beside the side it is built on. */
export interface ResultRecord extends SideRecord {
  /** The record-like value of a wall both sides changed; left out, as `origin` has it. */
  readonly merged?: JsonValue;
  /** Whether a contradiction at a path of the record was answered „wie hereinkommend“. */
  readonly takesIncoming?: (path: string) => boolean;
}

/** Whether the contradiction of `entry` at `path` was answered „wie hereinkommend“. */
function takesIncoming(entry: MergeEntry): (path: string) => boolean {
  return (path) =>
    entry.conflicts.some((conflict) => conflict.path === path && conflict.answer === "incoming");
}

/** The paths of the record-like value of a wall by the field of its scene data (#365). */
const WALL_RECORD_PATHS: Readonly<Record<string, string>> = {
  axis: "placement.axis",
  height: "parameters.height",
  thickness: "parameters.thickness",
};

/**
 * The records of the result: the target after step 1 with every entry of step 2 taken, a
 * contradicting parameter as answered.
 */
function resultRecords(
  base: Records,
  target: Records,
  incoming: Records,
  step2: MergeEntry[],
): Map<string, ResultRecord> {
  const records = new Map<string, ResultRecord>(target);
  for (const entry of step2) {
    if (answerOf(entry) !== "take") {
      continue;
    }
    const id = entry.entityId;
    if (entry.kind === "created" && !target.has(id)) {
      records.set(id, incoming.get(id)!);
    } else if (entry.kind === "created" || entry.kind === "updated") {
      // Changed, or the same object new on both sides (#453), per parameter as answered.
      const now = target.get(id);
      const json = merged(base.get(id), now, incoming.get(id), [], takesIncoming(entry));
      if (json === undefined) {
        records.delete(id);
      } else if (now !== undefined && now.record.record !== null && sameJson(json, now.record.record)) {
        records.set(id, now);
      } else if (incoming.get(id)!.record.record === null || sameJson(json, incoming.get(id)!.record.record!)) {
        records.set(id, incoming.get(id)!);
      } else {
        records.set(id, { ...(now ?? incoming.get(id)!), merged: json, takesIncoming: takesIncoming(entry) });
      }
    } else if (entry.kind === "restore") {
      // „Wiederherstellen wie hereinkommend“: everything in it as the incoming branch has it.
      for (const restored of entry.shown) {
        records.set(restored, incoming.get(restored)!);
      }
    } else {
      // What the incoming branch still has left the component before and stands where that has it.
      for (const inside of descendants(id, records)) {
        if (staysElsewhere(inside, base, incoming)) {
          const from = incoming.get(inside)!;
          const place = from.record.record;
          const values = merged(base.get(inside), records.get(inside), from, []);
          // An opening has no host in its values: it stands as the incoming branch has it.
          records.set(
            inside,
            isObject(place) && isObject(values) && place.role !== undefined
              ? { ...from, merged: { ...values, ...placeOf(place) } }
              : from,
          );
        }
      }
      for (const gone of [...entry.shown, ...descendants(id, records)]) {
        records.delete(gone);
      }
    }
  }
  return records;
}

/** The fields of `record` that say where a component stands. */
function placeOf(record: { [key: string]: JsonValue }): { [key: string]: JsonValue } {
  const { role, references, placement } = record;
  return { role, references, placement };
}

/** The entry of the component `id` in the result against the common state. */
function resultEntry(
  id: string,
  base: Records,
  records: Map<string, ResultRecord>,
): MergeResultEntry[] {
  const old = base.get(id);
  const now = records.get(id);
  if (old === undefined && now === undefined) {
    return [];
  }
  const name = (now ?? old)!.record.name;
  if (old === undefined) {
    return [{ entityId: id, name, operation: "created", parameters: [] }];
  }
  if (now === undefined) {
    return [{ entityId: id, name, operation: "deleted", parameters: [] }];
  }
  const after = now.merged ?? now.record.record;
  if (old.record.record === null || after === null) {
    return [
      {
        entityId: id,
        name,
        operation: old.record.text === now.record.text ? "unchanged" : "updated",
        parameters: [],
      },
    ];
  }
  const parameters = parameterChanges(old.record.record, after).map((parameter) =>
    namedParameter(now.record, parameter),
  );
  return [
    { entityId: id, name, operation: parameters.length === 0 ? "unchanged" : "updated", parameters },
  ];
}

/**
 * The state of the mock with the 3D Objects of `records`: the target's state, each component
 * that differs from the target taken from the state of its side, a wall both sides changed
 * with the values of both (its scene data merged, its mesh rebuilt).
 */
function resultState(
  sides: MockMergeSides,
  target: Records,
  records: Map<string, ResultRecord>,
): MockProjectState {
  const project = structuredClone(sides.target.project);
  const parameters = new Map(sides.target.parameters);
  let stairs = stairsOf(sides.target);
  const ids = [...new Set([...target.keys(), ...records.keys()])];
  for (const id of ids) {
    const now = records.get(id);
    if (now !== undefined && now === target.get(id)) {
      continue;
    }
    for (const scene of project.scenes) {
      scene.walls = scene.walls.filter((wall) => wall.entityId !== id);
      scene.meshes = scene.meshes.filter((mesh) => mesh.entityId !== id);
      scene.slabs = scene.slabs?.filter((slab) => slab.entityId !== id);
      scene.openings = scene.openings?.filter((opening) => opening.entityId !== id);
    }
    project.geometryHints = project.geometryHints.filter((hint) => hint.entityId !== id);
    parameters.delete(id);
    stairs = stairs.filter((stair) => stair.id !== id);
    if (now === undefined) {
      continue;
    }
    const from = sides[now.origin];
    // A stair compares as a whole, so it comes from one side.
    stairs = [...stairs, ...stairsOf(from).filter((stair) => stair.id === id)];
    const values =
      now.merged !== undefined && openingKind(now) !== null
        ? mergedValues(sides, id, now)
        : from.parameters.get(id);
    if (values !== undefined) {
      parameters.set(id, values);
    }
    project.geometryHints.push(...from.project.geometryHints.filter((hint) => hint.entityId === id));
    for (const source of from.project.scenes) {
      const scene = project.scenes.find(({ storeyId }) => storeyId === source.storeyId);
      if (scene === undefined) {
        continue;
      }
      const walls = source.walls.filter((wall) => wall.entityId === id);
      const meshes = source.meshes.filter((mesh) => mesh.entityId === id);
      if (now.merged !== undefined && openingKind(now) === null) {
        if (scene.storeyId !== baseStoreyOf(now.merged)) {
          continue;
        }
        // Both sides changed the wall: its scene data merged like its record.
        const wallOf = (side: MockProjectState) =>
          side.project.scenes
            .flatMap((candidate) => candidate.walls)
            .find((wall) => wall.entityId === id);
        const wall = mergedWall(
          wallOf(sides.base),
          wallOf(sides.target),
          wallOf(sides.incoming),
          (field) => now.takesIncoming?.(WALL_RECORD_PATHS[field] ?? field) ?? false,
        );
        if (wall !== undefined) {
          scene.walls.push(wall);
          // Its mesh of a side that has it on this Storey, so at this elevation.
          const mesh = [from, sides.target, sides.incoming]
            .flatMap((side) => side.project.scenes.filter(({ storeyId }) => storeyId === scene.storeyId))
            .flatMap((there) => there.meshes)
            .find(({ entityId }) => entityId === id);
          if (mesh !== undefined) {
            scene.meshes.push(rebuiltMesh(mesh, wall, wall.height));
          }
        }
      } else {
        scene.walls.push(...structuredClone(walls));
        scene.meshes.push(...structuredClone(meshes));
      }
      scene.slabs?.push(...structuredClone((source.slabs ?? []).filter((slab) => slab.entityId === id)));
      if ((source.openings ?? []).some((opening) => opening.entityId === id)) {
        scene.openings = [
          ...(scene.openings ?? []),
          ...structuredClone(
            (source.openings ?? []).filter((opening) => opening.entityId === id),
          ).map((opening) =>
            now.merged === undefined
              ? opening
              : mergedOpening(sides, opening, now.merged as unknown as MergedOpening, project),
          ),
        ];
      }
    }
  }
  withDetailValues(sides, target, records, parameters);
  // The windows and doors are on the Storey of their wall.
  const sceneOfWall = (id: string) =>
    project.scenes.find(({ walls }) => walls.some((wall) => wall.entityId === id));
  for (const scene of project.scenes) {
    for (const opening of scene.openings ?? []) {
      const host = sceneOfWall(opening.hostId);
      if (host !== undefined && host !== scene) {
        scene.openings = scene.openings?.filter((other) => other !== opening);
        host.openings = inRecordOrder([...openingsOf(host), opening]);
      }
    }
  }
  // In the order of their IDs, like the kernel's 3D Objects by record path.
  for (const scene of project.scenes) {
    scene.walls.sort((left, right) => order(left.entityId, right.entityId));
    scene.meshes.sort((left, right) => order(left.entityId, right.entityId));
  }
  const united = {
    ...sides.target,
    project,
    parameters,
    components: mergedComponents(sides, target, records),
  };
  return RECORDS_WITHOUT_HOST_KINDS.reduce<MockProjectState>(
    (state, { kind, withRecords }) =>
      withRecords(
        state,
        [...records]
          .filter(([, { record }]) => record.entityKind === kind)
          .sort(([left], [right]) => order(left, right))
          .map(([id, now]) => [id, now.merged ?? now.record.record!] as const),
      ),
    stairs.length === 0 && united.stairs === undefined ? united : withStairs(united, stairs),
  );
}

/**
 * `records`, the result, without the View Overrides of the components it no longer has although
 * one of `sides` does: they go with them, like in the kernel (#591).
 */
function withoutOverridesOfGone(
  records: Map<string, ResultRecord>,
  sides: readonly Records[],
): Map<string, ResultRecord> {
  return new Map(
    [...records].filter(([id, { record, merged }]) => {
      if (record.entityKind !== "viewOverride") {
        return true;
      }
      const { entityId } = viewOverrideOf(id, merged ?? record.record!);
      return (
        entityId === null || records.has(entityId) || !sides.some((side) => side.has(entityId))
      );
    }),
  );
}

/** The Base Storey in `record`, that of a wall; `null` without one. */
function baseStoreyOf(record: JsonValue): string | null {
  const { references } = record as { references?: { baseStorey?: string } };
  return references?.baseStorey ?? null;
}

/** What the record of an opening both sides changed says of its scene data. */
interface MergedOpening {
  readonly parameters: {
    readonly opening: { centerDistanceAlongHost: number; width: number; height: number };
    readonly sillHeight: number;
    readonly heightReference?: string;
  };
}

/** The scene data of `opening` of a side with the place and size of its merged record. */
function mergedOpening(
  sides: MockMergeSides,
  opening: SceneOpening,
  { parameters: { opening: measures, sillHeight, heightReference = "wallBase" } }: MergedOpening,
  project: MockProjectState["project"],
): SceneOpening {
  const of = (side: MockProjectState) =>
    findOpening(side, opening.entityId)?.opening as unknown as JsonValue | undefined;
  const both = merged3(of(sides.base), of(sides.target), of(sides.incoming), [], [], () => false);
  const scene = isObject(both) ? (both as unknown as SceneOpening) : opening;
  // Measured from something else, the record does not say the height above the floor of the wall.
  const bottom = heightReference === "wallBase" ? sillHeight : scene.bottom;
  const next: SceneOpening = {
    ...scene,
    centerDistance: measures.centerDistanceAlongHost,
    width: measures.width,
    bottom,
    top: roundCoordinate(bottom + measures.height),
  };
  const wall = project.scenes
    .flatMap(({ walls }) => walls)
    .find(({ entityId }) => entityId === next.hostId);
  return wall === undefined
    ? next
    : { ...next, ends: openingEnds(wall, next.centerDistance, next.width) };
}

/** The own values of the opening `id` both sides changed, key by key as `now` was answered. */
function mergedValues(sides: MockMergeSides, id: string, now: ResultRecord): MockWallParameters {
  const of = (side: MockProjectState) =>
    findOpening(side, id) === null
      ? undefined
      : (comparedValues(side, id) as unknown as JsonValue);
  const values = merged3(
    of(sides.base),
    of(sides.target),
    of(sides.incoming),
    [],
    [],
    (key) => now.takesIncoming?.(openingRecordPath(key)) ?? false,
  );
  return { ...sides[now.origin].parameters.get(id), ...(values as unknown as MockWallParameters) };
}

/**
 * Writes into `parameters`, those of the result `records`, the values of each detail of an opening
 * as its record or that of its `part` has them (#647), and the description of each `part`.
 */
function withDetailValues(
  sides: MockMergeSides,
  target: Records,
  records: Map<string, ResultRecord>,
  parameters: Map<string, MockWallParameters>,
): void {
  const parts = [...records.values()].flatMap((record) => {
    const slot = slotOf(records, record);
    return slot === null ? [] : [{ ...slot, json: jsonOf(record) }];
  });
  for (const [id, now] of records) {
    if (now !== target.get(id) && now.record.name === "Detail" && slotOf(records, now) !== null) {
      const { description } = jsonOf(now);
      if (typeof description === "string") {
        parameters.set(id, { description });
      } else {
        parameters.delete(id);
      }
    }
    const kind = openingKind(now);
    const inParts = parts.filter(({ host }) => host === id);
    if (kind === null || (now === target.get(id) && inParts.length === 0 && !hadParts(sides, id))) {
      continue;
    }
    const stored = (jsonOf(now).parameters ?? {}) as { [key: string]: JsonValue };
    for (const detail of OPENING_DETAILS.filter(({ host }) => host === kind)) {
      const json = inParts.find((part) => part.detail === detail)?.json ?? null;
      const values =
        json === null
          ? stored[detail.field]
          : (json.parameters as { [key: string]: JsonValue })[detail.field];
      const from = sides[now.origin];
      const known = recordedDetail(detail, comparedValues(from, id)) as JsonValue | undefined;
      if (now.merged === undefined && sameState(values, known)) {
        continue;
      }
      parameters.set(id, withRecordedDetail(detail, parameters.get(id) ?? {}, values));
    }
  }
}

/** Whether a side has promoted a detail of the opening `id`. */
function hadParts(sides: MockMergeSides, id: string): boolean {
  return [sides.base, sides.target, sides.incoming].some((side) => partsOf(side, id).length > 0);
}

/**
 * The Bauteil-Liste of the result: what no scene draws from the state of its side (#645), with the
 * values of both where both changed it.
 */
function mergedComponents(
  sides: MockMergeSides,
  target: Records,
  records: Map<string, ResultRecord>,
): MockProjectState["components"] {
  const listed = sides.target.components ?? [];
  const kept = listed.filter(({ id }) => !target.has(id) || records.get(id) === target.get(id));
  const changed = [...records]
    .filter(([id, now]) => now !== target.get(id))
    .flatMap(([id, now]) => {
      const entry = undrawnAmong(sides[now.origin].components).find((other) => other.id === id);
      const slot = slotOf(records, now);
      if (entry === undefined && slot !== null) {
        // The values another side has in the opening, in the `part` of this one (#647).
        const { host: hostId, detail } = slot;
        return [{ id, objectType: "part", name: detail.label, hostId, detail: detail.name }];
      }
      return entry === undefined
        ? []
        : [now.merged === undefined ? entry : listedAs(entry, now.merged)];
    });
  return sides.target.components === undefined && changed.length === 0
    ? undefined
    : [...kept, ...changed].sort((left, right) => order(left.id, right.id));
}

/** The scene data of a wall both sides changed, field by field like its record. */
function mergedWall(
  base: SceneWall | undefined,
  target: SceneWall | undefined,
  incoming: SceneWall | undefined,
  takesIncoming: (path: string) => boolean,
): SceneWall | undefined {
  const wall = merged3(
    base as unknown as JsonValue,
    target as unknown as JsonValue,
    incoming as unknown as JsonValue,
    [],
    [],
    takesIncoming,
  );
  return wall as unknown as SceneWall | undefined;
}

/** The record-like values of three sides merged, see {@link merged3}. */
function merged(
  base: SideRecord | undefined,
  target: SideRecord | undefined,
  incoming: SideRecord | undefined,
  conflicts: ParameterConflict[],
  takesIncoming: (path: string) => boolean = () => false,
): JsonValue | undefined {
  const value = (record: SideRecord | undefined) =>
    record === undefined ? undefined : (record.record.record ?? record.record.text);
  const sides = [value(base), value(target), value(incoming)] as const;
  const [, now, theirs] = sides;
  const own: ParameterConflict[] = [];
  const json = merged3(...sides, [], own, takesIncoming);
  if (!isObject(json) || !isObject(now) || !isObject(theirs) || !movedApart(...sides)) {
    conflicts.push(...own);
    return json;
  }
  // Where a component stands is one decision, like `PLACE` in the kernel (#645).
  const path = "references.hostRef";
  conflicts.push(...own.filter((conflict) => !PLACE.includes(conflict.path)), {
    path,
    base: stateOf(valueAt(sides[0], path)),
    target: stateOf(valueAt(now, path)),
    incoming: stateOf(valueAt(theirs, path)),
    answer: null,
  });
  return { ...json, ...placeOf(takesIncoming(path) ? theirs : now) };
}

/** The fields that say where a component stands, that of the host first (ADR 0022). */
const PLACE: readonly string[] = [
  "references.hostRef",
  "role",
  "references.baseStorey",
  "placement.coordinateFrame",
];

function valueAt(json: JsonValue | undefined, path: string): JsonValue | undefined {
  return path
    .split(".")
    .reduce<JsonValue | undefined>((value, key) => (isObject(value) ? value[key] : undefined), json);
}

/**
 * Whether both sides changed where a component no scene draws stands and it has another host on
 * each; the values of the others name no role.
 */
function movedApart(
  base: JsonValue | undefined,
  target: JsonValue | undefined,
  incoming: JsonValue | undefined,
): boolean {
  const differ = (left: JsonValue | undefined, right: JsonValue | undefined, paths = PLACE) =>
    paths.some((path) => !sameState(valueAt(left, path), valueAt(right, path)));
  return (
    valueAt(target, "role") !== undefined &&
    differ(target, incoming, PLACE.slice(0, 1)) &&
    differ(base, target) &&
    differ(base, incoming)
  );
}

/** Whether both are missing or both have the same value. */
function sameState(left: JsonValue | undefined, right: JsonValue | undefined): boolean {
  return left === undefined || right === undefined ? left === right : sameJson(left, right);
}

/**
 * The three-way merge of the kernel (`three_way.rs`): where only one side changed a value, its
 * value; objects key by key; where both changed it differently, a contradiction and the
 * target's value, or the incoming one where `takesIncoming` its path. A missing value is not
 * `null`.
 */
export function merged3(
  base: JsonValue | undefined,
  target: JsonValue | undefined,
  incoming: JsonValue | undefined,
  path: string[],
  conflicts: ParameterConflict[],
  takesIncoming: (path: string) => boolean,
): JsonValue | undefined {
  if (sameState(target, incoming) || sameState(incoming, base)) {
    return target;
  }
  if (sameState(target, base)) {
    return incoming;
  }
  if (isObject(target) && isObject(incoming) && (base === undefined || isObject(base))) {
    const old = (base ?? {}) as { [key: string]: JsonValue };
    // A reference and own values of a Saved View are one value (#594).
    const oneValue =
      path.length > 0
        ? []
        : EXCLUSIVE_FIELDS.filter(([, own]) => own in target !== own in incoming);
    const keys = [
      ...Object.keys(target),
      ...Object.keys(incoming).filter((key) => !(key in target)),
      ...Object.keys(old).filter((key) => !(key in target) && !(key in incoming)),
    ];
    const out: { [key: string]: JsonValue } = {};
    const taken = new Set<string>();
    for (const key of keys) {
      const fields = oneValue.find((fields) => fields.includes(key));
      if (fields !== undefined) {
        if (!taken.has(fields[0])) {
          taken.add(fields[0]);
          Object.assign(out, mergedOne(fields, old, target, incoming, conflicts, takesIncoming));
        }
        continue;
      }
      const value = merged3(old[key], target[key], incoming[key], [...path, key], conflicts, takesIncoming);
      if (value !== undefined) {
        out[key] = value;
      }
    }
    return out;
  }
  const key = path.join(".");
  conflicts.push({
    path: key,
    base: stateOf(base),
    target: stateOf(target),
    incoming: stateOf(incoming),
    answer: null,
  });
  return takesIncoming(key) ? incoming : target;
}

/**
 * The field and the value the sides have in one of `fields`, a reference and own values, merged as
 * one value like {@link merged3}; a contradiction has the path of the reference.
 */
function mergedOne(
  [reference, own]: readonly [string, string],
  base: Record<string, JsonValue>,
  target: Record<string, JsonValue>,
  incoming: Record<string, JsonValue>,
  conflicts: ParameterConflict[],
  takesIncoming: (path: string) => boolean,
): Record<string, JsonValue> {
  const side = (record: Record<string, JsonValue>): Record<string, JsonValue> => {
    const field = [own, reference].find((field) => field in record);
    return field === undefined ? {} : { [field]: record[field] };
  };
  const [old, mine, theirs] = [side(base), side(target), side(incoming)];
  if (sameJson(theirs, old)) {
    return mine;
  }
  if (sameJson(mine, old)) {
    return theirs;
  }
  const state = (of: Record<string, JsonValue>) => stateOf(Object.values(of)[0]);
  conflicts.push({
    path: reference,
    base: state(old),
    target: state(mine),
    incoming: state(theirs),
    answer: null,
  });
  return takesIncoming(reference) ? theirs : mine;
}

function isObject(value: JsonValue | undefined): value is { [key: string]: JsonValue } {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function stateOf(value: JsonValue | undefined): ParameterState {
  return value === undefined ? { state: "missing" } : { state: "set", value };
}

/**
 * The first ID both the target and the incoming branch of `sides` created since the common state
 * with different records, like `MergeSession::start` of the kernel: the merge does not start
 * then, with the core's message; `null` if there is none. Not an ID `sameEntity` names, the same
 * object on both sides (the kernel's same `branchId`, #453), whose differences are
 * contradictions.
 */
export function sameNewId(
  sides: MockMergeSides,
  sameEntity: (id: string) => boolean = () => false,
): string | null {
  const base = objects(sides.base, "base");
  const target = objects(sides.target, "target");
  for (const [id, mine] of objects(sides.incoming, "incoming")) {
    if (!base.has(id) && target.has(id) && !same(target.get(id), mine) && !sameEntity(id)) {
      return id;
    }
  }
  return null;
}

/** The core's message when both branches created another entity `id` (ADR 0019). */
export function sameNewIdMessage(id: string): string {
  return `Der Merge bricht ab: ${id} ist auf beiden Seiten neu angelegt, aber nicht dasselbe Objekt.`;
}

/**
 * The merge of `sides` into `main` with the target's own new Main IDs moved up (#463, the
 * exception of rule 4 of ADR 0019), like `MergeSession::start_into_main` of the kernel: an ID
 * both the target and the incoming branch created since the common state with different
 * records gets, in the target, the next number of its prefix, in the order of the IDs; one more
 * than the highest of `numbers` (the counters of the three states) and every Main ID of the
 * target and the incoming branch. The sides with the target renamed, and the IDs old and new.
 */
export function moveOwnNewIds(
  sides: MockMergeSides,
  numbers: ReadonlyMap<string, number>,
  sameEntity: (id: string) => boolean = () => false,
): { sides: MockMergeSides; moved: [string, string][] } {
  const base = objects(sides.base, "base");
  const target = objects(sides.target, "target");
  const incoming = objects(sides.incoming, "incoming");
  const highest = new Map(numbers);
  for (const id of [...target.keys(), ...incoming.keys()]) {
    const form = idForm(id);
    if (form?.kind === "main") {
      highest.set(form.prefix, Math.max(highest.get(form.prefix) ?? 0, form.number));
    }
  }
  const moved: [string, string][] = [];
  for (const id of [...incoming.keys()].sort(order)) {
    const form = idForm(id);
    if (
      form?.kind !== "main" ||
      base.has(id) ||
      !target.has(id) ||
      same(target.get(id), incoming.get(id)) ||
      sameEntity(id)
    ) {
      continue;
    }
    const number = (highest.get(form.prefix) ?? 0) + 1;
    highest.set(form.prefix, number);
    moved.push([id, `${form.prefix}-${String(number).padStart(3, "0")}`]);
  }
  return { sides: { ...sides, target: renamedState(sides.target, new Map(moved)) }, moved };
}

/**
 * The merge result `state` arriving in `main` (#458, ADR 0019), like `finish_into_main` of the
 * kernel: every object and record without host with a Branch ID gets the next Main ID of its
 * prefix, hosts and those without host first, then subblocks level by level, so each after its
 * host (#645), each by `created` (the order of
 * the commit that created it, smaller first) and then by Branch ID; one more than the highest of
 * `numbers` and every Main ID of the state. The state with the IDs and references renamed, the
 * Branch IDs with their Main IDs in the order given, and the numbers after.
 */
export function switchToMainIds(
  state: MockProjectState,
  numbers: ReadonlyMap<string, number>,
  created: (id: string) => number,
): { state: MockProjectState; mainIds: [string, string][]; numbers: Map<string, number> } {
  const records = objects(state, "target");
  const branchIds = [...records.keys()]
    .filter((id) => idForm(id)?.kind === "branch")
    .sort(
      (left, right) =>
        ancestors(left, records).length - ancestors(right, records).length ||
        created(left) - created(right) ||
        order(left, right),
    );
  const highest = new Map(numbers);
  for (const id of records.keys()) {
    const form = idForm(id);
    if (form?.kind === "main") {
      highest.set(form.prefix, Math.max(highest.get(form.prefix) ?? 0, form.number));
    }
  }
  const mainIds: [string, string][] = [];
  for (const id of branchIds) {
    const prefix = idForm(id)!.prefix;
    const number = (highest.get(prefix) ?? 0) + 1;
    highest.set(prefix, number);
    mainIds.push([id, `${prefix}-${String(number).padStart(3, "0")}`]);
  }
  return { state: renamedState(state, new Map(mainIds)), mainIds, numbers: highest };
}

/**
 * The three sides of a merge with every object one of them has under its Main ID recognised by
 * its Branch ID (#459), like `MergeSession::start` of the kernel: the sides that still have a
 * Branch ID of `mainIds` (Branch ID → Main ID) get the Main ID, with every reference.
 */
export function recognisedByBranchId(
  sides: MockMergeSides,
  mainIds: ReadonlyMap<string, string>,
): MockMergeSides {
  return {
    base: renamedState(sides.base, mainIds),
    target: renamedState(sides.target, mainIds),
    incoming: renamedState(sides.incoming, mainIds),
  };
}

/** The number of `id` if it is `<prefix>-<digits>`, `null` otherwise. */
export function numberOf(id: string, prefix: string): number | null {
  const digits = id.startsWith(`${prefix}-`) ? id.slice(prefix.length + 1) : "";
  return /^\d+$/.test(digits) ? Number(digits) : null;
}

/**
 * `state` with the IDs of `renamed` renamed wherever its scene data names a 3D Object, and in
 * its Project Records without host (see {@link RECORDS_WITHOUT_HOST_KINDS}).
 */
export function renamedState(state: MockProjectState, renamed: ReadonlyMap<string, string>): MockProjectState {
  if (renamed.size === 0) {
    return state;
  }
  const rename = (value: unknown, key: string): unknown => {
    if (typeof value === "string") {
      return REFERENCE_KEYS.has(key) ? (renamed.get(value) ?? value) : value;
    }
    if (Array.isArray(value)) {
      return value.map((item) => rename(item, key));
    }
    if (typeof value === "object" && value !== null) {
      return Object.fromEntries(Object.entries(value).map(([field, item]) => [field, rename(item, field)]));
    }
    return value;
  };
  const withScenes: MockProjectState = {
    ...state,
    project: rename(state.project, "") as MockProjectState["project"],
    components: state.components?.map((entry) => ({
      ...entry,
      id: renamed.get(entry.id) ?? entry.id,
      hostId: entry.hostId == null ? entry.hostId : (renamed.get(entry.hostId) ?? entry.hostId),
    })),
    parameters: new Map([...state.parameters].map(([id, values]) => [renamed.get(id) ?? id, values])),
    lockedForAi: new Set([...state.lockedForAi].map((id) => renamed.get(id) ?? id)),
    ...(state.stairs === undefined
      ? {}
      : {
          stairs: withStairs(
            state,
            state.stairs.map((stair) => ({ ...stair, id: renamed.get(stair.id) ?? stair.id })),
          ).stairs,
        }),
  };
  return RECORDS_WITHOUT_HOST_KINDS.reduce(
    (now, { withRenamed }) => withRenamed(now, (id) => renamed.get(id) ?? id),
    withScenes,
  );
}

/** The hosts of `id` in `records`, from its own up to the topmost. */
function ancestors(id: string, records: Records): string[] {
  const out: string[] = [];
  let current = records.get(id)?.record.hostId ?? null;
  while (current !== null && current !== id && !out.includes(current)) {
    out.push(current);
    current = records.get(current)?.record.hostId ?? null;
  }
  return out;
}

/** Every component in `records` whose host is `id` or one of these, at any depth. */
function descendants(id: string, records: ReadonlyMap<string, SideRecord>): string[] {
  const found: string[] = [];
  let frontier = [id];
  while (frontier.length > 0) {
    const next: string[] = [];
    for (const [other, { record }] of records) {
      if (record.hostId !== null && frontier.includes(record.hostId) && other !== id && !found.includes(other)) {
        found.push(other);
        next.push(other);
      }
    }
    frontier = next;
  }
  return found;
}

/**
 * The common state `base` of a merge with the objects `branchIds` a take-over into `main` brought
 * since, as `source` (the state of its source commit) has them, under their Branch IDs; like
 * `base_with_take_overs` of the kernel (#453): a take-over makes no merge commit, so without it
 * both sides would have the object as new once one of them changed it.
 */
export function withTakenOver(
  base: MockProjectState,
  source: MockProjectState,
  branchIds: readonly string[],
): MockProjectState {
  const records = objects(base, "target");
  const theirs = objects(source, "incoming");
  const out = new Map<string, ResultRecord>(records);
  for (const id of branchIds) {
    const record = theirs.get(id);
    if (record !== undefined && !records.has(id)) {
      out.set(id, record);
    }
  }
  return resultState({ base, target: base, incoming: source }, records, out);
}

/** What „Aus Branch übernehmen“ (#389) makes of the current state, see {@link takeOver}. */
export interface MockTakeOver {
  readonly state: MockProjectState;
  /** The IDs new in the current branch, in the order taken. */
  readonly created: readonly string[];
}

/**
 * „Aus Branch übernehmen“ (#389) of `entityIds` of the other branch `source` (`sides.incoming`)
 * into the current branch `target` (`sides.target`), against their common state `sides.base`,
 * like `take_over_from_branch` of the kernel: a host with everything in it as the other branch
 * has it, the same component replaced, a new one with its ID; one whose ID the current branch
 * gave another component is refused (ADR 0019, no renumbering). The kernel's text for an ID
 * the other branch lacks and a subblock whose host the current branch lacks. The mock knows no
 * joins.
 */
export function takeOver(
  given: MockMergeSides,
  entityIds: readonly string[],
  source: string,
  target: string,
  sameEntityBefore: (id: string) => boolean = () => false,
): MockTakeOver | string {
  if (entityIds.length === 0) {
    return "invalid change: taking over needs at least one 3D Object";
  }
  // A detail promoted here keeps its ID, that of the other branch goes into it (#647).
  const onePart = onePartEach(given, "targetAlways", new Map(), sameEntityBefore);
  if (typeof onePart === "string") {
    return `${onePart} gibt es in ${target} schon als anderes Bauteil.`;
  }
  const { sides } = onePart;
  const sameEntity = (id: string) => sameEntityBefore(id) || onePart.same.has(id);
  const base = objects(sides.base, "base");
  const current = objects(sides.target, "target");
  const other = objects(sides.incoming, "incoming");
  const taken: string[] = [];
  for (const chosen of entityIds) {
    const id = onePart.incoming.get(chosen) ?? chosen;
    if (!other.has(id)) {
      return `invalid change: ${chosen} is no 3D Object on ${source}`;
    }
    for (const inside of [id, ...descendants(id, other)]) {
      if (!taken.includes(inside)) {
        taken.push(inside);
      }
    }
  }
  for (const id of taken) {
    const host = other.get(id)!.record.hostId;
    if (host !== null && !taken.includes(host) && !current.has(host)) {
      return `${other.get(host)?.record.name ?? "Bauteil"} ${host} fehlt in ${target}; übernimm sie mit`;
    }
  }
  // One taken over before is the same object, whose record is replaced (#453).
  const another = taken.find(
    (id) => !base.has(id) && current.has(id) && !same(current.get(id), other.get(id)) && !sameEntity(id),
  );
  if (another !== undefined) {
    return `${another} gibt es in ${target} schon als anderes Bauteil.`;
  }
  const records = new Map<string, ResultRecord>(current);
  for (const id of taken) {
    // What the other branch deleted in a host since the common state goes with it.
    for (const inside of descendants(id, current)) {
      if (base.has(inside) && !other.has(inside)) {
        records.delete(inside);
      }
    }
  }
  for (const id of taken) {
    records.set(id, other.get(id)!);
  }
  new MergeDetails(sides, { base, target: current, incoming: other }).takenOver(records, taken, [
    base,
    current,
    other,
  ]);
  return {
    state: resultState(sides, current, withoutOverridesOfGone(records, [current])),
    created: taken.filter((id) => !current.has(id)),
  };
}
