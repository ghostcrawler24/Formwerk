import type {
  AiAccount,
  AiChatLine,
  AiKeyCheck,
  AiOrderEnd,
  AiOrderEnded,
  AiOrderStatus,
  ErrorMessage,
  Result,
} from "./bindings";

/** What the AI of the mock answers (`MockBackendState.ai`); left out, it has no provider. */
export interface MockAiState {
  /** The answers, one per order in turn; an order after the last fails like the core's. */
  replies?: MockAiReply[];
  /** The accounts with providers that take a key (#218), in order; left out, none. */
  accounts?: MockAiAccount[];
}

/** An account of the mock's AI (#218), with the key the core would keep in the keychain. */
export interface MockAiAccount {
  provider: string;
  name: string;
  /** Left out, `true`. */
  keyRequired?: boolean;
  /** The key; left out, none is set. */
  key?: string;
  /** What *Prüfen* answers with a key; left out, it works. */
  check?: AiKeyCheck;
}

/** The answer of the mock's AI to one order. */
export interface MockAiReply {
  /** What the chat shows of the order. */
  lines: AiChatLine[];
  /** How the order ends; left out, `answered`. */
  status?: AiOrderStatus;
  /**
   * Whether the order changed the project (Full Access, #222), so the UI reads its state
   * anew; left out, it did not. The mock's project stays as it is.
   */
  changed?: boolean;
  /**
   * The IDs the AI selects (#229) for the app to select in the active view when the order
   * ends; left out, none.
   */
  select?: string[];
  /**
   * The answer comes once this settles, like the call of a real provider; left out, right
   * after the order. Cancelled meanwhile, the order ends as `cancelled` then.
   */
  until?: Promise<unknown>;
}

/** The core's end of an order without a provider. */
const NO_PROVIDER: AiOrderEnd = {
  status: "failed",
  lines: [{ kind: "system", ok: false, text: "Es ist kein KI-Anbieter eingerichtet." }],
};

/** The core's end of a cancelled order. */
const CANCELLED: AiOrderEnd = {
  status: "cancelled",
  lines: [{ kind: "system", ok: false, text: "Abgebrochen" }],
};

/**
 * The AI of {@link MockBackendClient} (#217): like the core, an order gets an ID at once and
 * ends later, reported to every listener of `aiOrderEnded`; the answers come from the
 * mock's state, not from a model.
 */
export class MockAi {
  readonly #replies: MockAiReply[];
  readonly #listeners = new Set<(ended: AiOrderEnded) => void>();
  readonly #cancelled = new Set<number>();
  #lastOrderId = 0;
  readonly #accounts: MockAiAccount[];

  constructor(state: MockAiState = {}) {
    this.#replies = [...(state.replies ?? [])];
    this.#accounts = (state.accounts ?? []).map((account) => ({ ...account }));
  }

  /** The accounts as the core shows them: whether a key is set and its last four characters. */
  accounts(): AiAccount[] {
    return this.#accounts.map(shownAccount);
  }

  /** Sets `key` (without spaces around it) for `provider`, like the core. */
  setKey(provider: string, key: string): Result<AiAccount, ErrorMessage> {
    const account = this.#accounts.find((other) => other.provider === provider);
    if (account === undefined) {
      return { status: "error", error: { message: `Den KI-Anbieter „${provider}“ gibt es nicht.` } };
    }
    if (key.trim() === "") {
      return { status: "error", error: { message: "Der API-Key ist leer." } };
    }
    account.key = key.trim();
    return { status: "ok", data: shownAccount(account) };
  }

  /** Removes the key of `provider`. */
  removeKey(provider: string): Result<AiAccount, ErrorMessage> {
    const account = this.#accounts.find((other) => other.provider === provider);
    if (account === undefined) {
      return { status: "error", error: { message: `Den KI-Anbieter „${provider}“ gibt es nicht.` } };
    }
    delete account.key;
    return { status: "ok", data: shownAccount(account) };
  }

  /** *Prüfen*: without a key the core's message, with one the account's `check`. */
  check(provider: string): AiKeyCheck {
    const account = this.#accounts.find((other) => other.provider === provider);
    if (account === undefined) {
      return { ok: false, message: `Den KI-Anbieter „${provider}“ gibt es nicht.` };
    }
    if (account.key === undefined) {
      return { ok: false, message: `Für ${account.name} ist kein API-Key gesetzt.` };
    }
    return account.check ?? { ok: true, message: `${account.name} antwortet, der API-Key funktioniert.` };
  }

  /**
   * Sends an order and returns its ID; whatever it asks, it gets the next answer, and
   * without an open project (`projectOpen`) the core's message. (Tests watch the orders with
   * `vi.spyOn(backend, "sendAiOrder")`.)
   */
  send(projectOpen: boolean): number {
    const orderId = ++this.#lastOrderId;
    const reply: MockAiReply | undefined = projectOpen
      ? this.#replies.shift()
      : {
          status: "failed",
          lines: [{ kind: "system", ok: false, text: "Es ist kein Projekt geöffnet." }],
        };
    void Promise.resolve(reply?.until).then(() => {
      const end: AiOrderEnd = this.#cancelled.has(orderId)
        ? CANCELLED
        : reply === undefined
          ? NO_PROVIDER
          : {
              status: reply.status ?? "answered",
              lines: reply.lines,
              changed: reply.changed ?? false,
              ...(reply.select === undefined ? {} : { select: reply.select }),
            };
      for (const listener of this.#listeners) {
        listener(structuredClone({ orderId, end }));
      }
    });
    return orderId;
  }

  /** Cancels the order `orderId`; one that already ended stays as it is. */
  cancel(orderId: number): void {
    this.#cancelled.add(orderId);
  }

  /** Calls `listener` with the end of every order from now on; the result stops it. */
  onEnded(listener: (ended: AiOrderEnded) => void): () => void {
    this.#listeners.add(listener);
    return () => this.#listeners.delete(listener);
  }
}

/** `account` as the core shows it, without the key. */
function shownAccount(account: MockAiAccount): AiAccount {
  const key = account.key === undefined ? undefined : [...account.key];
  return {
    provider: account.provider,
    name: account.name,
    keyRequired: account.keyRequired ?? true,
    keySet: key !== undefined,
    keyEnd: key !== undefined && key.length > 8 ? key.slice(-4).join("") : "",
  };
}
