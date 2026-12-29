import { useCallback, useEffect, useRef, useState } from "react";

import type {
  BackendClient,
  ErrorMessage,
  ParameterDefinition,
  ParameterSetting,
  ParameterValue,
  Result,
} from "../backend/BackendClient";
import { useBackend, useBackendActivity } from "../backend/BackendContext";
import { useAction, useOpenDialog } from "../layout/contract";
import type { DrawnKind } from "./ComponentKinds";
import { TOOL_PRESETS_DIALOG, type SettingsTarget } from "./SettingsDialogs";
import type { ToolContext } from "./ToolRegistry";

/**
 * The Werkzeug-Voreinstellungen of a tool, the values its next component starts with, as the
 * tools of the floor plan see them (see `ToolInstance.presets`): the one contract of every
 * tool that draws a component.
 */
export interface ToolPresets {
  /** The tool whose presets they are, as `toolPresets` names it, e.g. `slab` or `window`. */
  readonly tool: DrawnKind;
  /** The presets as saved, `null` until loaded. */
  readonly parameters: readonly ParameterSetting[] | null;
  /**
   * Saves `settings` into the presets (`saveToolPresets`, no change to the project and no Undo
   * Step) and, once saved, loads them anew; resolves with the answer of `saveToolPresets` once
   * the new presets are shown.
   */
  readonly savePresets: (settings: ParameterSetting[]) => Promise<Result<null, ErrorMessage>>;
  /** Opens the dialog „Werkzeug-Voreinstellungen“ for them. */
  readonly open: () => void;
}

/** The presets of a tool and the parameter list of its component, e.g. with its Assemblies. */
export interface LoadedPresets {
  readonly parameters: readonly ParameterSetting[];
  readonly list: readonly ParameterDefinition[];
}

/** What {@link useToolPresets} gives the tool that has the presets. */
export interface ToolPresetsState {
  /** For its `ToolInstance.presets`. */
  readonly presets: ToolPresets;
  /** The presets to show, `null` until loaded; while loaded anew those before. */
  readonly loaded: LoadedPresets | null;
  /**
   * Creates the next component with `work`, which gets the presets it takes: at once if they are
   * loaded, else once they are. Reading them and creating is one step in the order of the user
   * (#502): what is sent meanwhile, e.g. Rückgängig, comes after it. `work` uses the client it gets.
   */
  readonly create: (
    work: (backend: BackendClient, presets: LoadedPresets) => Promise<void>,
  ) => Promise<void>;
  /** Saves one value, as a field of the infobox does; an error goes to `handleChange`. */
  readonly change: (key: string, value: ParameterValue | null) => Promise<void>;
  /** Saves several values at once, like {@link ToolPresetsState.change}. */
  readonly changeAll: (settings: ParameterSetting[]) => Promise<void>;
}

/**
 * The Werkzeug-Voreinstellungen of the tool `tool`, called by the `use` of that tool: loaded
 * with the parameter list whenever it is switched on and after they were saved. The dialog
 * „Werkzeug-Voreinstellungen“ (registered by `useTools`) opens with {@link ToolPresets.open},
 * and with the entry „Werkzeug-Voreinstellungen: ‹label›“ of the menu „Einstellungen“, which
 * cancels a begun Edit Action first; `title` is its tooltip. Saved there, they count as picked
 * up, so the Spritze may give them. The presets are no change of the project: a long action (#502)
 * locks neither them nor their entry of the menu.
 */
export function useToolPresets({
  tool,
  label,
  title,
  context: { active, edits, eyedropper, handleChange },
}: {
  tool: DrawnKind;
  label: string;
  title: string;
  context: Pick<ToolContext, "active" | "edits" | "eyedropper" | "handleChange">;
}): ToolPresetsState {
  const backend = useBackend();
  const activity = useBackendActivity();
  const openDialog = useOpenDialog<SettingsTarget>(TOOL_PRESETS_DIALOG);
  const [loaded, setLoaded] = useState<LoadedPresets | null>(null);
  // The latest load, and what it gave, `null` until it has.
  const loading = useRef<Promise<LoadedPresets> | null>(null);
  const latest = useRef<LoadedPresets | null>(null);

  const reload = useCallback(async () => {
    const load = loadPresets(backend, tool);
    loading.current = load;
    latest.current = null;
    const presets = await load;
    // A load begun since has the newer presets.
    if (loading.current === load) {
      latest.current = presets;
      setLoaded(presets);
    }
  }, [backend, tool]);

  useEffect(() => {
    if (active) {
      void reload();
    }
  }, [active, reload]);

  const savePresets: ToolPresets["savePresets"] = async (settings) => {
    const saved = await backend.saveToolPresets(tool, settings);
    if (saved.status === "ok") {
      await reload();
    }
    return saved;
  };

  const changeAll = async (settings: ParameterSetting[]) => {
    const saved = await savePresets(settings);
    if (saved.status === "error") {
      handleChange(saved);
    }
  };

  const open = () =>
    openDialog({
      presetsOf: tool,
      onSaved: () => {
        void reload();
        eyedropper.markPickedUp();
      },
    });

  useAction({
    id: `${TOOL_PRESETS_DIALOG}-${tool}`,
    label: `Werkzeug-Voreinstellungen: ${label}`,
    menu: "settings",
    title,
    run: () => {
      edits.cancel();
      open();
    },
  });

  return {
    presets: { tool, parameters: loaded?.parameters ?? null, savePresets, open },
    loaded,
    create: (work) =>
      activity.inOrder(async (inTurn) => {
        // Already loaded, the component goes to the backend at once, with the click.
        const presets = latest.current ?? (await (loading.current ?? loadPresets(inTurn, tool)));
        await work(inTurn, presets);
      }),
    change: (key, value) => changeAll([{ key, value }]),
    changeAll,
  };
}

/**
 * The presets of `tool` and its parameter list from `backend`; none if the backend has none,
 * so the kernel decides.
 */
async function loadPresets(backend: BackendClient, tool: string): Promise<LoadedPresets> {
  const [parameters, list] = await Promise.all([
    backend.toolPresets(tool),
    backend.parameterList(tool),
  ]);
  return {
    parameters: parameters.status === "ok" ? parameters.data : [],
    list: list.status === "ok" ? list.data : [],
  };
}
