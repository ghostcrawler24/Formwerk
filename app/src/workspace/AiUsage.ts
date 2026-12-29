import { useEffect, useState } from "react";

import type {
  AiPrice,
  AiPriceList,
  AiUsage,
  BackendClient,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/** What a million tokens of a model cost, each way the usage counts them. */
export type AiPriceValues = Pick<AiPrice, "input" | "output" | "cacheRead" | "cacheWrite">;

/** Usage and prices of the AI (#231) as the dialog „Konten“ uses them. */
export interface AiUsageAndPrices {
  /** Tokens and estimated costs by day and month; `null` until loaded. */
  readonly usage: AiUsage | null;
  /** The price list; `null` until loaded. */
  readonly prices: AiPriceList | null;
  /** Sets the prices of `model`; the core's message if it did not, else `null`. */
  setPrice(model: string, price: AiPriceValues): Promise<string | null>;
  /** Takes every change of the prices back. The core's message if it did not, else `null`. */
  resetPrices(): Promise<string | null>;
}

/** Who loads the usage of a backend, so a change in one place shows everywhere. */
const loaders = new WeakMap<BackendClient, Set<() => void>>();

/**
 * Usage and prices (#231), loaded when the dialog opens and again after each change of a
 * price, since the costs follow the prices.
 */
export function useAiUsageAndPrices(): AiUsageAndPrices {
  const backend = useBackend();
  const [usage, setUsage] = useState<AiUsage | null>(null);
  const [prices, setPrices] = useState<AiPriceList | null>(null);

  useEffect(() => {
    let current = true;
    const load = () => {
      void backend.aiUsage().then((loaded) => current && setUsage(loaded));
      void backend.aiPrices().then((loaded) => current && setPrices(loaded));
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

  function reload() {
    for (const load of loaders.get(backend) ?? []) {
      load();
    }
  }

  return {
    usage,
    prices,
    async setPrice(model, { input, output, cacheRead, cacheWrite }) {
      const answer = await backend.setAiPrice(model, input, output, cacheRead, cacheWrite);
      if (answer.status === "error") {
        return answer.error.message;
      }
      reload();
      return null;
    },
    async resetPrices() {
      const answer = await backend.resetAiPrices();
      if (answer.status === "error") {
        return answer.error.message;
      }
      reload();
      return null;
    },
  };
}

/** `tokens` for the user, e.g. `1.200.000`. */
export function formatTokens(tokens: number): string {
  return tokens.toLocaleString("de-DE");
}

/** `cost` in US dollars as an estimate, e.g. `≈ 6,00 $`; four places below one cent. */
export function formatCost(cost: number): string {
  const places = cost > 0 && cost < 0.01 ? 4 : 2;
  return `≈ ${cost.toLocaleString("de-DE", {
    minimumFractionDigits: places,
    maximumFractionDigits: places,
  })} $`;
}

/** A price in US dollars for a million tokens, as a field value, e.g. `0.1`. */
export function priceText(price: number): string {
  return String(price);
}
