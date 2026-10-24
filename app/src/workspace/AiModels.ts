import { useEffect, useState } from "react";

import type { AiModel, AiProviderInfo, BackendClient } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/** The AI providers with their models (#220) as the head of the chat and „Konten“ use them. */
export interface AiProviders {
  /** The providers in their order; empty until they are loaded, and without any. */
  readonly providers: readonly AiProviderInfo[];
  /**
   * Sets the standard model of `provider` to `model`, any name; `null` takes the choice back.
   * The core's message if it did not, else `null`.
   */
  setDefaultModel(provider: string, model: string | null): Promise<string | null>;
}

/** Who loads the providers of a backend, so a change in one place shows everywhere. */
const loaders = new WeakMap<BackendClient, Set<() => void>>();

function changed(backend: BackendClient): void {
  for (const load of loaders.get(backend) ?? []) {
    load();
  }
}

/**
 * The AI providers with the models their adapters ship and the standard model of each (#220):
 * loaded from the backend and loaded again whenever a standard model is set, also through
 * another component.
 */
export function useAiProviders(): AiProviders {
  const backend = useBackend();
  const [providers, setProviders] = useState<readonly AiProviderInfo[]>([]);

  useEffect(() => {
    let current = true;
    const load = () => {
      void backend.aiProviders().then((loaded) => {
        if (current) {
          setProviders(loaded);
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
    providers,
    async setDefaultModel(provider, model) {
      const answer = await backend.setDefaultModel(provider, model);
      if (answer.status === "error") {
        return answer.error.message;
      }
      changed(backend);
      return null;
    },
  };
}

/** What the chat head says of the model named `id` of `provider`. */
export function modelNote(provider: AiProviderInfo | undefined, id: string): string {
  if (provider === undefined || provider.models.length === 0 || id === "") {
    return "";
  }
  const model: AiModel | undefined = provider.models.find((other) => other.id === id);
  if (model === undefined) {
    return "eigener Modellname";
  }
  return [model.images ? "Bilder" : null, model.pdfs ? "PDFs" : null]
    .filter((part) => part !== null)
    .join(" · ");
}
