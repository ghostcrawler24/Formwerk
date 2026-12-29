import { createContext, useCallback, useEffect, useMemo, useRef, useState } from "react";

import type { AvailableUpdate, BackendClient } from "../backend/BackendClient";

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
  /** Why the last try did not install it; `null` without one, and while the next one runs. */
  readonly failure: string | null;
}

/** `null`: no updates here, so no bar. */
export const UpdatesContext = createContext<Updates | null>(null);

/**
 * Asks `backend` once per run of the app whether there is a new version, without anything
 * waiting for the answer. A check that fails says nothing.
 */
export function useUpdateCheck(backend: BackendClient): Updates {
  const [available, setAvailable] = useState<AvailableUpdate | null>(null);
  const [postponed, setPostponed] = useState(false);
  const [installing, setInstalling] = useState(false);
  const [failure, setFailure] = useState<string | null>(null);
  // The one check: a ref outlives the second run of the effect in StrictMode.
  const check = useRef<ReturnType<BackendClient["checkForUpdate"]> | null>(null);

  useEffect(() => {
    let current = true;
    check.current ??= backend.checkForUpdate();
    void check.current.then(
      (result) => {
        if (current && result.status === "ok") {
          setAvailable(result.data);
        }
      },
      () => {},
    );
    return () => {
      current = false;
    };
  }, [backend]);

  const postpone = useCallback(() => setPostponed(true), []);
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
  return useMemo(
    () => ({ notice: postponed ? null : available, postpone, install, installing, failure }),
    [available, postponed, postpone, install, installing, failure],
  );
}
