import { createContext, useCallback, useContext, useMemo, useState, type ReactNode } from "react";

/**
 * A setting of the tools that holds for the session of the open project, for every tab,
 * e.g. the Konstruktionsmethode of the wall tool: not in the project, nor stored. Its key is
 * the object itself (see {@link sessionSetting}); `standard` is its value until it is set.
 */
export interface SessionSetting<T> {
  readonly standard: T;
}

/** A new session setting with the value `standard` until it is set. */
export function sessionSetting<T>(standard: T): SessionSetting<T> {
  return { standard };
}

/**
 * A new value, or how to make it from the current one, as with `useState`; a setting whose
 * value is a function takes no part in this.
 */
export type SessionUpdate<T> = T | ((current: T) => T);

/** The session settings of the open project, as {@link useSessionSettings} keeps them. */
export interface SessionSettings {
  /** The value of `setting`: its `standard` until it is set. */
  readonly get: <T>(setting: SessionSetting<T>) => T;
  /** Sets `setting`; the same function for the whole session. */
  readonly set: <T>(setting: SessionSetting<T>, update: SessionUpdate<T>) => void;
}

/**
 * The session settings of the calling component, which keeps them as long as it is mounted:
 * the open project (`Workspace`), which hands them to {@link SessionSettingsProvider}.
 */
export function useSessionSettings(): SessionSettings {
  const [values, setValues] = useState<ReadonlyMap<SessionSetting<unknown>, unknown>>(
    () => new Map(),
  );
  const set = useCallback(
    <T,>(setting: SessionSetting<T>, update: SessionUpdate<T>) =>
      setValues((current) => {
        const was = (current.has(setting) ? current.get(setting) : setting.standard) as T;
        const value =
          typeof update === "function" ? (update as (current: T) => T)(was) : update;
        return new Map(current).set(setting, value);
      }),
    [],
  );
  return useMemo(
    (): SessionSettings => ({
      get: <T,>(setting: SessionSetting<T>) =>
        (values.has(setting) ? values.get(setting) : setting.standard) as T,
      set,
    }),
    [values, set],
  );
}

const SessionSettingsContext = createContext<SessionSettings | null>(null);

/**
 * Gives `children` the session settings `settings` (see {@link useSessionSetting}); without
 * `settings`, its own for as long as it is mounted, e.g. in a test.
 */
export function SessionSettingsProvider({
  settings,
  children,
}: {
  settings?: SessionSettings;
  children: ReactNode;
}) {
  const own = useSessionSettings();
  return (
    <SessionSettingsContext.Provider value={settings ?? own}>
      {children}
    </SessionSettingsContext.Provider>
  );
}

/**
 * The value of the session setting `setting` and how to set it, for every component of the
 * open project alike, so that a tool reads and sets its settings without props through the
 * workspace and the floor plan. Outside a {@link SessionSettingsProvider} each call keeps its
 * own value, from `setting.standard` on.
 */
export function useSessionSetting<T>(
  setting: SessionSetting<T>,
): readonly [T, (update: SessionUpdate<T>) => void] {
  const shared = useContext(SessionSettingsContext);
  const own = useSessionSettings();
  const settings = shared ?? own;
  const { set } = settings;
  const change = useCallback((update: SessionUpdate<T>) => set(setting, update), [set, setting]);
  return [settings.get(setting), change];
}
