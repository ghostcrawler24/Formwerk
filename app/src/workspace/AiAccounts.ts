import { useEffect, useState } from "react";

import type { AiAccount, AiKeyCheck, BackendClient } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/** The accounts with the AI providers (#218) as the dialog „Konten“ and the chat use them. */
export interface AiAccounts {
  /** The accounts in their order; `null` until they are loaded. */
  readonly accounts: readonly AiAccount[] | null;
  /** Why the accounts could not be loaded, e.g. the keychain is not reachable. */
  readonly error: string | null;
  /** Sets `key` for `provider`; the core's message if it did not, else `null`. */
  setKey(provider: string, key: string): Promise<string | null>;
  /** Removes the key of `provider`; the core's message if it did not, else `null`. */
  removeKey(provider: string): Promise<string | null>;
  /** *Prüfen*: whether the provider answers with its key. */
  check(provider: string): Promise<AiKeyCheck>;
  /**
   * Sets address and model name of the local server `provider` (#219); the core's message
   * if it refused them, else `null`.
   */
  setServer(provider: string, address: string, model: string): Promise<string | null>;
}

/** Who loads the accounts of a backend, so a change in one place shows everywhere. */
const loaders = new WeakMap<BackendClient, Set<() => void>>();

function changed(backend: BackendClient): void {
  for (const load of loaders.get(backend) ?? []) {
    load();
  }
}

/**
 * The accounts with the AI providers that take an API key (#218): loaded from the backend
 * and loaded again whenever a key is set or removed, also through another component. The UI
 * never holds a key it did not just type: the backend gives back only whether one is set and
 * its last four characters.
 */
export function useAiAccounts(): AiAccounts {
  const backend = useBackend();
  const [accounts, setAccounts] = useState<readonly AiAccount[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let current = true;
    const load = () => {
      void backend.aiAccounts().then((loaded) => {
        if (!current) {
          return;
        }
        if (loaded.status === "ok") {
          setAccounts(loaded.data);
          setError(null);
        } else {
          setError(loaded.error.message);
        }
      });
    };
    let backendLoaders = loaders.get(backend);
    if (backendLoaders === undefined) {
      backendLoaders = new Set();
      loaders.set(backend, backendLoaders);
    }
    backendLoaders.add(load);
    load();
    return () => {
      current = false;
      backendLoaders.delete(load);
    };
  }, [backend]);

  return {
    accounts,
    error,
    async setKey(provider, key) {
      const answer = await backend.setAiKey(provider, key);
      if (answer.status === "error") {
        return answer.error.message;
      }
      changed(backend);
      return null;
    },
    async removeKey(provider) {
      const answer = await backend.removeAiKey(provider);
      if (answer.status === "error") {
        return answer.error.message;
      }
      changed(backend);
      return null;
    },
    check: (provider) => backend.checkAiKey(provider),
    async setServer(provider, address, model) {
      const answer = await backend.setAiServer(provider, address, model);
      if (answer.status === "error") {
        return answer.error.message;
      }
      changed(backend);
      return null;
    },
  };
}

/** The key of `account` as the UI shows it: dots and its last four characters. */
export function maskedKey(account: AiAccount): string {
  return `••••${account.keyEnd}`;
}
