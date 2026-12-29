import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState } from "react";

import type { AvailableUpdate, BackendClient } from "../backend/BackendClient";
import { useAction } from "./contract";

/** *Nach Updates suchen…* (#531), in the menu „Einstellungen“ and on the start screen. */
export const CHECK_FOR_UPDATES_LABEL = "Nach Updates suchen…";

/**
 * What this run of the app knows about new versions (#529). It lives above the start screen
 * and the workspace, so both show the same.
 */
export interface Updates {
  /** The new version to tell the user about; `null` without one, and after *Später*. */
  readonly notice: AvailableUpdate | null;
  /** *Später*: no bar until the next start. */
  readonly postpone: () => void;
  /** *Installieren und neu starten* (#530); at its end the app restarts. */
  readonly install: () => void;
  /** Whether the new version is being loaded and installed. */
  readonly installing: boolean;
  /** Why the last try did not install it; `null` without one and once anything else is asked for. */
  readonly failure: string | null;
  /** *Nach Updates suchen…* (#531): asks again; a new version shows the bar, also after *Später*. */
  readonly checkNow: () => void;
  /** Whether a check or the installing runs, so that `checkNow` cannot be asked for. */
  readonly busy: boolean;
}

/** `null`: no updates here, so no bar. */
export const UpdatesContext = createContext<Updates | null>(null);

/**
 * Asks `backend` once per run of the app whether there is a new version, without anything
 * waiting for the answer. A check that fails says nothing. `checkNow` asks again on demand
 * and hands the answer without a new version, or why there is none, to `notify`.
 */
export function useUpdateCheck(backend: BackendClient, notify: (message: string) => void): Updates {
  const [available, setAvailable] = useState<AvailableUpdate | null>(null);
  const [postponed, setPostponed] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  // Until the check at start has answered, and while one on demand runs.
  const [checking, setChecking] = useState(true);
  // The one check: a ref outlives the second run of the effect in StrictMode.
  const check = useRef<ReturnType<BackendClient["checkForUpdate"]> | null>(null);

  useEffect(() => {
    let current = true;
    check.current ??= backend.checkForUpdate();
    void check.current.then(
      (result) => {
        if (!current) {
          return;
        }
        setChecking(false);
        if (result.status === "ok") {
          setAvailable(result.data);
        }
      },
      () => {
        if (current) {
          setChecking(false);
        }
      },
    );
    return () => {
      current = false;
    };
  }, [backend]);

  const postpone = useCallback(() => {
    setPostponed(true);
    setFailure(null);
  }, []);
  const install = useCallback(() => {
    setInstalling(true);
    setFailure(null);
    const failed = (message: string) => {
      setInstalling(false);
      setFailure(message);
    };
    void backend.installUpdate().then(
      (result) => {
        // After a success the app restarts, so the bar keeps saying that it is loading.
        if (result.status === "error") {
          failed(result.error.message);
        }
      },
      (error: unknown) => failed(`Das Update konnte nicht installiert werden: ${String(error)}`),
    );
  }, [backend]);
  const checkNow = useCallback(() => {
    setChecking(true);
    setFailure(null);
    const ask = async () => {
      const result = await backend.checkForUpdate();
      if (result.status === "error") {
        notify(result.error.message);
        return;
      }
      setAvailable(result.data);
      if (result.data === null) {
        notify(`Formwerk ist aktuell (${await backend.appVersion()}).`);
        return;
      }
      setPostponed(false);
    };
    void ask()
      .catch((error: unknown) => notify(`Die Suche nach Updates ist gescheitert: ${String(error)}`))
      .finally(() => setChecking(false));
  }, [backend, notify]);
  const busy = checking || installing;
  return useMemo(
    () => ({
      notice: postponed ? null : available,
      postpone,
      install,
      installing,
      failure,
      checkNow,
      busy,
    }),
    [available, postponed, postpone, install, installing, failure, checkNow, busy],
  );
}

/** Offers {@link CHECK_FOR_UPDATES_LABEL} in the menu „Einstellungen“ of the open project. */
export function useCheckForUpdatesAction() {
  const updates = useContext(UpdatesContext);
  useAction({
    id: "check-for-updates",
    label: CHECK_FOR_UPDATES_LABEL,
    title: "Prüfen, ob es eine neue Version von Formwerk gibt",
    menu: "settings",
    disabled: updates === null || updates.busy,
    run: () => updates?.checkNow(),
  });
}
