import { useCallback, useRef, useState } from "react";

import type {
  ErrorMessage,
  ObjectParameter,
  ParameterDefinition,
  ParameterValue,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAnswerEffect, useLoad } from "../project/ProjectContext";
import { parameterListOf } from "../project/questions";
import type { ChangeHandler } from "./Changes";

/** What the infobox shows of the selected component, and how to load it anew after a change. */
export interface InfoboxSettings<Settings> {
  readonly settings: Settings;
  /** Loads the settings anew and settles once the latest ones are shown. */
  readonly reload: () => Promise<void>;
}

/**
 * The settings of the component `entityId` for the infobox, from `load` (the same function until
 * it would answer otherwise), loaded anew whenever they may have changed; `null` without a
 * component, until loaded and when `load` gives none. While the same component is loaded anew, the
 * settings loaded before stay, so the fields do not vanish.
 * After an error of the core the next state asks anew, whatever it changed (`failed`).
 *
 * A field of the infobox keeps what was typed or chosen until its promise settles. The answer of
 * the core to a change comes before the new values, so a change that only waits for it would show
 * the old value again in between: the change of such a field waits for `reload` too (#652).
 */
export function useInfoboxSettings<Settings>(
  entityId: string | null,
  load: (entityId: string) => Promise<Result<Settings, ErrorMessage> | null>,
): InfoboxSettings<Settings> | null {
  const [loaded, setLoaded] = useState<{ entityId: string; settings: Settings } | null>(null);
  // The latest load; an older one that answers after it shows nothing.
  const loading = useRef<Promise<unknown> | null>(null);
  // Loads the component selected now, which may be another one once a change is through.
  const again = useRef<(() => void) | null>(null);
  const failed = useAnswerEffect(["components"], () => {
    if (entityId === null) {
      return;
    }
    const show = async () => {
      const asked = load(entityId);
      loading.current = asked;
      const answer = await asked;
      if (loading.current !== asked) {
        return;
      }
      if (answer?.status === "error") {
        failed();
      }
      setLoaded(answer?.status === "ok" ? { entityId, settings: answer.data } : null);
    };
    const run = () => void show();
    again.current = run;
    run();
    return () => {
      again.current = null;
      loading.current = null;
    };
  }, [load, entityId]);
  const reload = useCallback(async () => {
    again.current?.();
    let latest: Promise<unknown> | null;
    do {
      latest = loading.current;
      await latest;
    } while (latest !== loading.current);
  }, []);
  return entityId !== null && loaded?.entityId === entityId
    ? { settings: loaded.settings, reload }
    : null;
}

/** The parameter list of a component, its values, and what changes one of them. */
export interface ComponentParameters {
  readonly parameters: readonly ParameterDefinition[];
  readonly values: readonly ObjectParameter[];
  /**
   * Gives the parameter `key` the value `value` in the core (`changeObjectParameters`, the Undo Step
   * „Einstellungen ändern“), after `onChange`; the answer goes to `handleChange`. Settles once the
   * new values are shown.
   */
  readonly change: (key: string, value: ParameterValue | null) => Promise<void>;
}

/**
 * The {@link ComponentParameters} of the component `entityId` by the parameter list of its kind
 * `objectType`, for the infobox of a component of the project; `null` as in
 * {@link useInfoboxSettings}.
 */
export function useComponentParameters({
  objectType,
  entityId,
  onChange,
  handleChange,
}: {
  objectType: string;
  entityId: string | null;
  onChange: () => void;
  handleChange: ChangeHandler;
}): ComponentParameters | null {
  const backend = useBackend();
  const loadList = useLoad();
  const load = useCallback(
    async (id: string) => {
      const [parameters, values] = await Promise.all([
        loadList(parameterListOf(objectType)),
        backend.objectParameters([id]),
      ]);
      if (parameters.status === "error") {
        return parameters;
      }
      if (values.status === "error") {
        return values;
      }
      const data = { parameters: parameters.data, values: values.data };
      return { status: "ok" as const, data };
    },
    [backend, loadList, objectType],
  );
  const loaded = useInfoboxSettings(entityId, load);
  if (entityId === null || loaded === null) {
    return null;
  }
  return {
    ...loaded.settings,
    change: async (key, value) => {
      onChange();
      handleChange(await backend.changeObjectParameters([entityId], [{ key, value }]));
      await loaded.reload();
    },
  };
}
