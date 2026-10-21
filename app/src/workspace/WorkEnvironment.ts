import defaults from "./work-environment.json";

/** Arbeitsumgebung: Einstellungen des Nutzers für die Sitzung, nicht des Projekts. */
export interface WorkEnvironment {
  /** Winkel-Liste in Grad, auf die Shift einrastet. */
  readonly angles: readonly number[];
  /** Fangradius in Pixeln. */
  readonly snapPixels: number;
  /** Konstruktionsraster des Grundrisses. */
  readonly grid: ConstructionGrid;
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

export const DEFAULT_WORK_ENVIRONMENT: WorkEnvironment = defaults;
