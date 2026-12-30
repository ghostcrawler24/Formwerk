import { expect, test } from "vitest";

import type { ComponentEntry } from "../src/backend/BackendClient";
import { groupComponents, type ComponentRow } from "../src/workspace/ComponentOrder";

/*
 * Der Baum der Bauteil-Liste (#641): jede Ebene unter ihrem Host, Reihenfolge und Geschoss vom
 * obersten Block, und kein Bauteil fehlt, auch nicht in einer Schleife oder ohne Host.
 */

const STOREYS = [
  { id: "storey-ground", name: "Erdgeschoss", elevation: 0, height: 3 },
  { id: "storey-upper", name: "Obergeschoss", elevation: 3, height: 3 },
];

const entry = (id: string, hostId?: string, storeyId?: string): ComponentEntry => ({
  id,
  objectType: "freeform",
  ...(hostId === undefined ? {} : { hostId }),
  ...(storeyId === undefined ? {} : { storeyId }),
});

type Tree = [string, ...Tree[]];

const treeOf = ({ entry: { id }, subblocks }: ComponentRow): Tree => [id, ...subblocks.map(treeOf)];

/** The groups by title, each with its rows as nested IDs. */
function groups(entries: ComponentEntry[], selected: string[] = []): [string, Tree[]][] {
  return groupComponents(entries, STOREYS, new Set(selected)).map(({ title, rows }) => [
    title,
    rows.map(treeOf),
  ]);
}

/** A wall with a window, a frame in it and a fitting in that; the list has them in any order. */
const CHAIN = [
  entry("fitting", "frame", "storey-ground"),
  entry("frame", "window", "storey-ground"),
  entry("other", undefined, "storey-ground"),
  entry("wall", undefined, "storey-ground"),
  entry("window", "wall", "storey-ground"),
  entry("sill", "window", "storey-ground"),
  entry("above", undefined, "storey-upper"),
];

const WALL: Tree = ["wall", ["window", ["frame", ["fitting"]], ["sill"]]];

test("every level stands under its host, on the Storey of the topmost Block", () => {
  expect(groups(CHAIN)).toEqual([
    ["Erdgeschoss", [["other"], WALL]],
    ["Obergeschoss", [["above"]]],
  ]);
});

test("a component selected at any depth moves its Block with the whole chain to the top", () => {
  expect(groups(CHAIN, ["fitting"])).toEqual([
    ["Auswahl", [WALL]],
    ["Erdgeschoss", [["other"]]],
    ["Obergeschoss", [["above"]]],
  ]);
});

test("components that sit in each other or whose host is missing are listed, each once", () => {
  const entries = [
    entry("hanging", "b"),
    entry("a", "b"),
    entry("b", "a"),
    entry("itself", "itself"),
    entry("lost", "gone"),
    entry("in-lost", "lost"),
    entry("wall", undefined, "storey-ground"),
  ];

  expect(groups(entries)).toEqual([
    ["Erdgeschoss", [["wall"]]],
    ["Ohne Geschoss", [["lost", ["in-lost"]], ["b", ["hanging"], ["a"]], ["itself"]]],
  ]);
  expect(groups(entries, ["a"])[0]).toEqual(["Auswahl", [["b", ["hanging"], ["a"]]]]);
});
