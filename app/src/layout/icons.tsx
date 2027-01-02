import type { ReactNode } from "react";

import { type Action, type ActionIcon } from "./contract";

/**
 * The symbol of `action` for a button that shows only a symbol (toolbar, snap palette,
 * topbar, #270). An action without `icon` there is a mistake of the code, not something to
 * show as text, so it throws and fails every test that shows it.
 */
export function symbolOf(action: Action): ActionIcon {
  if (action.icon === undefined) {
    throw new Error(`Die Aktion „${action.label}“ hat kein Symbol (icon), das ihr Knopf zeigt.`);
  }
  return action.icon;
}

/**
 * The shell's set of symbols for {@link ActionIcon}: simple line drawings of M4L, which M4
 * exchanges for uniform line icons. `size` in px: 18 in the toolbars, 16 in the topbar (#207).
 */
export function Icon({ name, size = 18 }: { name: ActionIcon; size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 18 18"
      aria-hidden="true"
      fill="none"
      stroke="currentColor"
    >
      {SYMBOLS[name]}
    </svg>
  );
}

const SYMBOLS: Readonly<Record<ActionIcon, ReactNode>> = {
  // An arrow pointer.
  select: <path d="M4 2.5v12l3.2-3.2 2.3 5 2-0.9-2.3-5H13.5z" strokeLinejoin="round" />,
  // A piece of wall in plan: two parallel lines, hatched between them.
  wall: (
    <>
      <rect x="2.5" y="6.5" width="13" height="5" />
      <path d="M5 11.5l3-5M9 11.5l3-5M13 11.5l2.5-4.2" />
    </>
  ),
  // A dimension line with its two extension lines and arrow ticks.
  measure: <path d="M2.5 5v8M15.5 5v8M2.5 9h13M4.5 7.5l-2 1.5 2 1.5M13.5 7.5l2 1.5-2 1.5" />,
  // A magnet: a horseshoe, open at the top.
  snap: <path d="M4 3v6a5 5 0 0 0 10 0V3M4 6h3M11 6h3M7 3v6a2 2 0 0 0 4 0V3" />,
  // A square grid of three by three cells.
  grid: <path d="M3 3h12v12H3zM7 3v12M11 3v12M3 7h12M3 11h12" strokeWidth="0.9" />,
  // The grid, faint, with a point snapped onto one of its crossings.
  "grid-snap": (
    <>
      <path d="M3 3h12v12H3zM7 3v12M11 3v12M3 7h12M3 11h12" strokeWidth="0.6" opacity="0.6" />
      <circle cx="11" cy="7" r="2.2" fill="currentColor" stroke="none" />
    </>
  ),
  // A line divided into three parts by two ticks.
  "special-snap": (
    <>
      <path d="M2.5 9h13M2.5 6.5v5M15.5 6.5v5" />
      <path d="M6.8 7v4M11.2 7v4" strokeWidth="1.6" />
    </>
  ),
  // The two axes of a coordinate system with a dot in their origin.
  "user-origin": (
    <>
      <path d="M5 15.5V2.5M2.5 13h13M3.5 4L5 2.5 6.5 4M14 11.5l1.5 1.5-1.5 1.5" />
      <circle cx="5" cy="13" r="1.6" fill="currentColor" stroke="none" />
    </>
  ),
  // The axes with an arrow turning back to the origin.
  "user-origin-reset": (
    <>
      <path d="M5 15.5V2.5M2.5 13h13" />
      <path d="M14 4.5a5 5 0 0 0-7 6M5.8 8.6l1.2 1.9 1.9-1.2" />
    </>
  ),
  // A dashed rectangle, like the outline of a Markierungsbereich in the plan.
  marquee: <rect x="2.5" y="3.5" width="13" height="11" strokeDasharray="2.2 1.6" />,
  // An arrow bending back (Rückgängig).
  undo: <path d="M7 4L3.5 7.5 7 11M3.5 7.5H11a4 4 0 0 1 0 8H8" />,
  // The same, bending forward (Wiederholen).
  redo: <path d="M11 4l3.5 3.5L11 11M14.5 7.5H7a4 4 0 0 0 0 8h3" />,
  // A point on a line: a commit (Model Commit).
  commit: (
    <>
      <path d="M2.5 9h4.3M11.2 9h4.3" />
      <circle cx="9" cy="9" r="2.2" />
    </>
  ),
  // A cube (3D).
  "three-d": (
    <path d="M9 2.5l6 3.2v6.6L9 15.5l-6-3.2V5.7zM3 5.7l6 3.3 6-3.3M9 9v6.5" strokeLinejoin="round" />
  ),
  // A magnifying glass (Suchen & Auswählen).
  "find-select": <path d="M7.5 3a4.5 4.5 0 1 0 0 9 4.5 4.5 0 0 0 0-9zM10.8 10.8l4.2 4.2" />,
  // Two levels with an arrow between them (Auf Geschoss).
  "move-storey": <path d="M3 3.5h12M3 14.5h12M9 6v6M7 10l2 2 2-2" />,
  // A wall extended up to a target line (Anpassen).
  adjust: <path d="M15 2.5v13M2.5 9H12M9.5 6.5L12 9l-2.5 2.5" />,
  // A wall cut by a line (Teilen).
  split: <path d="M2.5 11h13M9 3v12M2.5 11V8.5M15.5 11V8.5" />,
  // Two lines meeting in a corner (Schnittpunkt).
  intersection: <path d="M3 3v12h12M3 15L9 9" />,
  // A waste bin (Löschen).
  delete: <path d="M3.5 5h11M7 5V3h4v2M5 5l.7 10h6.6L13 5M7.5 8v4.5M10.5 8v4.5" />,
  // A wall with its left, middle and right reference line (Bezugsseite).
  "reference-side": <path d="M5.5 3v12M9 3v12M12.5 3v12" strokeWidth="1.1" />,
  // A list with an indented row below its first (Bauteile).
  "component-list": <path d="M3 4h12M3 8.5h12M6.5 13h8.5M3.5 10.5v2.5h2" />,
  // A speech bubble with a spark in it (KI).
  "ai-chat": (
    <>
      <path d="M3 3.5h12v8.5H8l-3.5 3v-3H3z" strokeLinejoin="round" />
      <path d="M9 5.5v4M7 7.5h4" />
    </>
  ),
  // A clock face (Verlauf: the earlier conversations of the chat).
  history: (
    <>
      <circle cx="9" cy="9" r="6" />
      <path d="M9 5.5V9l2.5 1.5" />
    </>
  ),
  // An arrow that runs round in a circle (Höchstens Runden des KI-Chats, #452).
  "ai-rounds": (
    <>
      <path d="M14.5 9A5.5 5.5 0 1 1 12.9 5.1" />
      <path d="M13.5 2.5v3h-3" />
    </>
  ),
  // A window with a bar at its side (a panel without a symbol of its own).
  panel: <path d="M2.5 3.5h13v11h-13zM7 3.5v11" strokeLinejoin="round" />,
  // Four corners pointing outwards (Vollbild, #378).
  "full-screen": <path d="M2.5 6.5v-4h4M11.5 2.5h4v4M15.5 11.5v4h-4M6.5 15.5h-4v-4" />,
  // A window split in two halves (Splitscreen, #378).
  "split-screen": <path d="M2.5 3.5h13v11h-13zM9 3.5v11" strokeLinejoin="round" />,
  // Three sheets stacked (Ebenen).
  layers: <path d="M9 3l6.5 3.5L9 10 2.5 6.5zM2.5 9.5L9 13l6.5-3.5M2.5 12L9 15.5l6.5-3.5" strokeLinejoin="round" />,
  // Two branches that part and meet again, with a commit on each (panel Git, #357).
  git: (
    <>
      <circle cx="5" cy="4" r="1.6" />
      <circle cx="5" cy="14" r="1.6" />
      <circle cx="13" cy="7" r="1.6" />
      <path d="M5 5.6v6.8M13 8.6c0 2.6-3 3.4-6.6 4.6" />
    </>
  ),
  // A check mark in a circle (Prüfung).
  validation: <path d="M9 2.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM6 9l2.3 2.3L12.2 7" strokeLinejoin="round" />,
  // A plus and a minus on either side of a stroke (Änderungen of the Compare Mode, #386).
  changes: <path d="M3 5.5h5M5.5 3v5M10 12.5h5M13.5 3.5l-9 11" />,
  // A grid of swatches (Oberflächen-Katalog).
  "surface-catalog": <path d="M3 3h5v5H3zM10 3h5v5h-5zM3 10h5v5H3zM10 10h5v5h-5z" />,
  // The Segmentarten of a Polywand (#272), which the arc methods of the infobox share (#273).
  // A straight line between its two end points (Gerade).
  straight: (
    <>
      <path d="M4.5 13.5l9-9" />
      <circle cx="4" cy="14" r="1.4" fill="currentColor" stroke="none" />
      <circle cx="14" cy="4" r="1.4" fill="currentColor" stroke="none" />
    </>
  ),
  // A line that an arc goes on from without a kink (Bogen: tangential).
  "arc-tangential": (
    <>
      <path d="M2.5 14h5" />
      <path d="M7.5 14a6.5 6.5 0 0 0 6.5-6.5" />
      <circle cx="14" cy="7.5" r="1.4" fill="currentColor" stroke="none" />
    </>
  ),
  // An arc through three marked points (Bogen: drei Punkte).
  "arc-three-points": (
    <>
      <path d="M3 13a8 8 0 0 1 12 0" />
      <circle cx="3" cy="13" r="1.4" fill="currentColor" stroke="none" />
      <circle cx="9" cy="8.4" r="1.4" fill="currentColor" stroke="none" />
      <circle cx="15" cy="13" r="1.4" fill="currentColor" stroke="none" />
    </>
  ),
  // An arc round its centre, with the radius drawn dashed (Bogen: Mitte und Radius).
  "arc-centre-radius": (
    <>
      <path d="M4 14h9" strokeDasharray="2 1.5" />
      <path d="M13 14a9 9 0 0 0-9-9" />
      <circle cx="4" cy="14" r="1.4" fill="currentColor" stroke="none" />
    </>
  ),

  // The Konstruktionsmethoden of the infobox (#273); the arcs share the symbols above.
  // One wall between two end points (Einzeln).
  "single-wall": (
    <>
      <path d="M3 11.5h12M3 6.5h12M3 6.5v5M15 6.5v5" strokeLinejoin="round" />
    </>
  ),
  // Three walls in a chain, bent twice (Polywand).
  polywall: (
    <>
      <path d="M2.5 13l4-7 5 6 4-7" strokeLinejoin="round" />
      <circle cx="2.5" cy="13" r="1.3" fill="currentColor" stroke="none" />
      <circle cx="6.5" cy="6" r="1.3" fill="currentColor" stroke="none" />
      <circle cx="11.5" cy="12" r="1.3" fill="currentColor" stroke="none" />
      <circle cx="15.5" cy="5" r="1.3" fill="currentColor" stroke="none" />
    </>
  ),
  // A rectangle of four walls (Rechteck).
  rectangle: <path d="M3 5h12v8H3z" strokeLinejoin="round" />,
  // A rectangle turned against the axes (Gedrehtes Rechteck).
  "rotated-rectangle": <path d="M3.5 8.5l7-5.5 4.5 5.7-7 5.5z" strokeLinejoin="round" />,

  // The Edit Actions of the Pet Palette (#271).
  // A wall end with a dot at its corner and an arrow to the new place (Ecke verschieben).
  corner: <path d="M3 15V6h6M3 15h9M12 4.5a1.5 1.5 0 1 0 0 3 1.5 1.5 0 0 0 0-3zM13.5 10l2 2-2 2" />,
  // A wall line cut in two by a gap with a tick (Wand teilen).
  "split-wall": <path d="M2.5 9h4.5M11 9h4.5M9 4v3M9 11v3M7 7l-1-1M11 11l1 1" />,
  // A four-way arrow (Verschieben).
  move: <path d="M9 2.5v13M2.5 9h13M7 4.5l2-2 2 2M7 13.5l2 2 2-2M4.5 7l-2 2 2 2M13.5 7l2 2-2 2" />,
  // A circular arrow around a point (Drehen).
  rotate: <path d="M14.5 9A5.5 5.5 0 1 1 9 3.5c1.6 0 3 .7 4 1.7M13.5 2.5v3h-3M9 8a1 1 0 1 0 0 2 1 1 0 0 0 0-2z" />,
  // Two triangles either side of a dashed axis (Spiegeln).
  mirror: <path d="M9 2.5v13M7 5L2.5 14H7zM11 5l4.5 9H11z" strokeLinejoin="round" />,
  // A wall on a base with an arrow upwards (Erhöhen).
  raise: <path d="M3 15.5h12M5 12.5h8M9 10V2.5M6 5.5l3-3 3 3" />,
  // Two parallel lines with a small arrow across (Versetzen).
  offset: <path d="M2.5 6.5h13M2.5 11.5h13M9 3v3.5M9 11.5V15M7.5 13.5L9 15l1.5-1.5" />,
  // A row of three equal squares (Multiplizieren).
  multiply: <path d="M2 6.5h3.5v5H2zM7.3 6.5h3.5v5H7.3zM12.5 6.5H16v5h-3.5z" strokeLinejoin="round" />,
  // An opening in a wall with an arrow to each side (Entlang der Wand verschieben, #337).
  "move-along": <path d="M2 14.5h14M6.5 4.5h5v7h-5zM4 6.5 1.5 8 4 9.5M14 6.5 16.5 8 14 9.5" />,
  // An opening in the upper wall with an arrow down into the lower wall (In andere Wand verschieben, #338).
  rehost: <path d="M2 4.5h14M2 14.5h14M6.5 2.5h5v4h-5zM9 7.5v5M7.3 11l1.7 1.7 1.7-1.7" />,
  // An opening between two wall ends with an arrow into each side (In Wand einpassen, #347).
  "fit-to-wall": <path d="M2.5 3v12M15.5 3v12M5.5 9h7M7.5 7 5.5 9l2 2M10.5 7l2 2-2 2" />,
  // A door seen from above mirrored at a dashed axis: two leaves with their hinge (Links/rechts spiegeln, #342).
  "flip-hinge": <path d="M9 2v14M7 4.5v9L2 9zM11 4.5v9l5-4.5z" strokeLinejoin="round" />,
  // A quarter-circle swing arc with an arrow turning it to the other side of the wall (Aufschlag wechseln, #342).
  "flip-swing": <path d="M2 9h14M4.5 9V3M4.5 3a6 6 0 0 1 6 6M13.5 9v6M13.5 15a6 6 0 0 1-6-6" strokeLinejoin="round" />,
  // A straight line bent into an arc (Kante krümmen).
  curve: <path d="M2.5 14C5 4 13 4 15.5 14M2.5 14h13" strokeDasharray="1.5 1.5" />,

  // The tool Decke and its method Polygon (#303).
  // A slab seen at an angle: a flat plate with its thickness (Decke).
  slab: <path d="M2.5 9.5l6-4 7 2.5-6 4zM2.5 9.5v2.5l7 2.5 6-4V8M9.5 12v2.5" strokeLinejoin="round" />,
  // A closed outline of five corners with a dot on each (Polygon).
  polygon: (
    <>
      <path d="M3 13l1.5-8 6.5-2 4 6-5 5.5z" strokeLinejoin="round" />
      <circle cx="3" cy="13" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="4.5" cy="5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="11" cy="3" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="15" cy="9" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="10" cy="14.5" r="1.2" fill="currentColor" stroke="none" />
    </>
  ),
  // The method Kreis of the tool Decke (#304).
  // A circle with its centre and a dashed radius (Kreis).
  circle: (
    <>
      <circle cx="9" cy="9" r="6.5" />
      <path d="M9 9h6.5" strokeDasharray="2 1.5" />
      <circle cx="9" cy="9" r="1.4" fill="currentColor" stroke="none" />
    </>
  ),
  // The Pet Palette at a point and an edge of a slab (#309).
  // An edge between two corners with a new corner in its middle and a plus (Punkt einfügen).
  "vertex-insert": (
    <>
      <path d="M2.5 13.5h13M12.5 3.5v5M10 6h5" />
      <circle cx="2.5" cy="13.5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="15.5" cy="13.5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="9" cy="13.5" r="1.6" />
    </>
  ),
  // Two edges meeting in a corner that is crossed out (Punkt löschen).
  "vertex-delete": (
    <>
      <path d="M2.5 14.5L9 8l6.5 6.5" strokeLinejoin="round" />
      <path d="M6.5 2.5l5 5M11.5 2.5l-5 5" />
      <circle cx="2.5" cy="14.5" r="1.2" fill="currentColor" stroke="none" />
      <circle cx="15.5" cy="14.5" r="1.2" fill="currentColor" stroke="none" />
    </>
  ),
  // The method Zauberstab of the tool Decke (#317).
  // A wand from the bottom left with a star of four rays at its tip (Zauberstab).
  "magic-wand": (
    <>
      <path d="M3 15l7.5-7.5" strokeWidth="2" strokeLinecap="round" />
      <path d="M12.5 1.5v3M12.5 8.5v3M8 6h3M14 6h3M9.5 3l1.2 1.2M14.3 7.8l1.2 1.2M15.5 3l-1.2 1.2" strokeLinecap="round" />
    </>
  ),
  // A pentagon with a plus sign beside it (Polygon addieren).
  "polygon-add": (
    <>
      <path d="M6 3l4.5 3.3-1.7 5.2H3.2L1.5 6.3z" strokeLinejoin="round" />
      <path d="M14 10v6M11 13h6" />
    </>
  ),
  // The same pentagon with a minus sign (Polygon abziehen).
  "polygon-subtract": (
    <>
      <path d="M6 3l4.5 3.3-1.7 5.2H3.2L1.5 6.3z" strokeLinejoin="round" />
      <path d="M11 13h6" />
    </>
  ),
  // „Alle Kanten versetzen“ at an edge of a slab (#311).
  // A square inside a larger one with an arrow out from it (Alle Kanten versetzen).
  "offset-all": (
    <>
      <path d="M6 6h6v6H6z" strokeLinejoin="round" />
      <path d="M2.5 2.5h13v13h-13z" strokeLinejoin="round" strokeDasharray="1.5 1.5" />
      <path d="M12 9h3.5M14 7.5L15.5 9 14 10.5" />
    </>
  ),
  // The Edit Action „Gefälle“ of a slab (#314).
  // An arrow falling along a sloped line, over the level ground (Gefälle).
  slope: <path d="M3 5l12 6M12.8 7.7L15 11l-4 .2M2.5 15h13" strokeLinejoin="round" />,
  // „Kantenwinkel setzen“ at an edge of a slab (#313).
  // A slab seen from the side whose end face leans away from the upright, with the arc of the
  // angle between them.
  "edge-angle": (
    <>
      <path d="M2.5 6.5h9l3 5h-12z" strokeLinejoin="round" />
      <path d="M11.5 6.5v8" strokeDasharray="1.5 1.5" />
      <path d="M11.5 9.5A3 3 0 0 0 13 9.1" />
    </>
  ),
  // The Edit Action „Teilungslinie“ of a slab (#315).
  // A slab in plan, divided by a line from edge to edge, an arrow falling to it on each side.
  "slope-divider": (
    <>
      <rect x="2" y="3" width="14" height="12" rx="0.5" />
      <path d="M9 3v12" strokeDasharray="2 1.5" />
      <path d="M4 9h3.5M6 7.5L7.5 9 6 10.5M14 9h-3.5M12 7.5L10.5 9l1.5 1.5" strokeLinejoin="round" />
    </>
  ),
  // The tool *Fenster* (#331): a window in elevation, its frame and its cross of mullion and
  // transom.
  window: (
    <>
      <rect x="3" y="2.5" width="12" height="13" rx="0.5" />
      <path d="M9 2.5v13M3 8.5h12" />
    </>
  ),
  // The method *Eckfenster* of the tool *Fenster* (#441): two windows in plan, one in each wall
  // of an L corner.
  "window-corner": (
    <>
      <path d="M2 4.5h10.5v10.5" />
      <path d="M2 8.5h6.5V15" />
      <path d="M6 4.5v4M12.5 11H8.5" strokeDasharray="1.6 1.4" />
    </>
  ),
  // The anchor points of the window in the infobox (#331): a window in plan in its wall, the
  // dot on its left edge, its centre or its right edge.
  "anchor-left": (
    <>
      <path d="M1.5 7h4.5M12 7h4.5M1.5 11h4.5M12 11h4.5M6 7v4M12 7v4M6 9h6" />
      <circle cx="6" cy="9" r="1.6" fill="currentColor" />
    </>
  ),
  "anchor-center": (
    <>
      <path d="M1.5 7h4.5M12 7h4.5M1.5 11h4.5M12 11h4.5M6 7v4M12 7v4M6 9h6" />
      <circle cx="9" cy="9" r="1.6" fill="currentColor" />
    </>
  ),
  "anchor-right": (
    <>
      <path d="M1.5 7h4.5M12 7h4.5M1.5 11h4.5M12 11h4.5M6 7v4M12 7v4M6 9h6" />
      <circle cx="12" cy="9" r="1.6" fill="currentColor" />
    </>
  ),
  // The tool *Tür* (#335): a door in plan, the wall on either side, the leaf opened square to
  // it and its swing arc.
  door: <path d="M1.5 15h3M15 15h1.5M4.5 15V4.5M4.5 4.5A10.5 10.5 0 0 1 15 15" />,
  // The values of a type at the field (#345): the value goes up into the type, a stack of
  // sheets (In Typ übernehmen); it comes back from it, an arrow turning back (Auf Typ
  // zurücksetzen); a window becomes a sheet of the stack (Als Typ speichern).
  "take-into-type": <path d="M3 4.5h12M3 7.5h12M9 16v-6M6.5 12.5 9 10l2.5 2.5" />,
  "reset-to-type": <path d="M3 4.5h12M5 15.5h5.5a3.5 3.5 0 0 0 0-7H5M7.5 6 5 8.5 7.5 11" />,
  "save-as-type": (
    <>
      <rect x="2.5" y="8.5" width="7" height="7" rx="0.5" />
      <path d="M6 8.5v7M2.5 12h7M12 3v7M8.5 6.5h7" />
    </>
  ),
  // The head of the history in the panel Git (#376), in the manner of the Codicons of VS Code.
  // Aktualisieren: a circling arrow, open at the top right, its head there.
  refresh: <path d="M14.5 9a5.5 5.5 0 1 1-1.6-3.9M13.5 2.5v3h-3" strokeLinejoin="round" />,
  // Neuer Branch: a branch parting from its line, a plus beside it.
  "new-branch": (
    <>
      <circle cx="5" cy="4" r="1.6" />
      <circle cx="5" cy="14" r="1.6" />
      <circle cx="11" cy="8" r="1.6" />
      <path d="M5 5.6v6.8M11 9.6c0 2-2.6 2.8-5.6 3.6M14.5 2v4M12.5 4h4" />
    </>
  ),
  // Fetch (#405): the commits come down from the Remote, a dot above, without reaching the
  // tray of the project (Pull will).
  fetch: (
    <>
      <circle cx="9" cy="3" r="1.5" />
      <path d="M9 6v9M5.5 11.5 9 15l3.5-3.5" strokeLinejoin="round" />
    </>
  ),
  // Push (#405): an arrow up out of the tray of the project.
  push: <path d="M9 12V2.5M5.5 6 9 2.5 12.5 6M3 11v4.5h12V11" strokeLinejoin="round" />,
  // Pull (#406): an arrow down into the tray of the project.
  pull: <path d="M9 2.5V12M5.5 8.5 9 12l3.5-3.5M3 11v4.5h12V11" strokeLinejoin="round" />,
  // Two speech bubbles, one answering the other (Kommentare, #383).
  comments: (
    <path
      d="M2.5 3h9v6.5H6L3.5 12V9.5h-1zM13.5 6.5h2v6.5h-1V15l-2.5-2h-4.5v-1.5"
      strokeLinejoin="round"
    />
  ),
  // A sheet with a folded corner and lines of text (Notizblock, #384).
  notes: (
    <path d="M4 2.5h7l3 3v10H4zM11 2.5v3h3M6.5 8.5h5M6.5 11h5" strokeLinejoin="round" />
  ),
  // The same sheet with a plus (Neue Notiz, #384).
  // The switch „Vergleich“ in the head of a view (#386): a plan over its dashed base.
  compare: (
    <>
      <path d="M2.5 4.5h8v8h-8z" strokeLinejoin="round" />
      <path d="M7.5 6.5h8v8h-8z" strokeDasharray="2 1.5" strokeLinejoin="round" />
    </>
  ),
  // „Geändert violett“ (#394): a changed component only in its new state, filled.
  "changed-violet": (
    <>
      <path d="M3 6h12v6H3z" fill="currentColor" fillOpacity="0.35" strokeLinejoin="round" />
      <path d="M6 3.5l1.5 1.5M12 3.5L10.5 5" />
    </>
  ),
  "new-note": (
    <path d="M4 2.5h7l3 3v10H4zM11 2.5v3h3M9 7.5v5M6.5 10h5" strokeLinejoin="round" />
  ),
  "new-issue": <path d="M9 2.5a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13zM9 6v6M6 9h6" />,
  // Two sheets, one over the other (ID kopieren, #425).
  copy: <path d="M6.5 6.5h8v8h-8zM11.5 6.5v-3h-8v8h3" strokeLinejoin="round" />,
  // A box with an arrow out of its corner (Auf GitHub öffnen, #425).
  "open-external": (
    <path d="M8 3.5H3.5v11h11V10M10.5 3h4.5v4.5M15 3 8.5 9.5" strokeLinejoin="round" />
  ),
  // The Auswahlmethode (#430), like the rectangle of „Auswahl“ in the plan: dashed across a
  // component that sticks out of it (berührt), solid around one inside it (vollständig enthalten).
  "selection-touched": (
    <>
      <rect x="2.5" y="2.5" width="10" height="10" strokeDasharray="2.2 1.6" />
      <rect x="9.5" y="9.5" width="6" height="6" />
    </>
  ),
  "selection-contained": (
    <>
      <rect x="2.5" y="2.5" width="13" height="13" />
      <rect x="6.5" y="6.5" width="5" height="5" />
    </>
  ),
  // Schließen: a cross, like the close of a notice in VS Code (#463).
  close: <path d="M4.5 4.5l9 9M13.5 4.5l-9 9" />,
  // A bookmark (Vorgaben: what the AI remembers, #518).
  "ai-directives": <path d="M5 2.5h8v13l-4-3.2-4 3.2z" strokeLinejoin="round" />,
  // A pencil.
  edit: <path d="M3 15l.8-3.3 8.4-8.4 2.5 2.5-8.4 8.4zM10.5 5l2.5 2.5" strokeLinejoin="round" />,
  // A globe and a folder: where an AI Directive holds.
  "all-projects": (
    <>
      <circle cx="9" cy="9" r="6.5" />
      <path d="M2.5 9h13M9 2.5c-3.6 3.8-3.6 9.2 0 13M9 2.5c3.6 3.8 3.6 9.2 0 13" />
    </>
  ),
  "this-project": <path d="M2.5 14.5v-11H7l1.5 2h7v9z" strokeLinejoin="round" />,
  // A small box with an arrow into an open one (In Block aufnehmen, #642).
  "take-into-block": (
    <path
      d="M10 5.5H2.5v10h10V8M4.8 13.2h4M15.5 2.5 7.5 10.5M7.5 6.8v3.7h3.7"
      strokeLinejoin="round"
    />
  ),
  // The same with the arrow out of it (Aus Block lösen, #642).
  "release-from-block": (
    <path d="M10 5.5H2.5v10h10V8M4.8 13.2h4M7.5 10.5l8-8M11.8 2.5h3.7v3.7" strokeLinejoin="round" />
  ),
  // A tree of sheets: one, and two below it at its line (Navigator, #580).
  navigator: (
    <path
      d="M2.5 2.5h5v4h-5zM10 7.5h5.5v3H10zM10 12.5h5.5v3H10zM5 6.5V14h5M5 9h5"
      strokeLinejoin="round"
    />
  ),
  // The corners of a frame around a view, and a plus (Saved View anlegen, #580).
  "new-saved-view": (
    <path
      d="M2.5 6V2.5H6M12 2.5h3.5V6M2.5 12v3.5H6M12 15.5h3.5V12M9 6v6M6 9h6"
      strokeLinejoin="round"
    />
  ),
  // A disk (Saved View speichern, #581).
  save: (
    <path
      d="M3 3h9.5L15 5.5V15H3zM6 3v3.5h5V3M5.5 15v-5h7v5"
      strokeLinejoin="round"
    />
  ),
  // An arrow back to a line, the saved state (Saved View zurücksetzen, #581).
  reset: (
    <path d="M3 3.5v11M15 9H6M9.5 5.5 6 9l3.5 3.5" strokeLinecap="round" strokeLinejoin="round" />
  ),
  // Two crop marks around a part (Ausschnitt übernehmen, #584).
  "take-region": (
    <path d="M5.5 2v10.5H16M2 5.5h10.5V16" strokeLinecap="round" strokeLinejoin="round" />
  ),
  // Arrows from the middle into the corners (Ganzen Grundriss zeigen, #584).
  "whole-plan": (
    <path
      d="M3 6.5V3h3.5M11.5 3H15v3.5M15 11.5V15h-3.5M6.5 15H3v-3.5M3 3l4 4M15 3l-4 4M15 15l-4-4M3 15l4-4"
      strokeLinecap="round"
      strokeLinejoin="round"
    />
  ),
  // Steps up to the right (Treppe, #609).
  stair: <path d="M2 15h3.5v-3.5H9V8h3.5V4.5H16" strokeLinejoin="round" />,
  // A window with an arrow out of its corner (Detail fördern, #647).
  "promote-detail": (
    <path
      d="M2.5 6.5h9v9h-9zM7 6.5v9M2.5 11h9M11.5 6.5l4-4M12 2.5h3.5V6"
      strokeLinejoin="round"
    />
  ),
  // The same with the arrow into it (Detail zurücknehmen, #647).
  "demote-detail": (
    <path
      d="M2.5 6.5h9v9h-9zM7 6.5v9M2.5 11h9M15.5 2.5l-4 4M11.5 3v3.5H15"
      strokeLinejoin="round"
    />
  ),
  // The window with the arrow of the pointer on it (Host auswählen, #647).
  "select-host": (
    <path
      d="M8 14.5H2.5v-12h12V8M8.5 2.5V7M2.5 8.5H7M9 9l7 2.7-3 1.3-1.3 3z"
      strokeLinejoin="round"
    />
  ),
};
