import { expect, test } from "vitest";

import type { ErrorMessage, Result } from "../src/backend/BackendClient";
import { partSettings } from "../src/workspace/PartSettings";
import type { PartSource } from "../src/workspace/SettingsSource";

// Was der Kern zu einem geförderten Detail nicht sagt, ist ein Fehler und nicht „kein Detail“ (#648):
// Die Infobox fragt danach noch einmal.

const ERROR: Result<never, ErrorMessage> = { status: "error", error: { message: "Das ging nicht." } };

/** A source with the promoted frame part-001 in window-001, answering `others` instead. */
function sourceWith(others: Partial<PartSource> = {}): PartSource {
  return {
    readOnly: null,
    kinds: async (ids) => ({ status: "ok", data: ids.map(() => "part") }),
    parameterList: async () => ({ status: "ok", data: [] }),
    values: async () => ({ status: "ok", data: [] }),
    hostOf: async () => "window-001",
    attributes: async () => ({ status: "ok", data: [] }),
    ...others,
  };
}

test("a detail has the settings with its host, any other component none", async () => {
  expect(await partSettings(sourceWith(), "part-001")).toMatchObject({
    status: "ok",
    data: { host: { id: "window-001", type: null } },
  });
  const wall = sourceWith({ kinds: async () => ({ status: "ok", data: ["wall"] }) });
  expect(await partSettings(wall, "wall-001")).toBeNull();
});

test("an error of the kinds is one of the settings", async () => {
  expect(await partSettings(sourceWith({ kinds: async () => ERROR }), "part-001")).toEqual(ERROR);
});

test("a host the source does not name is an error", async () => {
  expect(await partSettings(sourceWith({ hostOf: async () => null }), "part-001")).toEqual({
    status: "error",
    error: { message: "Der Host von part-001 lässt sich nicht lesen." },
  });
});

test("an error of the values of the host is one of the settings", async () => {
  const source = sourceWith({
    values: async ([id]) => (id === "window-001" ? ERROR : { status: "ok", data: [] }),
  });
  expect(await partSettings(source, "part-001")).toEqual(ERROR);
});
