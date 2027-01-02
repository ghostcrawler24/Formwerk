import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { mockSceneWall } from "../src/backend/MockBackendClient";
import {
  Viewport,
  viewportContent,
  viewportDrawCount,
  type ViewportComparison,
  type ViewportLineWeight,
  type ViewportOptions,
  type ViewportPlanTriangles,
  type ViewportScene,
} from "../src/viewport";
import { viewportScene } from "../src/viewport/Viewport";
import { backendTriangles, drawnFaces, drawnTriangles, type DrawnFace } from "./planAreas";
import { drawnPieces, planMeshes } from "./planLines";
import { clientPoint } from "./planSupport";

/*
 * Der Grundriss zeichnet nur geänderte Bauteile neu (#625, Seam C): Ein Bauteil mit demselben
 * Plan-Geometrie-Schlüssel behält, auch wenn es eine Weile ausgeblendet ist (#666), seine Bereiche in
 * den Puffern der Linien (#660), der Vollflächen und Schraffuren (#661), der Hintergründe und der
 * Flächen, die ein Klick trifft (#663). Das Bild ist immer das eines Viewports, der die Szene zum
 * ersten Mal zeichnet, samt der Reihenfolge, in der WebGL zeichnet.
 */

/** What the test reads of a thing of three.js in the scene of the viewport. */
interface Drawn {
  readonly id: number;
  readonly name: string;
  readonly visible: boolean;
  readonly renderOrder: number;
  readonly children: readonly Drawn[];
  readonly matrix: { readonly elements: readonly number[] };
  readonly geometry?: Geometry;
  readonly material?: Material;
}

interface Disposable {
  addEventListener(type: "dispose", listener: () => void): void;
}

interface Geometry extends Disposable {
  readonly attributes: {
    readonly position: { readonly array: ArrayLike<number> };
    readonly [name: string]: { readonly array: ArrayLike<number> };
  };
  readonly index: { readonly array: ArrayLike<number> } | null;
}

interface Material extends Disposable {
  readonly color: { getHexString(): string };
  readonly opacity: number;
}

const opened: { viewport: Viewport; host: HTMLElement }[] = [];

function close({ viewport, host }: { viewport: Viewport; host: HTMLElement }) {
  viewport.dispose();
  host.remove();
}

afterEach(() => {
  opened.splice(0).forEach(close);
  vi.useRealTimers();
});

/** The triangles of the plan of the walls of the test, by Plan-Geometrie-Schlüssel. */
const planTriangles = new Map<string, ViewportPlanTriangles>();

/** A viewport of 800 × 600 px (see `planSupport`) at 50 px per metre. */
function openViewport(options: Omit<ViewportOptions, "renderer"> = {}) {
  const host = document.createElement("div");
  document.body.append(host);
  const viewport = new Viewport(host, {
    ...options,
    renderer: "none",
    planGeometryOf: (geometryKey) => planTriangles.get(geometryKey),
  });
  const own = { viewport, host };
  opened.push(own);
  return own;
}

/** What was built, written and painted in the buffer of each role since `reset` of the counter. */
const writesOf = (host: Element) => {
  const { background, fill, pick, line } = viewportDrawCount(host)!.read().roles;
  return Object.fromEntries(
    Object.entries({ background, fill, pick, line }).map(([role, tally]) => [
      role,
      [tally!.built, tally!.written, tally!.painted],
    ]),
  );
};
/** For {@link writesOf}: `written` ranges in every role, nothing built or painted. */
const onlyWritten = (written: number) => ({
  background: [0, written, 0],
  fill: [0, written, 0],
  pick: [0, written, 0],
  line: [0, written, 0],
});

/** The lines `mesh` draws in `host`, their ends to a hundredth of a millimetre. */
const linesOf = (host: Element, mesh: "lines" | "highlightedLines") =>
  drawnPieces(host, mesh).map((piece) => ({
    ...piece,
    ends: [...piece.from, ...piece.to].map((value) => Math.round(value * 1e5)),
    from: null,
    to: null,
  }));

/** The solid fills and hatches of the buffer in `host`, their corners to a hundredth of a millimetre. */
const areasOf = (host: Element) =>
  drawnTriangles(host).map(({ corners, axes, families, hatch: _, ...look }) => ({
    ...look,
    corners: corners.flat().map((value) => Math.round(value * 1e5) + 0),
    axes,
    families: families?.map(({ across }) => across) ?? null,
  }));

/**
 * Where a hatch line passes a corner in `host` elsewhere than in `other`, which draws the same
 * areas: by more than a thousandth of the spacing. Both may count from other origins.
 */
function shiftedHatches(host: Element, other: Element): string[] {
  const placesOf = (of: Element) =>
    drawnTriangles(of).flatMap(({ hatch, families }) =>
      (families ?? []).flatMap(({ across, shift }) =>
        hatch.map(([u, v]) => u * across[0] + v * across[1] + shift),
      ),
    );
  const expected = placesOf(other);
  return placesOf(host).flatMap((place, index) => {
    const difference = place - expected[index];
    return Math.abs(difference - Math.round(difference)) < 1e-3 ? [] : [`${index}: ${difference}`];
  });
}

/** The faces of one colour, their corners to a hundredth of a millimetre. */
const facesOf = (host: Element, mesh: "backgrounds" | "highlightedAreas") =>
  drawnFaces(host, mesh).map(({ corners, ...look }) => ({
    ...look,
    corners: corners.flat().map((value) => Math.round(value * 1e5) + 0),
  }));

/** The picture of the whole plan in `host`: what its buffers draw. */
const pictureOf = (host: Element) => ({
  backgrounds: facesOf(host, "backgrounds"),
  tinted: facesOf(host, "highlightedAreas"),
  areas: areasOf(host),
  lines: linesOf(host, "lines"),
  highlighted: linesOf(host, "highlightedLines"),
});

/** Freezes `value` and everything in it: whoever changes it fails. */
function frozen<T>(value: T): T {
  if (typeof value === "object" && value !== null && !Object.isFrozen(value)) {
    Object.freeze(value);
    Object.values(value).forEach(frozen);
  }
  return value;
}

/** A wall of the test, along x from `x`, `y` on; what is drawn of it follows from these. */
interface TestWall {
  readonly entityId: string;
  readonly x: number;
  readonly y: number;
  readonly length: number;
  readonly hatch: "solid" | "paper" | "model" | "none";
  readonly pen: number;
  /** Whether its boundary is dashed. */
  readonly dashed: boolean;
  /** Without one it has no Plan Key. */
  readonly keyed: boolean;
  /** Whether the backend gives its triangles; without, the viewport cuts them itself. */
  readonly triangulated: boolean;
}

const wall = (entityId: string, more: Partial<TestWall> = {}): TestWall => ({
  entityId,
  x: 0,
  y: 0,
  length: 4,
  hatch: "paper",
  pen: 1,
  dashed: true,
  keyed: true,
  triangulated: true,
  ...more,
});

const STATUSES = [
  { status: "new", color: "#ff0000" },
  { status: "demolish", color: "#ffcc00" },
  { status: "existing", color: "#333333" },
];

const HATCH_PATTERNS: NonNullable<ViewportScene["hatchPatterns"]> = [
  { id: "solid", kind: "solid", lines: [], scale: "paper", opacity: 60 },
  {
    id: "paper",
    kind: "lines",
    lines: [
      { angle: 45, spacing: 3, offset: 0 },
      { angle: 135, spacing: 5, offset: 1 },
    ],
    scale: "paper",
    opacity: 100,
  },
  {
    id: "model",
    kind: "lines",
    lines: [{ angle: 90, spacing: 0.3, offset: 0.1 }],
    scale: "model",
    opacity: 80,
  },
];
const PENS: NonNullable<ViewportScene["pens"]> = [
  { number: 1, color: "#101010", width: 0.13 },
  { number: 2, color: "#336699", width: 0.5 },
  { number: 9, color: "#ffffff", width: 0.1 },
];
const LINE_TYPES: NonNullable<ViewportScene["lineTypes"]> = [
  { id: "dashed", kind: "dashed", dashes: [{ dash: 3, gap: 2 }], scale: "paper" },
];

/** The same pens in another Pen Set. */
const OTHER_PENS: typeof PENS = [
  { number: 1, color: "#aa5500", width: 0.7 },
  { number: 2, color: "#005500", width: 0.25 },
  { number: 9, color: "#eeeeee", width: 0.1 },
];

/** What a view draws the same walls with. */
interface TestDisplay {
  readonly pens?: typeof PENS;
  /** The fill of some of them. */
  readonly fills?: Readonly<Record<string, string>>;
}

/**
 * The floor plan of `walls` in their order, frozen; with `statuses`, the status of some of them,
 * in the colours of „Umbau“. A Plan Key is all that is drawn of a wall, as text.
 */
function sceneOf(
  walls: readonly TestWall[],
  statuses: Readonly<Record<string, string>> | null = null,
  { pens = PENS, fills = {} }: TestDisplay = {},
): ViewportScene {
  const drawn = walls.map(({ entityId, x, y, length, hatch, pen, dashed }) => {
    const points: [number, number][] = [
      [x, y - 0.2],
      [x + length, y - 0.2],
      [x + length, y + 0.2],
      [x, y + 0.2],
    ];
    return {
      cutPolygons:
        hatch === "none"
          ? []
          : [
              {
                entityId,
                layers: [0],
                points,
                hatchPatternId: hatch,
                foregroundPen: pen,
                backgroundPen: 9,
              },
            ],
      outlines: [{ entityId, points, pen, kind: "cut" as const }],
      lines: [
        { entityId, points: [...points, points[0]], pen, kind: "contour" as const, layer: null },
        {
          entityId,
          points: [
            [x, y],
            [x + length, y],
          ] as [number, number][],
          pen: 1,
          kind: "boundary" as const,
          layer: 0,
          lineType: dashed ? "dashed" : null,
        },
      ],
    };
  });
  const statusOf = (entityId: string) => statuses?.[entityId] ?? "new";
  return frozen({
    walls: walls.map(({ entityId, x, y, length }) =>
      mockSceneWall(entityId, { x, y }, { x: x + length, y }),
    ),
    cutPolygons: drawn.flatMap(({ cutPolygons }) => cutPolygons),
    outlines: drawn.flatMap(({ outlines }) => outlines),
    lines: drawn.flatMap(({ lines }) => lines),
    hatchPatterns: HATCH_PATTERNS,
    pens,
    lineTypes: LINE_TYPES,
    appearances:
      statuses === null && Object.keys(fills).length === 0
        ? null
        : walls.map(({ entityId }) => ({
            entityId,
            color:
              statuses === null
                ? null
                : STATUSES.find(({ status }) => status === statusOf(entityId))!.color,
            fill: fills[entityId] ?? null,
          })),
    planKeys: walls.flatMap(({ entityId, keyed, triangulated }, index) =>
      keyed
        ? [
            {
              entityId,
              geometryKey: triangulated ? geometryKeyOf(drawn[index]) : null,
              planKey: JSON.stringify([
                entityId,
                drawn[index],
                statuses === null ? null : statusOf(entityId),
                pens,
                fills[entityId] ?? null,
              ]),
            },
          ]
        : [],
    ),
  });
}

/** The Plan-Geometrie-Schlüssel of what is `drawn` of a wall, whose triangles it keeps. */
function geometryKeyOf(
  drawn: Pick<Required<ViewportScene>, "outlines"> & {
    readonly cutPolygons: NonNullable<ViewportScene["cutPolygons"]>;
  },
): string {
  const [fills, outlines] = [drawn.cutPolygons, drawn.outlines].map((pieces) =>
    pieces.map(({ points }) => points),
  );
  const geometryKey = JSON.stringify([fills, outlines]);
  planTriangles.set(geometryKey, backendTriangles(fills, outlines));
  return geometryKey;
}

/** `count` walls one above the other, wall-1 at y = 0. */
const walls = (count: number): TestWall[] =>
  Array.from({ length: count }, (_, index) => wall(`wall-${index + 1}`, { y: index }));

/** `list` with `more` for the wall `entityId`. */
const changed = (list: readonly TestWall[], entityId: string, more: Partial<TestWall>) =>
  list.map((entry) => (entry.entityId === entityId ? { ...entry, ...more } : entry));

const comparisonOf = (
  marks: ViewportComparison["marks"],
  changedAsOverlay = true,
): ViewportComparison => ({
  colours: { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" },
  changedAsOverlay,
  marks,
  baseOutlines: [],
});

test("after a change only the changed component is written, the others keep their ranges", () => {
  const { viewport, host } = openViewport();
  const before = walls(3);
  viewport.setScene(sceneOf(before));
  viewportDrawCount(host)!.reset();

  viewport.setScene(sceneOf(changed(before, "wall-2", { x: 1 })));

  expect(writesOf(host)).toEqual(onlyWritten(1));
});

test("a component without a Plan Key is written with every scene", () => {
  const { viewport, host } = openViewport();
  const list = changed(walls(2), "wall-2", { keyed: false });
  viewport.setScene(sceneOf(list));
  viewportDrawCount(host)!.reset();

  viewport.setScene(sceneOf(list));

  expect(writesOf(host)).toEqual(onlyWritten(1));
});

test("a changed or moved component stays in its place in the order WebGL draws, also after one kept", () => {
  const { viewport, host } = openViewport();
  const [one, two, three] = walls(3);
  viewport.setScene(sceneOf([one, two, three]));

  // wall-1 lies at y = 0, the others each 1 m higher.
  const wallAt = ({ corners }: DrawnFace) =>
    `wall-${Math.round(Math.min(...corners.map(([, y]) => y)) + 0.2) + 1}`;
  const order = () => [...new Set(drawnFaces(host, "backgrounds").map(wallAt))];
  viewport.setScene(sceneOf([{ ...one, x: 1 }, two, three]));
  expect(order()).toEqual(["wall-1", "wall-2", "wall-3"]);

  viewport.setScene(sceneOf([three, { ...one, x: 1 }, two]));
  expect(order()).toEqual(["wall-3", "wall-1", "wall-2"]);
  expect(viewportContent(host)!.objectIds).toEqual(["wall-3", "wall-1", "wall-2"]);
});

test("highlighting, marks and the Compare Mode build no geometry of the plan", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(sceneOf(walls(3)));
  viewportDrawCount(host)!.reset();

  viewport.setHighlighted(new Set(["wall-2"]));
  viewport.setMarks({
    colours: { unchanged: "#888888", deleted: "#aa0000", added: "#00aa00", changed: "#0000aa" },
    marks: [{ entityId: "wall-1", change: "updated", confirmed: false }],
    outlines: [],
  });
  viewport.setComparison(comparisonOf([{ entityId: "wall-1", change: "added" }]));
  viewport.setComparison(null);

  // Twice another colour for the fills and the lines of three walls.
  expect(writesOf(host)).toEqual({
    background: [0, 0, 0],
    fill: [0, 0, 6],
    pick: [0, 0, 0],
    line: [0, 0, 6],
  });
});

test("another Pen Set writes only colours and widths, no geometry (#666)", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(sceneOf(walls(3)));
  viewportDrawCount(host)!.reset();
  const other = sceneOf(walls(3), null, { pens: OTHER_PENS });

  viewport.setScene(other);

  expect(writesOf(host)).toEqual({
    background: [0, 0, 3],
    fill: [0, 0, 3],
    pick: [0, 0, 0],
    line: [0, 0, 3],
  });
  const fresh = openViewport();
  fresh.viewport.setScene(other);
  expect(pictureOf(host)).toEqual(pictureOf(fresh.host));
  expect(viewportContent(host)).toEqual(viewportContent(fresh.host));
});

test("an Umbau-Filter there and back writes nothing, also where a hole is closed the second time (#666)", () => {
  const { viewport, host } = openViewport();
  const all = walls(4);
  // It hides wall-2, and wall-3 has another form.
  const filtered = changed(all, "wall-3", { length: 5 }).filter(
    ({ entityId }) => entityId !== "wall-2",
  );
  viewport.setScene(sceneOf(all));
  const picture = pictureOf(host);
  viewportDrawCount(host)!.reset();

  viewport.setScene(sceneOf(filtered));
  expect(writesOf(host)).toEqual(onlyWritten(1));
  expect(viewportContent(host)!.objectIds).toEqual(["wall-1", "wall-3", "wall-4"]);
  const hidden = pictureOf(host);
  viewportDrawCount(host)!.reset();

  viewport.setScene(sceneOf(all));
  expect(pictureOf(host)).toEqual(picture);
  viewport.setScene(sceneOf(filtered));
  expect(pictureOf(host)).toEqual(hidden);
  expect(writesOf(host)).toEqual(onlyWritten(0));

  // In another Pen Set meanwhile it comes back in the new one.
  viewport.setScene(sceneOf(filtered, null, { pens: OTHER_PENS }));
  viewportDrawCount(host)!.reset();
  viewport.setScene(sceneOf(all, null, { pens: OTHER_PENS }));
  expect(writesOf(host)).toMatchObject({ fill: [0, 0, 2], pick: [0, 0, 0], line: [0, 0, 2] });
  const fresh = openViewport();
  fresh.viewport.setScene(sceneOf(all, null, { pens: OTHER_PENS }));
  expect(pictureOf(host)).toEqual(pictureOf(fresh.host));
});

test("a fill in the place of hatch and background writes no geometry, nor does its end (#666)", () => {
  const { viewport, host } = openViewport();
  const plain = sceneOf(walls(2));
  const filled = sceneOf(walls(2), null, { fills: { "wall-1": "#eeeeee" } });
  viewport.setScene(plain);
  const picture = pictureOf(host);
  viewportDrawCount(host)!.reset();

  viewport.setScene(filled);
  // The two triangles of the other wall.
  expect(drawnFaces(host, "backgrounds")).toHaveLength(2);
  expect(writesOf(host)).toMatchObject({ background: [0, 0, 0], fill: [0, 0, 1] });
  viewport.setScene(plain);

  expect(pictureOf(host)).toEqual(picture);
  expect(writesOf(host)).toMatchObject({ background: [0, 0, 0], fill: [0, 0, 2] });
});

test("another status in the colours of „Umbau“ paints only its component", () => {
  const { viewport, host } = openViewport();
  viewport.setScene(sceneOf(walls(3), {}));
  viewportDrawCount(host)!.reset();

  viewport.setScene(sceneOf(walls(3), { "wall-2": "demolish" }));

  expect(writesOf(host)).toEqual({
    background: [0, 0, 0],
    fill: [0, 0, 1],
    pick: [0, 0, 0],
    line: [0, 0, 1],
  });
  const colours = viewportContent(host)!.plan!.lines.map(({ color }) => color);
  expect(colours).toEqual(["#ff0000", "#ff0000", "#ffcc00", "#ffcc00", "#ff0000", "#ff0000"]);
});

test("zooming builds nothing, also where the width of a line changes", () => {
  vi.useFakeTimers();
  const { viewport, host } = openViewport();
  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 1000 });
  // At 1:100 the pens of 0.13 and 0.5 mm are 0.013 and 0.05 m: 1 px at 77 and 20 px per metre.
  viewport.setScene(sceneOf([wall("wall-1", { pen: 2, dashed: false })]));
  const picture = pictureOf(host);
  viewportDrawCount(host)!.reset();
  const widths = () => viewportContent(host)!.plan!.lines.map(({ width }) => width);
  expect(widths()).toEqual([0.05, 0.013]);

  viewport.setView({ centre: { x: 0, y: 0 }, pixelsPerMetre: 50 });
  vi.advanceTimersByTime(200);

  expect(widths()).toEqual([0.05, 0.02]);
  expect(writesOf(host)).toEqual(onlyWritten(0));
  expect(pictureOf(host)).toEqual(picture);
});

test("over many states neither geometries nor materials pile up", () => {
  const { viewport, host } = openViewport();
  const alive = new Set<unknown>();
  const known = new Set<unknown>();
  /** What draws the plan and, in the preview, its moved outlines. */
  const drawn = (): Disposable[] => {
    const moved: Drawn[] = [];
    const collect = (part: Drawn) => {
      if (part.geometry !== undefined) {
        moved.push(part);
      }
      part.children.forEach(collect);
    };
    collect(
      (viewportScene(host) as unknown as Drawn).children.find(({ name }) => name === "preview")!,
    );
    return [
      ...planMeshes(host).flatMap(
        ({ geometry, material }) => [geometry, material] as unknown as Disposable[],
      ),
      ...moved.map(({ geometry }) => geometry!),
    ];
  };
  const watch = () => {
    for (const thing of drawn()) {
      if (!known.has(thing)) {
        known.add(thing);
        alive.add(thing);
        thing.addEventListener("dispose", () => alive.delete(thing));
      }
    }
  };
  viewport.setPreview([
    { kind: "outlines", entityIds: ["wall-1", "wall-2"], offset: { x: 1, y: 0 } },
  ]);
  const counts: number[] = [];
  for (let state = 0; state < 30; state += 1) {
    viewport.setScene(sceneOf(changed(walls(4), "wall-2", { x: state })));
    watch();
    // Other colours every time.
    viewport.setComparison({
      ...comparisonOf([]),
      colours: {
        unchanged: `#8888${(16 + state).toString(16)}`,
        deleted: "#aa0000",
        added: "#00aa00",
        changed: "#0000aa",
      },
    });
    watch();
    viewport.setPaperScale(50 + state);
    watch();
    counts.push(alive.size);
  }
  expect(new Set(counts).size).toBe(1);
  // What is alive is what is drawn.
  expect(alive.size).toBe(new Set(drawn()).size);

  close(opened.splice(0)[0]);
  expect(alive.size).toBe(0);
});

/** A fixed sequence of numbers from 0 to below 1. */
function randomFrom(seed: number): () => number {
  let state = seed;
  return () => {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) / 2 ** 24;
  };
}

test.each([1, 2, 3, 4, 5, 6])(
  "after any sequence of changes the picture is that of a new viewport (sequence %i)",
  (seed) => {
    vi.useFakeTimers();
    const random = randomFrom(seed);
    const below = (count: number) => Math.floor(random() * count);
    const pick = <T>(of: readonly T[]): T => of[below(of.length)];

    let list = walls(6);
    let next = list.length + 1;
    let statuses: Record<string, string> | null = null;
    let hidden = new Set<string>();
    let display: TestDisplay = {};
    let withLines = true;
    let lineWeight: ViewportLineWeight = "pen";
    let paperScale = 100;
    let highlighted = new Set<string>();
    let comparison: ViewportComparison | null = null;
    let view = { centre: { x: 2, y: 2 }, pixelsPerMetre: 50 };

    const shown = (): ViewportScene => {
      const seen = list.filter(({ entityId }) => !hidden.has(entityId));
      const { lines, ...scene } = sceneOf(seen, statuses, display);
      return withLines ? { ...scene, lines } : scene;
    };
    const someWall = (entityId: string) =>
      wall(entityId, {
        x: below(5),
        // Few places, so that walls lie on each other and the order shows.
        y: below(4) / 4,
        length: 1 + below(4),
        hatch: pick(["solid", "paper", "model", "none"] as const),
        pen: pick([1, 2, 7]),
        dashed: random() < 0.5,
        keyed: random() < 0.8,
        triangulated: random() < 0.8,
      });

    const picksOf = (picked: unknown[]) => ({
      onPick: (...all: unknown[]) => void picked.push(all),
    });
    const picked: unknown[] = [];
    const { viewport, host } = openViewport(picksOf(picked));
    viewport.setView(view);
    viewport.setScene(shown());

    const showScene = () => viewport.setScene(shown());
    const steps: (() => void)[] = [
      () => {
        list = list.map((entry) => (random() < 0.3 ? someWall(entry.entityId) : entry));
        showScene();
      },
      () => {
        list = list.filter(() => random() < 0.8);
        showScene();
      },
      () => {
        list = [...list];
        list.splice(below(list.length + 1), 0, someWall(`wall-${next++}`));
        showScene();
      },
      () => {
        list = list
          .map((entry) => [random(), entry] as const)
          .sort(([a], [b]) => a - b)
          .map(([, entry]) => entry);
        showScene();
      },
      () => {
        statuses =
          random() < 0.3
            ? null
            : Object.fromEntries(
                list.map(({ entityId }) => [entityId, pick(["new", "demolish", "existing"])]),
              );
        showScene();
      },
      () => {
        // An Umbau-Filter or a Layer, and back.
        hidden =
          hidden.size > 0
            ? new Set()
            : new Set(list.map(({ entityId }) => entityId).filter(() => random() < 0.5));
        showScene();
      },
      () => {
        display = {
          pens: pick([PENS, OTHER_PENS]),
          fills: Object.fromEntries(
            list.flatMap(({ entityId }) => (random() < 0.3 ? [[entityId, "#eeeeee"]] : [])),
          ),
        };
        showScene();
      },
      () => {
        withLines = !withLines;
        showScene();
      },
      () => {
        view = { ...view, pixelsPerMetre: pick([5, 20, 50, 200, 2000]) };
        viewport.setView(view);
        vi.advanceTimersByTime(200);
      },
      () => {
        paperScale = pick([20, 50, 100, 200]);
        viewport.setPaperScale(paperScale);
      },
      () => {
        lineWeight = lineWeight === "pen" ? "thin" : "pen";
        viewport.setLineWeight(lineWeight);
      },
      () => {
        highlighted = new Set(list.map(({ entityId }) => entityId).filter(() => random() < 0.3));
        viewport.setHighlighted(highlighted);
      },
      () => {
        comparison =
          random() < 0.4
            ? null
            : comparisonOf(
                list.flatMap(({ entityId }) =>
                  random() < 0.5
                    ? [{ entityId, change: pick(["added", "changed"] as const) }]
                    : [],
                ),
                random() < 0.5,
              );
        viewport.setComparison(comparison);
      },
    ];

    for (let step = 0; step < 60; step += 1) {
      pick(steps)();

      const freshPicked: unknown[] = [];
      const fresh = openViewport(picksOf(freshPicked));
      fresh.viewport.setView(view);
      fresh.viewport.setLineWeight(lineWeight);
      fresh.viewport.setPaperScale(paperScale);
      fresh.viewport.setComparison(comparison);
      fresh.viewport.setHighlighted(highlighted);
      fresh.viewport.setScene(shown());
      vi.advanceTimersByTime(200);

      expect(viewportContent(host), `step ${step}`).toEqual(viewportContent(fresh.host));
      expect(pictureOf(host), `step ${step}`).toEqual(pictureOf(fresh.host));
      expect(shiftedHatches(host, fresh.host), `step ${step}`).toEqual([]);
      picked.length = 0;
      for (const own of [host, fresh.host]) {
        for (const point of [{ x: 1.5, y: 0.1 }, { x: 3.5, y: 0.6 }, { x: 5.5, y: 0.25 }]) {
          fireEvent.click(own, clientPoint(own as HTMLElement, point, view.centre));
        }
      }
      expect(picked, `step ${step}`).toEqual(freshPicked);
      close(opened.pop()!);
    }
  },
);
