import { existsSync, readFileSync, readdirSync } from "node:fs";
import { resolve } from "node:path";

import { expect, test } from "vitest";

import { EDIT_ACTIONS } from "../src/workspace/EditActions";
import { TOOLS, toolOfKind, type ToolDescription } from "../src/workspace/ToolRegistry";

// Die Beschreibung eines zeichnenden Werkzeugs nennt ihre Component Kind und ihre Werkzeugseite,
// jede Edit Action ihre Arten (#557), ohne dass etwas gerendert wird.

const PAGES = resolve(__dirname, "../../Documentation/zeichenwerkzeuge");
const SOURCES = resolve(__dirname, "../src/workspace");
const REGISTRY: readonly ToolDescription[] = TOOLS;

test("every tool that draws names its Component Kind and an existing page", () => {
  const drawn = REGISTRY.flatMap(({ id, draws }) =>
    draws === undefined ? [] : [[id, draws.kind, draws.page]],
  );
  expect(drawn).toEqual([
    ["wall", "wall", "wand.md"],
    ["slab", "slab", "decke.md"],
    ["window", "window", "fenster-tuer.md"],
    ["door", "door", "fenster-tuer.md"],
    ["stair", "stair", "treppe.md"],
  ]);
  for (const [, , page] of drawn) {
    expect(existsSync(resolve(PAGES, page)), page).toBe(true);
  }
});

test("a Component Kind gives its tool, one without a tool none", () => {
  expect(toolOfKind("door")?.id).toBe("door");
  expect(toolOfKind("freeform")).toBeUndefined();
  expect(toolOfKind("genericObject")).toBeUndefined();
  expect(toolOfKind("stair")?.id).toBe("stair");
});

test("every Edit Action names the kinds it is for", () => {
  const kindsOf = (id: string) => EDIT_ACTIONS.find((action) => action.id === id)?.kinds;
  for (const action of EDIT_ACTIONS) {
    expect(action.kinds, action.id).not.toHaveLength(0);
  }
  expect(kindsOf("corner")).toEqual(["wall"]);
  expect(kindsOf("vertex-move")).toEqual(["slab"]);
  expect(kindsOf("move")).toEqual(["wall", "slab", "stair"]);
  expect(kindsOf("fit")).toEqual(["window", "door"]);
  expect(kindsOf("flip-swing")).toEqual(["door"]);
  expect(kindsOf("take-into-block")).toEqual(["freeform", "genericObject"]);
  expect(kindsOf("release-from-block")).toEqual(["freeform", "genericObject"]);
  expect(kindsOf("promote-detail")).toEqual(["window", "door"]);
  expect(kindsOf("demote-detail")).toEqual(["part"]);
  expect(kindsOf("select-host")).toEqual(["part"]);
  expect(kindsOf("delete")).toEqual(["wall", "slab", "window", "door", "stair"]);
});

/** The modules of `workspace` that `file` needs at run time, types left out. */
function importsOf(file: string): string[] {
  const text = readFileSync(resolve(SOURCES, file), "utf8");
  return [...text.matchAll(/^(?:import|export)\s(?!type\b)[^;]*?from "\.\/([^"]+)";/gm)].flatMap(
    ([, name]) => ALL_SOURCES.filter((source) => source.replace(/\.tsx?$/, "") === name),
  );
}

const ALL_SOURCES = readdirSync(SOURCES).filter((file) => /\.tsx?$/.test(file));

test("nothing the Tool Registry and the list of Edit Actions are built of needs them back", () => {
  for (const registry of ["ToolRegistry.ts", "EditActions.ts"]) {
    const reached = new Set<string>();
    const open = importsOf(registry);
    while (open.length > 0) {
      const file = open.pop()!;
      if (!reached.has(file)) {
        reached.add(file);
        open.push(...importsOf(file));
      }
    }
    // Guards against a pattern that finds no import at all.
    expect(reached.size, registry).toBeGreaterThan(10);
    expect([...reached], registry).not.toContain(registry);
  }
});
