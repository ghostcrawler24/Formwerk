/*
 * The details of windows and doors (ADR 0022), once for the UI and the mock: those the kernel's
 * table has (`component/opening/details.rs`), with the same names, labels, fields and groups of
 * the mesh.
 */

import type { SceneOpening } from "./BackendClient";

/** A detail of a window or door, like the `OpeningDetail` of the kernel. */
export interface OpeningDetail {
  /** Its name, e.g. `sill-interior`. */
  readonly name: string;
  readonly host: SceneOpening["kind"];
  /** What the UI calls it, e.g. „Fensterbank innen“. */
  readonly label: string;
  /** The field that holds its values, e.g. `sillInterior`; their keys start with it. */
  readonly field: string;
  /** The names of its groups in the mesh of the opening. */
  readonly meshGroups: readonly string[];
}

/** The details of windows and doors, in the order of the kernel's table. */
export const OPENING_DETAILS: readonly OpeningDetail[] = [
  {
    name: "frame",
    host: "window",
    label: "Rahmen",
    field: "frame",
    meshGroups: ["frame", "mullion", "transom", "sash"],
  },
  {
    name: "glazing",
    host: "window",
    label: "Verglasung",
    field: "glazing",
    meshGroups: ["glass"],
  },
  {
    name: "sill-interior",
    host: "window",
    label: "Fensterbank innen",
    field: "sillInterior",
    meshGroups: ["sill-interior"],
  },
  {
    name: "sill-exterior",
    host: "window",
    label: "Fensterbank außen",
    field: "sillExterior",
    meshGroups: ["sill-exterior"],
  },
  {
    name: "door-frame",
    host: "door",
    label: "Zarge",
    field: "doorFrame",
    meshGroups: ["door-frame"],
  },
  {
    name: "leaf",
    host: "door",
    label: "Türblatt",
    field: "leaf",
    meshGroups: ["leaf", "leaf-glass"],
  },
];
