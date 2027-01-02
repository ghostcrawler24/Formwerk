import { expect, test } from "vitest";

import type { ChangeResult, ComponentEntry, ErrorMessage, Result } from "../src/backend/BackendClient";
import { MockBackendClient, mockProject } from "../src/backend/MockBackendClient";

/*
 * „Detail fördern“ und „Detail zurücknehmen“ (#647) im Mock wie im Kern
 * (`crates/project-kernel/tests/part_promotion.rs` und `part_with_opening.rs`).
 */

const FOLDER = "C:/Projekte/Musterhaus";

function ok<T>(result: Result<T, ErrorMessage>): T {
  if (result.status !== "ok") {
    throw new Error(result.error.message);
  }
  return result.data;
}

function accepted(result: Result<ChangeResult, ErrorMessage>): ChangeResult {
  const data = ok(result);
  expect(data.message).toBeNull();
  expect(data.status).toBe("accepted");
  return data;
}

/** The text of the error `result` is. */
function errorOf(result: Result<unknown, ErrorMessage>): string {
  expect(result.status).toBe("error");
  return result.status === "error" ? result.error.message : "";
}

/** wall-001 with window-001, whose inner sill is on, and door-001; beside them `components`. */
async function openBackend(components: ComponentEntry[] = []): Promise<MockBackendClient> {
  const backend = new MockBackendClient({
    folders: { [FOLDER]: { project: mockProject(FOLDER, "Musterhaus"), components } },
  });
  ok(await backend.openProject(FOLDER));
  accepted(
    await backend.createWall({
      baseStorey: "storey-ground",
      start: [0, 0],
      end: [8, 0],
      parameters: [
        { key: "height", value: 2.8 },
        { key: "thickness", value: 0.24 },
      ],
      connections: { start: [], end: [] },
    }),
  );
  accepted(
    await backend.createWindow({
      hostRef: "wall-001",
      distance: 1.5,
      anchor: "center",
      exteriorSide: "left",
      parameters: [{ key: "sillInterior", value: true }],
    }),
  );
  accepted(
    await backend.createDoor({
      hostRef: "wall-001",
      distance: 5,
      anchor: "center",
      hingeSide: "left",
      swingSide: "left",
      parameters: [],
    }),
  );
  return backend;
}

const promote = (backend: MockBackendClient, entityId: string, part: string) =>
  backend.promotePart({ entityId, part });

/** What is no wall, window or door in the Bauteil-Liste, with its host. */
async function subblocks(backend: MockBackendClient): Promise<string[]> {
  return ok(await backend.componentList())
    .filter(({ objectType }) => !["wall", "window", "door", "slab"].includes(objectType))
    .map(({ id, hostId }) => `${id} in ${hostId ?? null}`);
}

const entriesOf = ({ entries }: ChangeResult) =>
  entries.map(({ entityId, operation, recordPath }) => [operation, entityId, recordPath]);

test("a promoted frame is a component of its own in its window, in one Undo Step", async () => {
  const backend = await openBackend();

  const promoted = accepted(await promote(backend, "window-001", "frame"));

  expect(promoted.state.undo).toBe("Detail fördern");
  expect(entriesOf(promoted)).toEqual([
    ["updated", "window-001", "objects/wall-001/window-001.json"],
    ["created", "part-001", "objects/wall-001/part-001.json"],
  ]);
  const [part] = ok(await backend.componentList()).filter(({ id }) => id === "part-001");
  expect(part).toMatchObject({
    objectType: "part",
    name: "Rahmen",
    hostId: "window-001",
    storeyId: "storey-ground",
  });
  const window = promoted.state.allStoreysScene.meshes.find(
    ({ entityId }) => entityId === "window-001",
  );
  expect(window?.parts).toEqual([{ entityId: "part-001", groups: ["frame"], aiAccess: "free" }]);

  const undone = accepted(await backend.undo());
  expect(await subblocks(backend)).toEqual([]);
  expect(undone.state.redo).toBe("Detail fördern");
  // The number is out, so the next detail gets the next one.
  accepted(await promote(backend, "window-001", "frame"));
  expect(await subblocks(backend)).toEqual(["part-002 in window-001"]);
});

test("each detail an opening has is there to promote, once, with its name", async () => {
  const backend = await openBackend();
  const details = async (id: string) =>
    ok(await backend.openingDetails(id)).map(({ name, label, partId }) => [name, label, partId]);

  expect(await details("window-001")).toEqual([
    ["frame", "Rahmen", null],
    ["glazing", "Verglasung", null],
    ["sill-interior", "Fensterbank innen", null],
  ]);
  expect(await details("door-001")).toEqual([
    ["door-frame", "Zarge", null],
    ["leaf", "Türblatt", null],
  ]);
  expect(ok(await backend.openingDetails("window-001"))[0]!.meshGroups).toEqual([
    "frame",
    "mullion",
    "transom",
    "sash",
  ]);

  accepted(await promote(backend, "window-001", "glazing"));
  expect((await details("window-001"))[1]).toEqual(["glazing", "Verglasung", "part-001"]);
  accepted(
    await backend.changeObjectParameters(
      ["window-001"],
      [{ key: "sillExterior", value: true }],
    ),
  );
  expect((await details("window-001")).map(([name]) => name)).toEqual([
    "frame",
    "glazing",
    "sill-interior",
    "sill-exterior",
  ]);
  expect(errorOf(await backend.openingDetails("wall-001"))).toBe(
    "invalid change: wall-001 is no window or door of the project",
  );
});

test("what cannot be promoted is refused in the words of the core", async () => {
  const backend = await openBackend();
  accepted(await promote(backend, "window-001", "frame"));

  const refusals: [string, string, string][] = [
    ["wall-001", "frame", "wall-001 is no window or door of the project"],
    ["window-001", "leaf", "leaf is no detail of a window"],
    ["door-001", "Rahmen", "Rahmen is no detail of a door"],
    ["window-001", "frame", "the frame of window-001 is promoted already: part-001"],
    ["window-001", "sill-exterior", "window-001 has no sill-exterior"],
  ];
  for (const [entityId, part, message] of refusals) {
    expect(errorOf(await promote(backend, entityId, part))).toBe(`invalid change: ${message}`);
  }
});

test("a detail taken back gives the window its values again, not while something sits in it", async () => {
  const backend = await openBackend();
  accepted(await promote(backend, "window-001", "frame"));
  accepted(
    await backend.changeObjectParameters(["part-001"], [{ key: "frame.depth", value: 0.09 }]),
  );

  const back = accepted(await backend.demotePart("part-001"));

  expect(back.state.undo).toBe("Detail zurücknehmen");
  expect(entriesOf(back)).toEqual([
    ["updated", "window-001", "objects/wall-001/window-001.json"],
    ["deleted", "part-001", "objects/wall-001/part-001.json"],
  ]);
  const depth = ok(await backend.objectParameters(["window-001"])).find(
    ({ key }) => key === "frame.depth",
  );
  expect(depth?.value).toBe(0.09);
  expect(await subblocks(backend)).toEqual([]);

  accepted(await promote(backend, "window-001", "frame"));
  accepted(await promote(backend, "window-001", "glazing"));
  expect(errorOf(await backend.demotePart("window-001"))).toBe(
    "invalid change: window-001 is no promoted detail of the project",
  );
});

const value = async (backend: MockBackendClient, id: string, key: string) =>
  ok(await backend.objectParameters([id])).find((parameter) => parameter.key === key);

test("the values of a detail are the same at the part and at its window", async () => {
  const backend = await openBackend();
  accepted(await promote(backend, "window-001", "glazing"));

  const shown = ok(await backend.objectParameters(["part-001"]));
  expect(shown.map(({ key }) => key)).toEqual([
    "part",
    "glazing.thickness",
    "glazing.materialRef",
    "glazing.panes",
    "description",
  ]);
  expect(shown[0]!.value).toBe("glazing");
  const list = ok(await backend.parameterList("part"));
  expect(list[0]).toMatchObject({ key: "part", label: "Detail", readOnly: true });
  expect(list.find(({ key }) => key === "sillInterior.thickness")?.condition).toEqual({
    key: "part",
    values: ["sill-interior"],
    negated: false,
  });

  const change = (ids: string[], key: string, to: string | number | null) =>
    backend.changeObjectParameters(ids, [{ key, value: to }]);
  const changed = accepted(await change(["part-001", "window-001"], "glazing.panes", 3));
  expect(entriesOf(changed)).toEqual([
    ["updated", "part-001", "objects/wall-001/part-001.json"],
  ]);
  expect((await value(backend, "window-001", "glazing.panes"))?.value).toBe(3);
  expect((await value(backend, "part-001", "glazing.panes"))?.value).toBe(3);

  // The description is the only value of its own.
  accepted(await change(["part-001"], "description", "Sicherheitsglas"));
  expect((await value(backend, "part-001", "description"))?.value).toBe("Sicherheitsglas");
  expect((await value(backend, "window-001", "description"))?.value).toBeNull();

  expect(errorOf(await change(["part-001"], "frame.depth", 0.1))).toBe(
    "invalid change: frame.depth is no parameter of a part",
  );
  expect(errorOf(await change(["part-001"], "part", "frame"))).toBe(
    "invalid change: part of a part is computed and cannot be set",
  );
});

test("the Building Material of a promoted detail is used by it, no longer by its window", async () => {
  const backend = await openBackend();
  const usages = async () =>
    ok(await backend.cadAttributes())
      .find(({ kind }) => kind === "buildingMaterial")
      ?.entries.find(({ id }) => id === "material-001")?.usages ?? 0;
  const before = await usages();
  const material = (key: string) => [{ key, value: "material-001" }];
  accepted(await backend.changeObjectParameters(["window-001"], material("frame.materialRef")));
  expect(await usages()).toBe(before + 1);

  accepted(await promote(backend, "window-001", "frame"));
  expect(await usages()).toBe(before + 1);
  // The window names it as well now, for its glazing.
  accepted(await backend.changeObjectParameters(["window-001"], material("glazing.materialRef")));
  expect(await usages()).toBe(before + 2);
});

const TYPE_OF_A_PART =
  "part-001 ist ein gefördertes Detail (Fensterbank innen) und hat keinen eigenen Typ; wähle " +
  "window-001, dessen Typ auch für das Detail gilt";
const SILL_STAYS =
  "Fensterbank innen von window-001 hat als part-001 eine eigene Datei und lässt sich nicht " +
  "wegnehmen; nimm zuerst das Detail zurück („Detail zurücknehmen“)";

test("a promoted detail follows the type of its window and is not lost to one without it", async () => {
  const backend = await openBackend();
  // The type has the sill on.
  accepted(await backend.saveAsType({ entityId: "window-001", name: "Mit Bank" }));
  accepted(await promote(backend, "window-001", "sill-interior"));
  const set = (id: string, key: string, to: string | number | boolean | null) =>
    backend.changeObjectParameters([id], [{ key, value: to }]);

  expect((await value(backend, "part-001", "sillInterior.thickness"))?.origin).toBe("type");
  accepted(await set("part-001", "sillInterior.thickness", 0.04));
  expect((await value(backend, "part-001", "sillInterior.thickness"))?.origin).toBe("override");
  accepted(await backend.resetToType({ entityId: "part-001", key: "sillInterior.thickness" }));
  expect((await value(backend, "window-001", "sillInterior.thickness"))?.value).toBe(0.025);
  accepted(await set("part-001", "sillInterior.thickness", 0.04));
  accepted(await backend.takeIntoType({ entityId: "part-001", key: "sillInterior.thickness" }));
  expect(await value(backend, "window-001", "sillInterior.thickness")).toMatchObject({
    value: 0.04,
    origin: "type",
  });
  expect(
    errorOf(await backend.takeIntoType({ entityId: "part-001", key: "frame.depth" })),
  ).toBe("invalid change: frame.depth is no value of the detail sill-interior");

  // A type is one of the whole window.
  expect(errorOf(await set("part-001", "typeRef", null))).toBe(TYPE_OF_A_PART);
  expect(errorOf(await backend.saveAsType({ entityId: "part-001", name: "Bank" }))).toBe(
    TYPE_OF_A_PART,
  );

  // Nothing takes the detail off its window.
  accepted(await backend.createWindow({
    hostRef: "wall-001",
    distance: 3,
    anchor: "center",
    exteriorSide: "left",
    parameters: [],
  }));
  accepted(await backend.saveAsType({ entityId: "window-002", name: "Ohne Bank" }));
  const types = ok(await backend.cadAttributes()).find(({ kind }) => kind === "windowType")!.entries;
  const type = (name: string) => types.find((entry) => entry.name === name)!.id;
  expect(errorOf(await set("window-001", "sillInterior", false))).toBe(SILL_STAYS);
  expect(errorOf(await set("window-001", "typeRef", type("Ohne Bank")))).toBe(SILL_STAYS);
  accepted(await promote(backend, "window-001", "frame"));
  expect(errorOf(await set("window-001", "windowKind", "empty"))).toContain(
    "Rahmen von window-001 hat als part-002 eine eigene Datei",
  );
  const blocked = ok(
    await backend.changeCadAttributes(
      [
        {
          action: "change",
          id: type("Mit Bank"),
          settings: [{ key: "sillInterior", value: false }],
        },
      ],
      "Fenstertyp ändern",
    ),
  );
  expect(blocked.status).toBe("blocked");
  expect(blocked.message).toContain(
    "part part-001 is the detail sill-interior, which its window window-001 does not have: " +
      "„Detail zurücknehmen“ takes it back",
  );
});

test("a promoted detail has the Layer and the Renovation Status of its window", async () => {
  const backend = await openBackend();
  accepted(
    await backend.changeObjectParameters(
      ["window-001"],
      [{ key: "renovationStatus", value: "existing" }],
    ),
  );
  accepted(await promote(backend, "window-001", "frame"));
  const found = async (field: "layer" | "renovationStatus" | "type", is: string) =>
    ok(await backend.selectByCriteria([{ field, operator: "is", value: is }], null, null));

  expect(await found("renovationStatus", "existing")).toEqual(["window-001", "part-001"]);
  expect(await found("renovationStatus", "new")).not.toContain("part-001");
  expect(await found("layer", "layer-001")).toContain("part-001");

  accepted(
    await backend.changeCadAttributes(
      [{ action: "change", id: "layer-001", settings: [{ key: "locked", value: true }] }],
      "Layer sperren",
    ),
  );
  expect(await found("type", "part")).toEqual([]);
  const blocked = [
    ok(await promote(backend, "window-001", "glazing")),
    ok(await backend.demotePart("part-001")),
  ];
  expect(blocked.map(({ status, message }) => [status, message])).toEqual([
    [
      "blocked",
      "Das Detail wurde nicht gefördert: Das Fenster window-001 liegt auf dem gesperrten Layer „Wand“.",
    ],
    [
      "blocked",
      "Das Detail wurde nicht zurückgenommen: Das Fenster window-001 liegt auf dem gesperrten Layer „Wand“.",
    ],
  ]);
});

/** openBackend with freeform-001 in the promoted frame and freeform-002 in that. */
async function chainBackend(): Promise<MockBackendClient> {
  const freeform = { objectType: "freeform", name: "Kasten", storeyId: "storey-ground" };
  const backend = await openBackend([
    { id: "freeform-001", ...freeform },
    { id: "freeform-002", ...freeform },
  ]);
  accepted(await promote(backend, "window-001", "frame"));
  accepted(await backend.moveIntoBlock({ entityIds: ["freeform-001"], hostRef: "part-001" }));
  accepted(await backend.moveIntoBlock({ entityIds: ["freeform-002"], hostRef: "freeform-001" }));
  return backend;
}

const CHAIN = [
  "freeform-001 in part-001",
  "freeform-002 in freeform-001",
  "part-001 in window-001",
];

test("a detail something sits in is not taken back, only deleted with it, which says so", async () => {
  const backend = await chainBackend();
  accepted(
    await backend.changeObjectParameters(["part-001"], [{ key: "frame.depth", value: 0.09 }]),
  );
  expect(errorOf(await backend.demotePart("part-001"))).toBe(
    "invalid change: freeform-001 sits in part-001, so it cannot be taken back",
  );

  const deleted = accepted(await backend.deleteObjects(["part-001"]));

  expect(deleted.notice).toBe(
    "Detail zurückgenommen statt gelöscht: Rahmen von window-001. Seine Werte stehen wieder dort.",
  );
  expect(deleted.state.undo).toBe("Löschen");
  expect(entriesOf(deleted).map(([operation, id]) => [operation, id])).toEqual([
    ["updated", "window-001"],
    ["deleted", "freeform-001"],
    ["deleted", "freeform-002"],
    ["deleted", "part-001"],
  ]);
  expect(await subblocks(backend)).toEqual([]);
  expect((await value(backend, "window-001", "frame.depth"))?.value).toBe(0.09);

  accepted(await promote(backend, "window-001", "glazing"));
  accepted(await promote(backend, "door-001", "leaf"));
  const both = accepted(await backend.deleteObjects(["part-002", "part-003"]));
  expect(both.notice).toBe(
    "Details zurückgenommen statt gelöscht: Verglasung von window-001, Türblatt von door-001. " +
      "Ihre Werte stehen wieder dort.",
  );
  // With its window the detail is gone.
  accepted(await promote(backend, "window-001", "frame"));
  const gone = accepted(await backend.deleteObjects(["window-001", "part-004"]));
  expect(gone.notice ?? null).toBeNull();
});

test("copies of a window take its whole chain along, and no ID comes back", async () => {
  const backend = await chainBackend();
  accepted(
    await backend.changeObjectParameters(["part-001"], [{ key: "description", value: "Eiche" }]),
  );
  const multiply = () =>
    backend.multiplyOpening({ entityId: "window-001", count: 1, distance: 1.5 });

  accepted(await multiply());
  const copied = [
    ...CHAIN,
    "freeform-003 in part-002",
    "freeform-004 in freeform-003",
    "part-002 in window-002",
  ].sort();
  expect((await subblocks(backend)).sort()).toEqual(copied);
  expect((await value(backend, "part-002", "description"))?.value).toBe("Eiche");

  accepted(await backend.deleteObjects(["window-002"]));
  accepted(await multiply());
  expect((await subblocks(backend)).sort()).toEqual(
    [
      ...CHAIN,
      "freeform-005 in part-003",
      "freeform-006 in freeform-005",
      "part-003 in window-003",
    ].sort(),
  );
  accepted(await backend.undo());
  accepted(await multiply());
  expect(await subblocks(backend)).toContain("part-004 in window-004");
});

test("a copy on another Storey takes what sits in it along, with IDs that never come back", async () => {
  const freeform = { objectType: "freeform", name: "Kasten", storeyId: "storey-ground" };
  const backend = await openBackend([
    { id: "freeform-001", ...freeform },
    { id: "freeform-002", ...freeform },
    { id: "generic-001", ...freeform, objectType: "genericObject" },
  ]);
  accepted(await backend.moveIntoBlock({ entityIds: ["freeform-002"], hostRef: "freeform-001" }));
  const copy = async (ids: string[]) =>
    accepted(await backend.moveToStoreys(ids, ["storey-ground"], true));

  await copy(["freeform-001", "generic-001"]);
  expect(await subblocks(backend)).toEqual([
    "freeform-001 in null",
    "freeform-002 in freeform-001",
    "generic-001 in null",
    "freeform-003 in null",
    "freeform-004 in freeform-003",
    "generic-002 in null",
  ]);
  accepted(await backend.deleteObjects(["freeform-003", "generic-002"]));
  await copy(["freeform-001", "generic-001"]);
  expect((await subblocks(backend)).slice(3)).toEqual([
    "freeform-005 in null",
    "freeform-006 in freeform-005",
    "generic-003 in null",
  ]);
});
