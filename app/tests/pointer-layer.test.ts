import { afterEach, expect, test } from "vitest";

import { PointerLayer } from "../src/viewport/PointerLayer";
import type { ProjectPoint } from "../src/viewport";

/*
 * Die Zeiger-Schicht des Grundrisses (#244) für sich, ohne den Rest des Viewports: Art und
 * Lage des selbst gezeichneten Zeigers (#198, #199). Die Abbildung auf den Bildschirm gibt
 * der Test vor: der Punkt (x, y) liegt bei (100 + 10·x, 50 − 10·y) px.
 */

const opened: { layer: PointerLayer; host: HTMLElement }[] = [];

afterEach(() => {
  for (const { layer, host } of opened.splice(0)) {
    layer.dispose();
    host.remove();
  }
});

function openLayer(): { layer: PointerLayer; host: HTMLElement; canvas: HTMLCanvasElement } {
  const host = document.createElement("div");
  const canvas = document.createElement("canvas");
  host.append(canvas);
  document.body.append(host);
  const layer = new PointerLayer(host, canvas, (point: ProjectPoint) => ({
    x: 100 + 10 * point.x,
    y: 50 - 10 * point.y,
  }));
  opened.push({ layer, host });
  return { layer, host, canvas };
}

/** The element of the layer, over the canvas. */
function layerOf(host: HTMLElement): HTMLElement {
  const layer = host.querySelector<HTMLElement>(".viewport-pointer");
  expect(layer).not.toBeNull();
  return layer!;
}

test("over the view it draws a black crosshair through the pointer, outside nothing", () => {
  const { layer, host, canvas } = openLayer();
  expect(canvas.style.cursor).toBe("none");
  expect(layer.shape()).toBeNull();
  expect(layerOf(host).children).toHaveLength(0);

  layer.move({ x: 2, y: 1 });
  expect(layer.shape()).toEqual({ kind: "crosshair", colour: "#000000", point: { x: 2, y: 1 } });
  const lines = [...layerOf(host).querySelectorAll<HTMLElement>(".viewport-pointer-line")];
  expect(lines.map((line) => [line.style.top, line.style.left])).toEqual([
    ["40px", "0px"],
    ["0px", "120px"],
  ]);

  layer.leave();
  expect(layer.shape()).toBeNull();
  expect(layerOf(host).children).toHaveLength(0);
});

test("it sits on the snapped point while there is one, else on the pointer", () => {
  const { layer, host } = openLayer();
  layer.move({ x: 2, y: 1 });
  layer.setSnap({ x: 3, y: 0 });
  expect(layer.shape()?.point).toEqual({ x: 3, y: 0 });
  const vertical = layerOf(host).querySelectorAll<HTMLElement>(".viewport-pointer-line")[1];
  expect(vertical.style.left).toBe("130px");

  layer.setSnap(null);
  expect(layer.shape()?.point).toEqual({ x: 2, y: 1 });
});

test("the arrow, the Pipette and the Spritze have their tip at the point", () => {
  const { layer, host } = openLayer();
  layer.setStyle("arrow");
  layer.move({ x: 1, y: 2 });
  expect(layer.shape()?.kind).toBe("arrow");
  const arrow = layerOf(host).querySelector<SVGElement>(".viewport-pointer-arrow");
  expect([arrow?.style.left, arrow?.style.top]).toEqual(["110px", "30px"]);

  layer.setTool("syringe");
  expect(layer.shape()?.kind).toBe("syringe");
  // The tool's box of 20 px reaches up from its tip.
  const syringe = layerOf(host).querySelector<SVGElement>(".viewport-pointer-syringe");
  expect([syringe?.style.left, syringe?.style.top]).toEqual(["110px", "10px"]);
  expect(layerOf(host).querySelector(".viewport-pointer-arrow")).toBeNull();

  layer.setTool(null);
  expect(layer.shape()?.kind).toBe("arrow");
});

test("while the hand moves the view, the system's hand shows and the layer draws nothing", () => {
  const { layer, host, canvas } = openLayer();
  layer.setTool("eyedropper");
  layer.move({ x: 0, y: 0 });

  layer.setHand("grab");
  expect(layer.shape()?.kind).toBe("pan");
  expect(canvas.style.cursor).toBe("grab");
  expect(layerOf(host).children).toHaveLength(0);

  layer.setHand("grabbing");
  expect(canvas.style.cursor).toBe("grabbing");

  layer.setHand(null);
  expect(canvas.style.cursor).toBe("none");
  expect(layer.shape()?.kind).toBe("eyedropper");
  expect(layerOf(host).querySelector(".viewport-pointer-eyedropper")).not.toBeNull();
});

test("it draws anew where the view now puts the point", () => {
  let shift = 0;
  const host = document.createElement("div");
  const canvas = document.createElement("canvas");
  host.append(canvas);
  document.body.append(host);
  const layer = new PointerLayer(host, canvas, (point) => ({ x: point.x + shift, y: point.y }));
  opened.push({ layer, host });
  layer.move({ x: 5, y: 5 });
  shift = 20;
  layer.draw();
  const vertical = layerOf(host).querySelectorAll<HTMLElement>(".viewport-pointer-line")[1];
  expect(vertical.style.left).toBe("25px");

  layer.dispose();
  expect(host.querySelector(".viewport-pointer")).toBeNull();
});

test("without a projection it works in px of the view, as over the 3D view (#276)", () => {
  const host = document.createElement("div");
  const canvas = document.createElement("canvas");
  host.append(canvas);
  document.body.append(host);
  const layer = new PointerLayer(host, canvas);
  opened.push({ layer, host });
  expect(canvas.style.cursor).toBe("none");

  layer.move({ x: 120, y: 40 });
  expect(layer.shape()).toEqual({ kind: "crosshair", colour: "#000000", point: { x: 120, y: 40 } });
  const lines = [...layerOf(host).querySelectorAll<HTMLElement>(".viewport-pointer-line")];
  expect(lines.map((line) => [line.style.top, line.style.left])).toEqual([
    ["40px", "0px"],
    ["0px", "120px"],
  ]);

  layer.setStyle("arrow");
  const arrow = layerOf(host).querySelector<SVGElement>(".viewport-pointer-arrow");
  expect([arrow?.style.left, arrow?.style.top]).toEqual(["120px", "40px"]);
  expect(layerOf(host).querySelector(".viewport-pointer-line")).toBeNull();
});
