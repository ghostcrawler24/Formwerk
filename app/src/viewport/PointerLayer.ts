/**
 * The pointer the floor plan draws itself (#198), as its own layer over the canvas and under
 * the palettes: a crosshair through the point or an arrow, the Pipette or the Spritze while
 * a click would use them (#199), or the system's hand while the view moves. It knows neither
 * the scene nor the camera: the viewport tells it where the pointer is and how a project
 * point lies on the screen, so changes to the pointer leave the floor plan alone.
 */

import type {
  ProjectPoint,
  ViewportPointerKind,
  ViewportPointerShape,
  ViewportPointerStyle,
  ViewportPointerTool,
} from "./ViewportTypes";

/** The colour of the pointer the view draws: black, also over the selection. */
const POINTER_COLOUR = "#000000";

/**
 * The hand of the system while it moves the view: open (`"grab"`) while Space is held, closed
 * (`"grabbing"`) while a button moves it.
 */
export type PointerHand = "grab" | "grabbing";

/**
 * The pointer layer of a viewport in `host`, over `canvas`, whose system pointer it hides.
 * `toScreen` gives the place of a project point in px from the top left corner of the view,
 * as the view shows it now. Throw it away with {@link dispose}.
 */
export class PointerLayer {
  readonly #canvas: HTMLCanvasElement;
  readonly #toScreen: (point: ProjectPoint) => { x: number; y: number };
  /** The layer the pointer is drawn on, over the canvas and under the palettes. */
  readonly #layer: HTMLDivElement;
  /** Whether the pointer is over the view. */
  #over = false;
  /** The pointer as the last move reported it, in project coordinates; `null` outside. */
  #raw: ProjectPoint | null = null;
  /** The kind of pointer the user chose, see {@link setStyle}. */
  #style: ViewportPointerStyle = "crosshair";
  /** The Pipette or Spritze a click would use, see {@link setTool}; `null`: none. */
  #tool: ViewportPointerTool | null = null;
  /** The snapped point the pointer sits on, see {@link setSnap}; `null`: none. */
  #snap: ProjectPoint | null = null;
  /** The hand while the view moves, see {@link setHand}; `null`: none. */
  #hand: PointerHand | null = null;

  constructor(
    host: HTMLElement,
    canvas: HTMLCanvasElement,
    toScreen: (point: ProjectPoint) => { x: number; y: number },
  ) {
    this.#canvas = canvas;
    this.#toScreen = toScreen;
    // The view draws its own pointer (#198).
    canvas.style.cursor = "none";
    this.#layer = document.createElement("div");
    this.#layer.className = "viewport-pointer";
    host.append(this.#layer);
  }

  /** Whether the pointer is over the view. */
  get over(): boolean {
    return this.#over;
  }

  /** The pointer as the last move reported it, in project coordinates; `null` outside. */
  get point(): ProjectPoint | null {
    return this.#raw;
  }

  /** The pointer moved over the view to `point`; `null` where the view has no point for it. */
  move(point: ProjectPoint | null): void {
    this.#over = true;
    this.#raw = point;
    this.draw();
  }

  /** The pointer left the view. */
  leave(): void {
    this.#over = false;
    this.#raw = null;
    this.draw();
  }

  /**
   * Chooses the pointer drawn over the view (#198): a `crosshair` through the point or an
   * `arrow`.
   */
  setStyle(style: ViewportPointerStyle): void {
    if (style !== this.#style) {
      this.#style = style;
      this.draw();
    }
  }

  /**
   * Shows the Pipette or Spritze instead of the chosen pointer while a click would use it
   * (#199); `null`: the chosen pointer again. The hand goes before.
   */
  setTool(tool: ViewportPointerTool | null): void {
    if (tool !== this.#tool) {
      this.#tool = tool;
      this.draw();
    }
  }

  /** Names the point the pointer sits on, e.g. the point a tool snapped to; `null`: the pointer. */
  setSnap(point: ProjectPoint | null): void {
    const same =
      point === null || this.#snap === null
        ? point === this.#snap
        : point.x === this.#snap.x && point.y === this.#snap.y;
    if (!same) {
      this.#snap = point;
      this.draw();
    }
  }

  /** Shows the system's hand instead of the drawn pointer while the view moves; `null`: none. */
  setHand(hand: PointerHand | null): void {
    this.#hand = hand;
    // The hand is the system's; otherwise the system pointer is hidden, the view draws its own.
    this.#canvas.style.cursor = hand ?? "none";
    this.draw();
  }

  /** What the pointer shows now, `null` outside the view. */
  shape(): ViewportPointerShape | null {
    if (!this.#over) {
      return null;
    }
    return {
      kind: this.#kind(),
      colour: POINTER_COLOUR,
      point: this.#snap ?? this.#raw,
    };
  }

  /**
   * Draws the pointer anew: two lines across the view, an arrow or a tool; e.g. after the view
   * moved, so that it stays on its point.
   */
  draw(): void {
    const layer = this.#layer;
    const shape = this.shape();
    layer.replaceChildren();
    if (shape === null || shape.point === null || shape.kind === "pan") {
      return;
    }
    const { x, y } = this.#toScreen(shape.point);
    if (shape.kind === "crosshair") {
      const horizontal = document.createElement("div");
      horizontal.className = "viewport-pointer-line";
      horizontal.style.cssText = `left:0;width:100%;top:${y}px;height:1px;background:${shape.colour}`;
      const vertical = document.createElement("div");
      vertical.className = "viewport-pointer-line";
      vertical.style.cssText = `top:0;height:100%;left:${x}px;width:1px;background:${shape.colour}`;
      layer.append(horizontal, vertical);
      return;
    }
    if (shape.kind === "eyedropper" || shape.kind === "syringe") {
      // The tip sits on the point, the body reaches up and to the right.
      const look = { left: x, top: y - 20, fill: "#ffffff", stroke: shape.colour, strokeWidth: 1.5 };
      layer.append(
        pointerSymbol(shape.kind, POINTER_TOOL_PATHS[shape.kind], { width: 20, height: 20 }, look),
      );
      return;
    }
    const look = { left: x, top: y, fill: shape.colour, stroke: "#ffffff", strokeWidth: 1 };
    layer.append(pointerSymbol("arrow", POINTER_ARROW_PATH, { width: 14, height: 20 }, look));
  }

  /** Removes the layer. */
  dispose(): void {
    this.#layer.remove();
  }

  /** The kind of pointer now: the hand while the view moves or Space is held. */
  #kind(): ViewportPointerKind {
    return this.#hand !== null ? "pan" : (this.#tool ?? this.#style);
  }
}

/** The outline of the arrow pointer, its tip at (0, 0) of a 14 × 20 box. */
const POINTER_ARROW_PATH = "M0 0 L0 16 L4 12 L7 19 L9.5 18 L6.5 11 L12 11 Z";

/** The outlines of the Pipette and the Spritze, their tip at (1, 19) of a 20 × 20 box. */
const POINTER_TOOL_PATHS: Readonly<Record<ViewportPointerTool, string>> = {
  eyedropper: "M1 19 L3 13 L12 4 L16 8 L7 17 Z M12 4 L15 1 L19 5 L16 8",
  syringe: "M1 19 L6 14 M5 10 L10 15 M7 8 L14 15 L17 12 L10 5 Z M12 3 L17 8",
};

/**
 * A symbol of the pointer layer: an SVG `size` px with the class `viewport-pointer-{kind}`
 * and the one path `d`, its top left corner at (`left`, `top`) px of the layer.
 */
function pointerSymbol(
  kind: "arrow" | ViewportPointerTool,
  d: string,
  size: { width: number; height: number },
  look: { left: number; top: number; fill: string; stroke: string; strokeWidth: number },
): SVGSVGElement {
  const svg = "http://www.w3.org/2000/svg";
  const symbol = document.createElementNS(svg, "svg");
  symbol.setAttribute("class", `viewport-pointer-${kind}`);
  symbol.setAttribute("width", String(size.width));
  symbol.setAttribute("height", String(size.height));
  symbol.setAttribute("viewBox", `0 0 ${size.width} ${size.height}`);
  symbol.style.left = `${look.left}px`;
  symbol.style.top = `${look.top}px`;
  const path = document.createElementNS(svg, "path");
  path.setAttribute("d", d);
  path.setAttribute("fill", look.fill);
  path.setAttribute("stroke", look.stroke);
  path.setAttribute("stroke-width", String(look.strokeWidth));
  symbol.append(path);
  return symbol;
}
