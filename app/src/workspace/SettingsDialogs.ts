import type { SettingsBranch } from "./SettingsSource";

/**
 * What opens the settings dialogs (see `ObjectSettingsDialog.tsx`), apart from the dialog: the
 * tools open their Werkzeug-Voreinstellungen, while the dialog asks the Tool Registry, which is
 * built of the tools.
 */

/** The id of the settings dialog with the layout contract. */
export const OBJECT_SETTINGS_DIALOG = "object-settings";

/**
 * The id of the dialog „Werkzeug-Voreinstellungen“ with the layout contract: the settings
 * dialog for the presets of a tool instead of components.
 */
export const TOOL_PRESETS_DIALOG = "tool-presets";

/** What the settings dialog shows: components, or the Werkzeug-Voreinstellungen of a tool. */
export type SettingsTarget = ComponentSettings | PresetSettings;

/** The settings of components. */
export interface ComponentSettings {
  /** The IDs of the components, at least one. */
  readonly entityIds: readonly string[];
  /** For components on another Model Branch, only to look at (#472). */
  readonly branch?: SettingsBranch;
}

/** The Werkzeug-Voreinstellungen of a tool. */
export interface PresetSettings {
  /** The tool as `toolPresets` names it, e.g. `slab`. */
  readonly presetsOf: string;
  /** Called once they were saved. */
  readonly onSaved: () => void;
}
