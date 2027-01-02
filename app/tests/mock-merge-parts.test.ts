import { expect, test } from "vitest";

import type { ErrorMessage, MergeAnswer, ParameterValue, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject, mockStoreyScene } from "../src/backend/MockBackendClient";

/*
 * Geförderte Details in den Working Changes und im Merge (#647) im Mock wie im Kern
 * (`crates/project-kernel/tests/merge_parts.rs`, #645): Die Werte eines Details gehen nicht
 * verloren und stehen nicht doppelt, wo immer eine Seite sie hat.
 */

const FOLDER = "C:/Projekte/Musterhaus";

type Edit = (backend: MockBackendClient) => Promise<void>;

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

const width =
  (value: number, id = "window-001"): Edit =>
  async (backend) =>
    set(id, "frame.width", value)(backend);

const set =
  (id: string, key: string, value: ParameterValue): Edit =>
  async (backend) => {
    expect(ok(await backend.changeObjectParameters([id], [{ key, value }])).message).toBeNull();
  };

const promote =
  (part = "frame"): Edit =>
  async (backend) => {
    expect(ok(await backend.promotePart({ entityId: "window-001", part })).message).toBeNull();
  };

const demote: Edit = async (backend) => {
  const [id] = await parts(backend);
  expect(ok(await backend.demotePart(id!)).message).toBeNull();
};

const moveLoose =
  (hostRef: string | null): Edit =>
  async (backend) => {
    ok(await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef }));
  };

const fill: Edit = async (backend) => moveLoose((await parts(backend))[0]!)(backend);

/** The IDs of the promoted details of window-001. */
async function parts(backend: MockBackendClient): Promise<string[]> {
  return ok(await backend.componentList())
    .filter(({ objectType, hostId }) => objectType === "part" && hostId === "window-001")
    .map(({ id }) => id);
}

async function hostOf(backend: MockBackendClient, id: string): Promise<string | null> {
  return ok(await backend.componentList()).find((entry) => entry.id === id)?.hostId ?? null;
}

async function value(backend: MockBackendClient, key: string, id = "window-001") {
  return ok(await backend.objectParameters([id])).find((parameter) => parameter.key === key)?.value;
}

/** wall-001 with window-001 and the loose freeform-001 after `before`, committed on `main`. */
async function committed(before: Edit[] = []): Promise<MockBackendClient> {
  const project = mockProject(FOLDER, "Musterhaus");
  project.scenes = [
    mockStoreyScene("storey-ground", [
      { entityId: "wall-001", start: { x: 0, y: 0 }, end: { x: 8, y: 0 } },
    ]),
  ];
  const backend = new MockBackendClient({
    folders: {
      [FOLDER]: {
        project,
        components: [{ id: "freeform-001", objectType: "freeform", name: "Kasten" }],
      },
    },
  });
  ok(await backend.openProject(FOLDER));
  ok(
    await backend.createWindow({
      hostRef: "wall-001",
      distance: 2,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "sillInterior", value: true }],
    }),
  );
  for (const edit of before) {
    await edit(backend);
  }
  ok(await backend.modelCommit("Ausgangsstand", ""));
  return backend;
}

/** `committed` with `target` on the current branch `a` and `incoming` on `b`. */
async function branches(
  before: Edit[],
  target: Edit[],
  incoming: Edit[],
): Promise<MockBackendClient> {
  const backend = await committed(before);
  for (const [branch, edits] of [
    ["b", incoming],
    ["a", target],
  ] as const) {
    ok(await backend.switchBranch("main"));
    ok(await backend.createBranch(branch, null));
    ok(await backend.switchBranch(branch));
    for (const edit of edits) {
      await edit(backend);
    }
    // Without a change of its own there would be nothing to merge.
    ok(
      await backend.createWall({
        baseStorey: "storey-ground",
        start: [0, branch === "a" ? 5 : 9],
        end: [4, branch === "a" ? 5 : 9],
        parameters: [],
      }),
    );
    ok(await backend.modelCommit(branch, ""));
  }
  return backend;
}

/** Starts the merge of `b`, keeps and takes what is no question and gives the entries of step 2. */
async function started(backend: MockBackendClient) {
  ok(await backend.mergeStart("b"));
  ok(await backend.mergeKeepAll());
  return ok(await backend.mergeTakeAllWithoutConflict()).step2;
}

test("the Working Changes name the values of a promoted detail at the detail", async () => {
  const backend = await committed();
  await promote()(backend);
  const changes = async () =>
    ok(await backend.workingChanges()).entries.map(({ entityId, operation, parameters }) => [
      entityId,
      operation,
      parameters.map(({ path, label }) => [path, label]),
    ]);
  // The window has its frame no longer in its file.
  expect(await changes()).toEqual([
    ["window-001", "updated", [["parameters.frame", undefined]]],
    ["part-001", "created", []],
  ]);

  ok(await backend.modelCommit("Rahmen gefördert", ""));
  await set("part-001", "frame.depth", 0.09)(backend);
  expect(await changes()).toEqual([
    ["part-001", "updated", [["parameters.frame.depth", "Rahmentiefe"]]],
  ]);
  await set("window-001", "glazing.panes", 3)(backend);
  expect((await changes()).slice(-1)).toEqual([
    ["window-001", "updated", [["parameters.glazing.panes", "Scheiben"]]],
  ]);
});

test("a width changed on one side lands in the part the other side promoted", async () => {
  for (const [target, incoming] of [
    [[promote()], [width(0.09)]],
    [[width(0.09)], [promote()]],
  ]) {
    const backend = await branches([], target!, incoming!);
    await started(backend);
    ok(await backend.mergeFinish());
    expect(await parts(backend)).toHaveLength(1);
    expect(await value(backend, "frame.width")).toBe(0.09);
    expect(await value(backend, "sillInterior")).toBe(true);
  }
});

test("a contradiction about a promoted frame is about the one value", async () => {
  for (const [answer, expected] of [
    ["target", 0.09],
    ["incoming", 0.11],
  ] as const) {
    for (const promoted of ["target", "incoming"] as const) {
      const backend = await branches(
        [],
        [...(promoted === "target" ? [promote()] : []), set("window-001", "frame.depth", 0.09)],
        [...(promoted === "incoming" ? [promote()] : []), set("window-001", "frame.depth", 0.11)],
      );
      const step2 = await started(backend);
      const conflicts = step2.flatMap((entry) =>
        entry.conflicts.map(({ path }) => [entry.key.slice(0, 8), path]),
      );
      expect(conflicts).toEqual([
        [promoted === "target" ? "chg:part" : "new:part", "parameters.frame.depth"],
      ]);
      const key = step2.find((entry) => entry.conflicts.length > 0)!.key;
      ok(await backend.mergeAnswer(`${key}|parameters.frame.depth`, answer));
      ok(await backend.mergeFinish());
      expect(await value(backend, "frame.depth")).toBe(expected);
      expect(await parts(backend)).toHaveLength(1);
    }
  }
});

test("a window measured from the project zero keeps its height if both sides changed it", async () => {
  const raise: Edit = async (backend) => {
    const storeys = [{ id: "storey-ground", name: "Erdgeschoss", elevation: 1, height: 3 }];
    ok(await backend.changeStoreys(storeys));
  };
  const backend = await branches(
    [raise, set("window-001", "heightReference", "projectZero"), set("window-001", "sillHeight", 1.8)],
    [set("window-001", "width", 0.8)],
    [set("window-001", "frame.depth", 0.09)],
  );
  await started(backend);
  ok(await backend.mergeFinish());
  expect(await value(backend, "width")).toBe(0.8);
  expect(await value(backend, "frame.depth")).toBe(0.09);
  expect(await value(backend, "sillHeight")).toBe(1.8);
});

test("a wall moved to another storey on one side and changed on the other is there once", async () => {
  const upper: Edit = async (backend) => {
    ok(
      await backend.changeStoreys([
        { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
        { id: null, name: "Obergeschoss", elevation: 3, height: 3 },
      ]),
    );
  };
  const move: Edit = async (backend) => {
    ok(await backend.moveToStoreys(["wall-001"], ["storey-001"], false));
  };
  for (const [target, incoming] of [
    [[set("wall-001", "height", 2.5)], [move]],
    [[move], [set("wall-001", "height", 2.5)]],
    [[], [move]],
  ]) {
    const backend = await branches([upper, promote()], target!, incoming!);
    await started(backend);
    const { scenes } = ok(await backend.mergeFinish());
    const placed = scenes.map(({ storeyId, walls, openings }) => [
      storeyId,
      walls.filter(({ entityId }) => entityId === "wall-001").length,
      (openings ?? []).map(({ entityId }) => entityId),
    ]);
    expect(placed).toEqual([
      ["storey-ground", 0, []],
      ["storey-001", 1, ["window-001"]],
    ]);
    if (target!.length + incoming!.length > 1) {
      expect(await value(backend, "height", "wall-001")).toBe(2.5);
    }
  }
});

test("both promoted leaves one part, and what sits in the other moves over", async () => {
  const backend = await branches([], [promote(), width(0.09)], [promote(), fill]);
  const own = await parts(backend);
  await started(backend);
  ok(await backend.mergeFinish());
  expect(await parts(backend)).toEqual(own);
  expect(await hostOf(backend, "freeform-001")).toBe(own[0]);
  expect(await value(backend, "frame.width")).toBe(0.09);
});

test("into main the part gets one Main ID, also if main promoted the frame meanwhile", async () => {
  for (const onMain of [[], [promote("glazing"), promote()]] as Edit[][]) {
    const backend = await branches([], [], [promote(), fill, width(0.09)]);
    ok(await backend.switchBranch("main"));
    for (const edit of onMain) {
      await edit(backend);
    }
    if (onMain.length > 0) {
      ok(await backend.modelCommit("Auf main", ""));
    }
    await started(backend);
    ok(await backend.mergeFinish());
    const frame = onMain.length > 0 ? "part-002" : "part-001";
    expect(await parts(backend)).toEqual(onMain.length > 0 ? ["part-001", frame] : [frame]);
    expect(await hostOf(backend, "freeform-001")).toBe(frame);
    expect(await value(backend, "frame.width", frame)).toBe(0.09);
  }
});

test("taken back against changed or filled is one question with two valid answers", async () => {
  for (const [index, change] of [width(0.09), fill].entries()) {
    for (const backInTarget of [true, false]) {
      for (const answer of ["take", "skip"] as MergeAnswer[]) {
        const backend = await branches(
          [promote()],
          [backInTarget ? demote : change],
          [backInTarget ? change : demote],
        );
        const key = backInTarget ? "res:part-001" : "del:part-001";
        const step2 = await started(backend);
        const open = step2.filter(({ status }) => status.status === "open");
        expect(open.map((entry) => entry.key)).toEqual([key]);
        expect(open[0]!.against).not.toEqual([]);
        ok(await backend.mergeAnswer(key, answer));
        ok(await backend.mergeTakeAllWithoutConflict());
        ok(await backend.mergeFinish());
        const stays = (answer === "take") === backInTarget;
        expect(await parts(backend)).toEqual(stays ? ["part-001"] : []);
        expect(await hostOf(backend, "freeform-001")).toBe(
          index === 1 && stays ? "part-001" : null,
        );
        if (index === 0 && (stays || !backInTarget)) {
          expect(await value(backend, "frame.width")).toBe(0.09);
        }
      }
    }
  }
});

test("a sill switched off here and promoted there is a question", async () => {
  const off = set("window-001", "sillInterior", false);
  for (const offInTarget of [true, false]) {
    for (const answer of ["take", "skip"] as MergeAnswer[]) {
      const backend = await branches(
        [],
        [offInTarget ? off : promote("sill-interior")],
        [offInTarget ? promote("sill-interior") : off],
      );
      const open = (await started(backend)).filter(({ status }) => status.status === "open");
      expect(open).toHaveLength(1);
      expect(open[0]!.key.slice(0, 8)).toBe(offInTarget ? "res:part" : "del:part");
      ok(await backend.mergeAnswer(open[0]!.key, answer));
      ok(await backend.mergeFinish());
      const stays = (answer === "take") === offInTarget;
      expect(await parts(backend)).toHaveLength(stays ? 1 : 0);
      expect(await value(backend, "sillInterior")).toBe(stays);
    }
  }
});

test("a promotion not kept or not taken leaves the window as it was", async () => {
  for (const inTarget of [true, false]) {
    const backend = await branches([], inTarget ? [promote()] : [], inTarget ? [] : [promote()]);
    const before = ok(await backend.mergeStart("b"));
    const step1 = before.step1.filter(({ entityId }) => !entityId.startsWith("wall"));
    expect(step1.map(({ key }) => key.slice(0, 8))).toEqual(inTarget ? ["new:part"] : []);
    if (inTarget) {
      ok(await backend.mergeAnswer(step1[0]!.key, "revert"));
    }
    ok(await backend.mergeKeepAll());
    const { step2 } = ok(await backend.mergeState())!;
    if (!inTarget) {
      ok(await backend.mergeAnswer(step2.find(({ key }) => key.startsWith("new:part"))!.key, "skip"));
    }
    const state = ok(await backend.mergeTakeAllWithoutConflict());
    expect(state.result!.entries.filter(({ entityId }) => entityId === "window-001")).toEqual([]);
    ok(await backend.mergeFinish());
    expect(await parts(backend)).toEqual([]);
  }
});

test("a promoted frame of a window the other side emptied goes back by omitting it", async () => {
  const backend = await branches([], [set("window-001", "windowKind", "empty")], [promote()]);
  await started(backend);
  const state = ok(await backend.mergeState())!;
  expect(state.result!.canFinish).toBe(false);
  const [part] = state.result!.fixable;
  expect(part).toMatch(/^part/);
  ok(await backend.mergeFix(part!, { kind: "omit" }));
  ok(await backend.mergeFinish());
  expect(await parts(backend)).toEqual([]);
});

test("a window taken over brings its frame to where it stands here", async () => {
  for (const [here, there, count, expected] of [
    [[promote()], [width(0.09)], 1, 0.09],
    [[width(0.09)], [promote()], 1, 0.07],
    [[promote(), fill], [promote(), width(0.09)], 1, 0.09],
    [[], [width(0.09)], 0, 0.09],
  ] as [Edit[], Edit[], number, number][]) {
    const backend = await branches([], here, there);
    const own = await parts(backend);
    const inside = await hostOf(backend, "freeform-001");
    const taken = ok(await backend.takeOverFromBranch("b", ["window-001"]));
    expect(taken.message).toBeNull();
    const now = await parts(backend);
    expect(now).toHaveLength(count);
    if (own.length > 0) {
      expect(now).toEqual(own);
    }
    expect(await value(backend, "frame.width")).toBe(expected);
    expect(await hostOf(backend, "freeform-001")).toBe(inside);
  }
});
