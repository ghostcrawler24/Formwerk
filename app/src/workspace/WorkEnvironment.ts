import defaults from "./work-environment.json";

/** Arbeitsumgebung: Einstellungen des Nutzers für die Sitzung, nicht des Projekts. */
export interface WorkEnvironment {
  /** Winkel-Liste in Grad, auf die Shift einrastet. */
  readonly angles: readonly number[];
  /** Fangradius in Pixeln. */
  readonly snapPixels: number;
  /** Konstruktionsraster des Grundrisses. */
  readonly grid: ConstructionGrid;
  /** Gruppe „Ebenen“ (#177). */
  readonly layers: LayerEnvironment;
  /** Gruppe „Zeiger“ (#198). */
  readonly pointer: PointerEnvironment;
  /** Gruppe „Hinweise“ (#314). */
  readonly hints: HintEnvironment;
  /**
   * Diff-Farbpalette von Compare Mode und Merge (#391, #474): unverändert, gelöscht,
   * hinzugefügt und geändert, als `#rrggbb`; sie unterscheiden sich von denen des
   * Umbau-Filters.
   */
  readonly compareColors: CompareColors;
  /**
   * Ob ein geändertes Bauteil im Compare Mode als alt und neu überlagert erscheint (Standard
   * an) statt in der Farbe `changed`; die Darstellung schaltet die View (#394).
   */
  readonly compareChangedAsOverlay: boolean;
}

/** Die Diff-Farbpalette in der Arbeitsumgebung (#391, #474). */
export interface CompareColors {
  readonly unchanged: string;
  readonly deleted: string;
  readonly added: string;
  readonly changed: string;
}

/** Gruppe „Hinweise“ der Arbeitsumgebung (#314): welche Hinweise der Prüfung erscheinen. */
export interface HintEnvironment {
  /**
   * Schalter „Hinweise anzeigen“ (#302): ob das Panel „Prüfung“ und die Zähler der
   * Statusleiste überhaupt Hinweise zeigen; aus blendet alle aus, gleich wie die einzelnen
   * Schalter stehen. Warnungen und Fehler bleiben. Standard an.
   */
  readonly shown: boolean;
  /**
   * Schalter „Hinweis bei kleinem Gefälle“: ob das Panel „Prüfung“ und die Zähler der
   * Statusleiste die Warnung zeigen, dass das Gefälle eines Flachdachs unter dem
   * Mindestgefälle der Projekt-Einstellungen liegt; Standard an.
   */
  readonly smallSlope: boolean;
  /**
   * Schalter „Hinweis bei schmaler Tür“ (#347): ob das Panel „Prüfung“ und die Zähler der
   * Statusleiste den Hinweis zeigen, dass das lichte Maß einer Tür unter der Mindestbreite
   * der Projekt-Einstellungen (`minimumDoorClearWidth`) liegt; Standard an.
   */
  readonly narrowDoor: boolean;
}

/** Gruppe „Zeiger“ der Arbeitsumgebung (#198). */
export interface PointerEnvironment {
  /**
   * Der Zeiger im Grundriss, immer schwarz: `crosshair` (Fadenkreuz über die ganze View durch
   * den gefangenen Punkt, Standard) oder `arrow` (Mauszeiger).
   */
  readonly style: PointerStyle;
}

/** Die Arten des Zeigers, die der Nutzer wählt (#198). */
export type PointerStyle = "crosshair" | "arrow";

/** Gruppe „Ebenen“ der Arbeitsumgebung (#177). */
export interface LayerEnvironment {
  /**
   * Schalter „Neue Bauteile auf die aktive Ebene“: ob jede neue Wand den aktiven Layer
   * bekommt (den das Panel „Ebenen“ markiert, siehe `InputAids.activeLayer`) statt den ihrer
   * Werkzeug-Voreinstellung; Standard aus.
   */
  readonly newOnActiveLayer: boolean;
}

/**
 * Konstruktionsraster: zwei Scharen von Linien durch den Projekt-Nullpunkt, um `angle`
 * gedreht, alle `major` Meter eine Hauptlinie und alle `minor` Meter eine Nebenlinie.
 */
export interface ConstructionGrid {
  /** Hauptabstand in Metern, größer als 0. */
  readonly major: number;
  /** Nebenabstand in Metern, größer als 0. */
  readonly minor: number;
  /** Drehwinkel in Grad, gegen den Uhrzeigersinn von x. */
  readonly angle: number;
  /** Ob der Grundriss das Raster zeigt (Schalter „Raster“). */
  readonly visible: boolean;
  /** Ob Punkte auf das Raster fangen (Rasterfang, Schalter „Rasterfang“); Standard aus. */
  readonly snap: boolean;
}

export const DEFAULT_WORK_ENVIRONMENT: WorkEnvironment = defaults as WorkEnvironment;
