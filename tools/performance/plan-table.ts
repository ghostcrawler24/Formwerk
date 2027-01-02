/**
 * The tables of the measurement of the floor plan (#658), in Markdown, for
 * `Documentation/software-architektur/performance.md`: pure, like `table.ts`.
 */

import type { DrawCounts, DrawSource } from "../../app/src/viewport/DrawCount.ts";
import { median, timeText } from "./table.ts";

/** Times in milliseconds of the same change, each measured once. */
export interface PlanTimes {
  readonly label: string;
  readonly values: readonly number[];
}

/** What the floor plan counted for a storey or after a change. */
export interface PlanCounts {
  readonly label: string;
  readonly counts: DrawCounts;
}

export function timesTable(times: readonly PlanTimes[]): string {
  return table(
    ["Wechsel", "Median", "Spanne", "Werte"],
    times.map(({ label, values }) => {
      const sorted = [...values].sort((a, b) => a - b);
      return sorted.length === 0
        ? [label, "fehlt", "fehlt", "0"]
        : [
            label,
            timeText(median(sorted)),
            `${timeText(sorted[0]!)} – ${timeText(sorted.at(-1)!)}`,
            String(sorted.length),
          ];
    }),
  );
}

/** The sources in the column „Übriges“: what is only there while somebody uses it. */
const OTHERS: readonly DrawSource[] = [
  "overlays",
  "proposed",
  "marks",
  "comparison",
  "referenceLines",
  "preview",
];

/** The draw calls by storey, „Draw Calls je Geschoss“ first. */
export function countsTable(storeys: readonly PlanCounts[]): string {
  return table(
    [
      "Geschoss",
      "**Draw Calls je Geschoss**",
      "Teile",
      "davon Füllung und Schraffur",
      "davon Pick",
      "davon Linien",
      "Unterlage",
      "Raster",
      "Übriges",
      "Summe im Bild",
      "Renderer",
    ],
    storeys.map(({ label, counts: { sources, roles, callsInView, rendererCalls } }) => [
      label,
      sources.storey.calls,
      sources.storey.parts,
      ...(["fill", "pick", "line"] as const).map((role) => roles[role]?.calls ?? 0),
      sources.underlay.calls,
      sources.grid.calls,
      OTHERS.reduce((sum, source) => sum + sources[source].calls, 0),
      callsInView,
      rendererCalls ?? "fehlt",
    ]),
  );
}

/** The geometries built by change. */
export function builtTable(changes: readonly PlanCounts[]): string {
  return table(
    ["Wechsel", "**Geschoss**", "davon Füllung und Schraffur", "davon Pick", "davon Linien", "Unterlage", "Vergleich"],
    changes.map(({ label, counts: { sources, roles } }) => [
      label,
      sources.storey.built,
      ...(["fill", "pick", "line"] as const).map((role) => roles[role]?.built ?? 0),
      sources.underlay.built,
      sources.comparison.built,
    ]),
  );
}

function table(head: readonly string[], rows: readonly (readonly (string | number)[])[]): string {
  return [head, head.map(() => "---"), ...rows].map((cells) => `| ${cells.join(" | ")} |`).join("\n");
}
