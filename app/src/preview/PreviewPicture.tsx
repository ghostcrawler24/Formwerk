import { useId, type ReactNode } from "react";

import { BUILTIN_TEXTURE_PIXELS, builtinTexturePixels, hatchSegments } from "../viewport";
import type { AttributePreview, PreviewHatch } from "./AttributePreview";
import "./PreviewPicture.css";

/** Width and height of a preview, in px. */
const WIDTH = 40;
const HEIGHT = 20;

/** Pixels per millimetre on paper; a length in the model counts at 1:100. */
const PIXELS_PER_MILLIMETRE = 2;

/** What each preview element shows, for {@link previewContent}. */
const contents = new WeakMap<Element, AttributePreview | null>();

/**
 * What the preview `element` shows, or the first preview inside `element`: its data, `null`
 * for an empty one (e.g. of „–“); `undefined` if there is none. For tests, which see no
 * picture.
 */
export function previewContent(element: Element): AttributePreview | null | undefined {
  const preview = contents.has(element)
    ? element
    : element.querySelector("svg.attribute-preview");
  return preview === null ? undefined : contents.get(preview);
}

/**
 * The small picture of `preview` (#186), drawn from its values: a pen as a colour field as
 * thick as the pen, a Hatch Pattern as its fill, a Building Material as its cut hatch beside
 * the colour of its Surface, a Surface as a sphere with its colour and texture, an Assembly as
 * a section through its layers (the left face on top) with their hatches, a Line Type as a
 * piece of the line. Lengths on paper count {@link PIXELS_PER_MILLIMETRE}, in the model at
 * 1:100. Without `preview` an empty frame of the same size.
 */
export function PreviewPicture({ preview }: { preview: AttributePreview | null }) {
  const id = useId().replace(/[^\w-]/g, "");
  return (
    <svg
      ref={(node) => {
        if (node !== null) {
          contents.set(node, preview);
        }
      }}
      className="attribute-preview"
      width={WIDTH}
      height={HEIGHT}
      viewBox={`0 0 ${WIDTH} ${HEIGHT}`}
      aria-hidden="true"
    >
      {preview === null ? null : picture(preview, id)}
      <rect
        className="attribute-preview-frame"
        x={0.5}
        y={0.5}
        width={WIDTH - 1}
        height={HEIGHT - 1}
        fill="none"
      />
    </svg>
  );
}

function picture(preview: AttributePreview, id: string): ReactNode {
  switch (preview.kind) {
    case "windowType":
    case "doorType":
      return <OpeningType preview={preview} />;
    case "pen": {
      const thickness = Math.min(Math.max(preview.width * 8, 1), HEIGHT - 6);
      return (
        <rect
          x={3}
          y={(HEIGHT - thickness) / 2}
          width={WIDTH - 6}
          height={thickness}
          fill={preview.color}
        />
      );
    }
    case "hatchPattern":
      return <Hatch hatch={preview.hatch} x={0} y={0} width={WIDTH} height={HEIGHT} />;
    case "buildingMaterial":
      return (
        <>
          {preview.hatch === null ? null : (
            <Hatch hatch={preview.hatch} x={0} y={0} width={WIDTH - 12} height={HEIGHT} />
          )}
          {preview.surfaceColor === null ? null : (
            <rect x={WIDTH - 12} y={0} width={12} height={HEIGHT} fill={preview.surfaceColor} />
          )}
        </>
      );
    case "surface":
      return <Sphere color={preview.color} texture={preview.texture} id={id} />;
    case "assembly": {
      const total = preview.layers.reduce((sum, layer) => sum + Math.max(layer.thickness, 0), 0);
      let top = 0;
      return preview.layers.map((layer, index) => {
        const height = total > 0 ? (Math.max(layer.thickness, 0) / total) * HEIGHT : 0;
        const y = top;
        top += height;
        return (
          // Layers have no identity of their own; their place is what they are.
          <g key={index}>
            {layer.hatch === null ? null : (
              <Hatch hatch={layer.hatch} x={0} y={y} width={WIDTH} height={height} />
            )}
            {index === 0 ? null : (
              <line className="attribute-preview-edge" x1={0} y1={y} x2={WIDTH} y2={y} />
            )}
          </g>
        );
      });
    }
    case "lineType":
    case "statusLine": {
      const factor = preview.scale === "model" ? 10 * PIXELS_PER_MILLIMETRE : PIXELS_PER_MILLIMETRE;
      const pattern = preview.dashes.flatMap(({ dash, gap }) => [dash * factor, gap * factor]);
      return (
        <line
          className="attribute-preview-line"
          x1={3}
          y1={HEIGHT / 2}
          x2={WIDTH - 3}
          y2={HEIGHT / 2}
          style={
            preview.kind === "lineType"
              ? undefined
              : {
                  stroke: preview.color ?? undefined,
                  strokeWidth:
                    preview.width === null ? undefined : Math.max(preview.width * 8, 1),
                }
          }
          strokeDasharray={pattern.length === 0 ? undefined : pattern.join(" ")}
        />
      );
    }
  }
}

/**
 * The fill of `hatch` in the rectangle at `x`, `y`: the background pen, then the solid fill
 * or the line families in the foreground pen at the pattern's opacity, from the corner of the
 * preview like the plan's from the project origin.
 */
function Hatch({
  hatch,
  x,
  y,
  width,
  height,
}: {
  hatch: PreviewHatch;
  x: number;
  y: number;
  width: number;
  height: number;
}) {
  const foreground = hatch.foreground ?? "currentColor";
  const opacity = Math.min(Math.max(hatch.opacity, 0), 100) / 100;
  // Pixels per unit of the pattern: mm on paper, m in the model at 1:100.
  const factor = hatch.scale === "model" ? 10 * PIXELS_PER_MILLIMETRE : PIXELS_PER_MILLIMETRE;
  // y up, as `hatchSegments` counts, so a line at 45° rises to the right.
  const corners = [
    [x, -y],
    [x + width, -y],
    [x + width, -(y + height)],
    [x, -(y + height)],
  ] as const;
  return (
    <g>
      {hatch.background === null ? null : (
        <rect x={x} y={y} width={width} height={height} fill={hatch.background} />
      )}
      {hatch.kind === "solid" ? (
        <rect x={x} y={y} width={width} height={height} fill={foreground} opacity={opacity} />
      ) : (
        <g stroke={foreground} strokeWidth={0.6} opacity={opacity}>
          {hatch.lines.flatMap((line, family) =>
            hatchSegments(corners, line.angle, line.spacing * factor, line.offset * factor).map(
              ([from, to], index) => (
                <line
                  key={`${family}-${index}`}
                  x1={from[0]}
                  y1={-from[1]}
                  x2={to[0]}
                  y2={-to[1]}
                />
              ),
            ),
          )}
        </g>
      )}
    </g>
  );
}

/** Cells per side of the texture on the sphere: a sample of the supplied picture. */
const TEXTURE_CELLS = 8;

/**
 * A sphere in `color`, with the supplied texture `texture` (`builtin:<name>`) tinted by it,
 * its transparent pixels open, and light from the upper left.
 */
function Sphere({ color, texture, id }: { color: string; texture: string | null; id: string }) {
  const radius = HEIGHT / 2 - 1;
  const cells = texture === null ? null : textureCells(texture);
  const tile = radius;
  const cell = tile / TEXTURE_CELLS;
  return (
    <>
      <defs>
        <radialGradient id={`${id}-light`} cx="35%" cy="30%" r="75%">
          <stop offset="0%" style={{ stopColor: "var(--preview-light)" }} stopOpacity={0.55} />
          <stop offset="55%" style={{ stopColor: "var(--preview-light)" }} stopOpacity={0} />
          <stop offset="100%" style={{ stopColor: "var(--preview-shade)" }} stopOpacity={0.45} />
        </radialGradient>
        {cells === null ? null : (
          <pattern id={`${id}-texture`} patternUnits="userSpaceOnUse" width={tile} height={tile}>
            {cells.map(({ brightness, alpha }, index) => (
              <rect
                key={index}
                x={(index % TEXTURE_CELLS) * cell}
                y={Math.floor(index / TEXTURE_CELLS) * cell}
                width={cell}
                height={cell}
                fill={tinted(color, brightness)}
                fillOpacity={alpha}
                shapeRendering="crispEdges"
              />
            ))}
          </pattern>
        )}
      </defs>
      <circle
        cx={WIDTH / 2}
        cy={HEIGHT / 2}
        r={radius}
        fill={cells === null ? color : `url(#${id}-texture)`}
      />
      <circle cx={WIDTH / 2} cy={HEIGHT / 2} r={radius} fill={`url(#${id}-light)`} />
    </>
  );
}

/** The samples of each supplied texture already taken, by its value. */
const sampled = new Map<string, readonly { brightness: number; alpha: number }[] | null>();

/**
 * The supplied texture `texture` (`builtin:<name>`) as {@link TEXTURE_CELLS} × {@link
 * TEXTURE_CELLS} cells, row by row from the top, each with the mean brightness and alpha
 * (0–1) of its pixels; `null` for none the view knows.
 */
function textureCells(texture: string): readonly { brightness: number; alpha: number }[] | null {
  const known = sampled.get(texture);
  if (known !== undefined) {
    return known;
  }
  const pixels = texture.startsWith("builtin:")
    ? builtinTexturePixels(texture.slice("builtin:".length))
    : undefined;
  const cells =
    pixels === undefined
      ? null
      : Array.from({ length: TEXTURE_CELLS * TEXTURE_CELLS }, (_, index) => {
          const size = BUILTIN_TEXTURE_PIXELS / TEXTURE_CELLS;
          // The picture runs from the bottom, the cells from the top.
          const row = TEXTURE_CELLS - 1 - Math.floor(index / TEXTURE_CELLS);
          const column = index % TEXTURE_CELLS;
          let brightness = 0;
          let alpha = 0;
          for (let y = row * size; y < (row + 1) * size; y += 1) {
            for (let x = column * size; x < (column + 1) * size; x += 1) {
              const at = (y * BUILTIN_TEXTURE_PIXELS + x) * 4;
              brightness += pixels[at] / 255;
              alpha += pixels[at + 3] / 255;
            }
          }
          return { brightness: brightness / (size * size), alpha: alpha / (size * size) };
        });
  sampled.set(texture, cells);
  return cells;
}

/** `color` (`#rrggbb`) darkened to `brightness` (0–1), as a texture tints it. */
function tinted(color: string, brightness: number): string {
  const match = /^#([0-9a-f]{2})([0-9a-f]{2})([0-9a-f]{2})$/i.exec(color);
  if (match === null) {
    return color;
  }
  const channel = (hex: string) =>
    Math.round(Number.parseInt(hex, 16) * Math.min(Math.max(brightness, 0), 1))
      .toString(16)
      .padStart(2, "0");
  return `#${channel(match[1])}${channel(match[2])}${channel(match[3])}`;
}

/**
 * A Window or Door Type (#344) in the middle of the preview: its frame, upright, with a line
 * between each two of its fields across and up; a door stands on the bottom edge, open there.
 */
function OpeningType({ preview }: { preview: Extract<AttributePreview, { kind: "windowType" | "doorType" }> }) {
  const height = HEIGHT - 6;
  const width = preview.kind === "doorType" ? height * 0.5 * preview.columns : height * 0.8;
  const x = (WIDTH - width) / 2;
  const y = preview.kind === "doorType" ? HEIGHT - height - 1 : 3;
  const across = Array.from({ length: Math.max(preview.columns - 1, 0) }, (_, index) => {
    const at = x + (width * (index + 1)) / preview.columns;
    return <line key={`c${index}`} x1={at} y1={y} x2={at} y2={y + height} stroke="currentColor" />;
  });
  const up = Array.from({ length: Math.max(preview.rows - 1, 0) }, (_, index) => {
    const at = y + height - (height * (index + 1)) / preview.rows;
    return <line key={`r${index}`} x1={x} y1={at} x2={x + width} y2={at} stroke="currentColor" />;
  });
  return (
    <g className="attribute-preview-opening">
      <rect
        x={x}
        y={y}
        width={width}
        height={height}
        fill="none"
        stroke="currentColor"
        strokeDasharray={preview.empty ? "2 2" : undefined}
      />
      {preview.empty ? null : [...across, ...up]}
    </g>
  );
}
