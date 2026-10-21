import defaults from "./work-environment.json";

/** Arbeitsumgebung: Einstellungen des Nutzers für die Sitzung, nicht des Projekts. */
export interface WorkEnvironment {
  /** Winkel-Liste in Grad, auf die Shift einrastet. */
  readonly angles: readonly number[];
  /** Fangradius in Pixeln. */
  readonly snapPixels: number;
}

export const DEFAULT_WORK_ENVIRONMENT: WorkEnvironment = defaults;
