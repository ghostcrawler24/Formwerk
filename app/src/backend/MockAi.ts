import { componentsOf } from "../viewport/MeshOwners";
import type {
  AiAccount,
  AiChatLine,
  AiChatRecord,
  AiChatSummary,
  AiDecision,
  AiDirective,
  AiDirectiveScope,
  AiKeyCheck,
  AiLockAnswer,
  AiMemory,
  AiModel,
  AiOpenEntry,
  AiOpenSet,
  AiOrderEnd,
  AiOrderEnded,
  AiOrderStatus,
  AiOrderUsage,
  AiPriceList,
  AiProviderInfo,
  AiRates,
  AiServer,
  AiUsage,
  ErrorMessage,
  Result,
  SceneMesh,
  StoreyScene,
} from "./bindings";

/** What the AI of the mock answers (`MockBackendState.ai`); left out, it has no provider. */
export interface MockAiState {
  /** The answers, one per order in turn; an order after the last fails like the core's. */
  replies?: MockAiReply[];
  /** The accounts with providers that take a key (#218), in order; left out, none. */
  accounts?: MockAiAccount[];
  /** The providers with the models their adapters ship (#220), in order; left out, none. */
  providers?: MockAiProvider[];
  /** The usage the core would report (#231), as it is; left out, none. */
  usage?: AiUsage;
  /**
   * The shipped price list (#231); left out, an empty one. A price the UI sets changes the
   * list, resetting brings this one back. The usage keeps the costs it was given.
   */
  prices?: AiPriceList;
  /**
   * The conversations already in the archive (#297), by project folder, the oldest first, each
   * with its ID and start (as the core gives them); none is current. Left out, none.
   */
  chats?: Record<string, AiChatRecord[]>;
  /** Why the memory of every project cannot be read (#517); left out, it can. */
  memoryFailure?: string;
  /** Why the memory for all projects cannot be read (#518); left out, it can. */
  globalMemoryFailure?: string;
  /**
   * The AI Directives kept already (#518), the oldest first: by project folder, and those for
   * all projects. Left out, none.
   */
  directives?: { projects?: Record<string, AiDirective[]>; global?: AiDirective[] };
}

/** A provider of the mock's AI (#220), as the core lists it. */
export interface MockAiProvider {
  id: string;
  name: string;
  /** The models of its adapter, the standard model first; left out, none. */
  models?: AiModel[];
  /** The day of that list, `YYYY-MM-DD`; left out, empty. */
  modelsAsOf?: string;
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
  /**
   * Address and model name of a local OpenAI-compatible server (#219); present, the account
   * is one of those, and its key is optional.
   */
  server?: AiServer;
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
  /** What the order took in tokens and costs (#231); left out, nothing is reported. */
  usage?: AiOrderUsage;
  /**
   * The AI Change Set the order leaves open (Approval, #223), as the core would give it with
   * `aiOpenSet`; left out, none.
   */
  openSet?: AiOpenSet;
  /**
   * The answer comes once this settles, like the call of a real provider; left out, right
   * after the order. Cancelled meanwhile, the order ends as `cancelled` then.
   */
  until?: Promise<unknown>;
}

/** The core's end of an order without a provider. */
/** The most rounds of an order when the user set no number (#452), as in the core. */
const DEFAULT_MAX_ROUNDS = 10;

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
  readonly #usage: AiUsage;
  readonly #shippedPrices: AiPriceList;
  #prices: AiPriceList;
  /** The open AI Change Set (#223) and the numbers of its entries accepted so far. */
  #openSet: AiOpenSet | null = null;
  #accepted = new Set<number>();
  readonly #accounts: MockAiAccount[];
  readonly #providers: MockAiProvider[];
  // The standard models the user set, by provider (#220), and the conversations, by project
  // folder (#281): the archive, and which of it is current (`null`: a new one, still empty).
  readonly #defaultModels = new Map<string, string>();
  #maxRounds = DEFAULT_MAX_ROUNDS;
  readonly #chats = new Map<string, { archive: AiChatRecord[]; current: number | null }>();
  /** The AI Directives kept (#517), by project folder, and those for all projects (#518). */
  readonly #directives = new Map<string, AiDirective[]>();
  #globalDirectives: AiDirective[];
  readonly #memoryFailure: string | undefined;
  readonly #globalMemoryFailure: string | undefined;

  constructor(state: MockAiState = {}) {
    this.#replies = [...(state.replies ?? [])];
    this.#accounts = (state.accounts ?? []).map((account) => ({ ...account }));
    this.#providers = (state.providers ?? []).map((provider) => ({ ...provider }));
    this.#usage = structuredClone(state.usage ?? { days: [], months: [] });
    this.#shippedPrices = structuredClone(
      state.prices ?? { asOf: "", currency: "USD", prices: [] },
    );
    this.#prices = structuredClone(this.#shippedPrices);
    this.#memoryFailure = state.memoryFailure;
    this.#globalMemoryFailure = state.globalMemoryFailure;
    this.#globalDirectives = structuredClone(state.directives?.global ?? []);
    for (const [folder, kept] of Object.entries(state.directives?.projects ?? {})) {
      this.#directives.set(folder, structuredClone(kept));
    }
    for (const [folder, archive] of Object.entries(state.chats ?? {})) {
      this.#chats.set(folder, { archive: structuredClone(archive), current: null });
    }
  }

  /** The usage as the core reports it. */
  usage(): AiUsage {
    return structuredClone(this.#usage);
  }

  /** The price list with the prices set so far. */
  prices(): AiPriceList {
    return structuredClone(this.#prices);
  }

  /** Sets the price of `model`, like the core: a price below 0 is refused. */
  setPrice(model: string, rates: AiRates): Result<AiPriceList, ErrorMessage> {
    if (!Object.values(rates).every((price) => price >= 0) || model.trim() === "") {
      return {
        status: "error",
        error: { message: "Ein Preis ist eine Zahl ab 0, für ein Modell." },
      };
    }
    const shipped = this.#shippedPrices.prices.find((price) => price.model === model);
    const changed =
      shipped === undefined ||
      (["input", "output", "cacheRead", "cacheWrite"] as const).some(
        (key) => shipped.rates[key] !== rates[key],
      );
    const known = this.#prices.prices.find((price) => price.model === model);
    if (known === undefined) {
      this.#prices.prices.push({ model, name: model, rates, changed });
    } else {
      Object.assign(known, { rates, changed });
    }
    return { status: "ok", data: this.prices() };
  }

  /** Brings the shipped price list back. */
  resetPrices(): Result<AiPriceList, ErrorMessage> {
    this.#prices = structuredClone(this.#shippedPrices);
    return { status: "ok", data: this.prices() };
  }

  /** The providers as the core lists them, with the standard model of each. */
  providers(): AiProviderInfo[] {
    return this.#providers.map((provider) => this.#shownProvider(provider));
  }

  /** Sets the standard model of `provider`; `null` or a blank name takes it back. */
  setDefaultModel(provider: string, model: string | null): Result<AiProviderInfo, ErrorMessage> {
    const known = this.#providers.find((other) => other.id === provider);
    if (known === undefined) {
      return { status: "error", error: { message: `Den KI-Anbieter „${provider}“ gibt es nicht.` } };
    }
    const name = model?.trim() ?? "";
    if (name === "") {
      this.#defaultModels.delete(provider);
    } else {
      this.#defaultModels.set(provider, name);
    }
    return { status: "ok", data: this.#shownProvider(known) };
  }

  /** The most rounds an order may take, as the user set it (#452); 10 until they did. */
  maxRounds(): number {
    return this.#maxRounds;
  }

  /** Sets the most rounds of an order, 1 to 100; another number is refused, nothing changes. */
  setMaxRounds(rounds: number): Result<number, ErrorMessage> {
    if (!Number.isInteger(rounds) || rounds < 1 || rounds > 100) {
      return {
        status: "error",
        error: { message: "Die Höchstzahl der Runden liegt zwischen 1 und 100." },
      };
    }
    this.#maxRounds = rounds;
    return { status: "ok", data: rounds };
  }

  /** The saved chat of the project in `folder`; an empty one if there is none. */
  chat(folder: string | null): Result<AiChatRecord, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const { archive, current } = this.#archive(folder);
    return { status: "ok", data: structuredClone(archive[current ?? -1] ?? { lines: [] }) };
  }

  /** Saves `chat` as the chat of the project in `folder`. */
  saveChat(folder: string | null, chat: AiChatRecord): Result<null, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    if (chat.lines.length === 0) {
      return { status: "ok", data: null };
    }
    const chats = this.#archive(folder);
    const saved = structuredClone(chat);
    if (chats.current === null) {
      chats.archive.push(saved);
      chats.current = chats.archive.length - 1;
      saved.id = `20261101-${String(chats.current).padStart(6, "0")}-000000`;
      saved.started = `2026-11-01T09:${String(30 + chats.current).padStart(2, "0")}:00Z`;
    } else {
      saved.id = chats.archive[chats.current]?.id;
      saved.started = chats.archive[chats.current]?.started;
      chats.archive[chats.current] = saved;
    }
    return { status: "ok", data: null };
  }

  /** *Neuer Chat*: the conversation of the project in `folder` stays, an empty one begins. */
  newChat(folder: string | null): Result<null, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    this.#archive(folder).current = null;
    return { status: "ok", data: null };
  }

  /** The conversations of the project in `folder`, the newest first, as the core lists them. */
  chats(folder: string | null): Result<AiChatSummary[], ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const rows = this.#archive(folder).archive.map((chat): AiChatSummary => {
      const first = chat.lines.find((line) => line.kind === "user");
      return {
        id: chat.id ?? "",
        started: chat.started ?? "",
        ...(chat.provider == null ? {} : { provider: chat.provider }),
        ...(chat.model == null ? {} : { model: chat.model }),
        lines: chat.lines.length,
        ...(first?.kind === "user" ? { firstUser: first.text.slice(0, 80) } : {}),
        ...(chat.testRun == null ? {} : { testRun: structuredClone(chat.testRun) }),
      };
    });
    return { status: "ok", data: rows.reverse() };
  }

  /** The conversation `id` of the project in `folder`; it does not become the current one. */
  chatById(folder: string | null, id: string): Result<AiChatRecord, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const found = this.#archive(folder).archive.find((chat) => chat.id === id);
    return found === undefined
      ? { status: "error", error: { message: `Das Gespräch „${id}“ gibt es nicht (mehr).` } }
      : { status: "ok", data: structuredClone(found) };
  }

  /** Deletes the conversation `id`; the current one: an empty one begins. */
  deleteChat(folder: string | null, id: string): Result<null, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const chats = this.#archive(folder);
    const position = chats.archive.findIndex((chat) => chat.id === id);
    if (position < 0) {
      return { status: "error", error: { message: `Das Gespräch „${id}“ gibt es nicht (mehr).` } };
    }
    chats.archive.splice(position, 1);
    if (chats.current === position) {
      chats.current = null;
    } else if (chats.current !== null && chats.current > position) {
      chats.current -= 1;
    }
    return { status: "ok", data: null };
  }

  /**
   * *Merken* (#517): keeps the text of the open question `id` in the current conversation, like
   * the core.
   */
  rememberDirective(folder: string | null, id: string): Result<null, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const refused = (reason: string): Result<null, ErrorMessage> => ({
      status: "error",
      error: { message: `Die Vorgabe wurde nicht gemerkt: ${reason}` },
    });
    const { archive, current } = this.#archive(folder);
    const question = archive[current ?? -1]?.lines.find(
      (line) => line.kind === "directive" && line.id === id,
    );
    if (question?.kind !== "directive") {
      return refused("Die Frage steht nicht im aktuellen Gespräch.");
    }
    if (question.state !== "open") {
      return refused("Über die Frage ist schon entschieden.");
    }
    if (this.#memoryFailure !== undefined) {
      return refused(this.#memoryFailure);
    }
    const kept = this.#kept(folder, "project");
    if (![...this.#globalDirectives, ...kept].some((other) => sameText(other.text, question.text))) {
      const directive: AiDirective = {
        id,
        text: question.text,
        scope: "project",
        source: archive[current ?? -1]?.id ?? "",
        created: new Date().toISOString().replace(/\.\d+/, ""),
      };
      this.#keep(folder, "project", [...kept, directive]);
    }
    question.state = "remembered";
    return { status: "ok", data: null };
  }

  /** The AI Directives that hold in the project in `folder` (#518), like the core. */
  memory(folder: string | null): Result<AiMemory, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const list = (scope: AiDirectiveScope) => {
      const failure = this.#failure(scope);
      return failure === undefined
        ? { directives: structuredClone(this.#kept(folder, scope)) }
        : { directives: [], failure };
    };
    return { status: "ok", data: { project: list("project"), global: list("global") } };
  }

  /** Changes the text of the AI Directive `id` of `scope` (#518). */
  editDirective(
    folder: string | null,
    scope: AiDirectiveScope,
    id: string,
    text: string,
  ): Result<null, ErrorMessage> {
    return this.#change("Die Vorgabe wurde nicht geändert", folder, scope, id, (kept, directive) => {
      const line = text.split(/\s+/).filter(Boolean).join(" ");
      if (line === "") {
        return "Die Vorgabe ist leer.";
      }
      if (line.length > 500) {
        return `Die Vorgabe ist zu lang (${line.length} Zeichen); erlaubt sind 500 Zeichen.`;
      }
      const others = [...this.#globalDirectives, ...(this.#directives.get(folder ?? "") ?? [])];
      if (others.some((other) => other.id !== id && sameText(other.text, line))) {
        return `Die Vorgabe „${line}“ gibt es schon.`;
      }
      const edited = { ...directive, text: line };
      this.#keep(folder ?? "", scope, kept.map((other) => (other.id === id ? edited : other)));
      return null;
    });
  }

  /** Makes the AI Directive `id` of `scope` hold `to` (#518). */
  moveDirective(
    folder: string | null,
    scope: AiDirectiveScope,
    id: string,
    to: AiDirectiveScope,
  ): Result<null, ErrorMessage> {
    return this.#change("Die Geltung wurde nicht geändert", folder, scope, id, (kept, directive) => {
      const failure = this.#failure(to);
      if (failure !== undefined || to === scope) {
        return failure ?? null;
      }
      const target = this.#kept(folder ?? "", to);
      if (!target.some((other) => sameText(other.text, directive.text))) {
        this.#keep(folder ?? "", to, [...target, { ...directive, scope: to }]);
      }
      this.#keep(folder ?? "", scope, kept.filter((other) => other.id !== id));
      return null;
    });
  }

  /** Deletes the AI Directive `id` of `scope` (#518). */
  deleteDirective(
    folder: string | null,
    scope: AiDirectiveScope,
    id: string,
  ): Result<null, ErrorMessage> {
    return this.#change("Die Vorgabe wurde nicht gelöscht", folder, scope, id, (kept) => {
      this.#keep(folder ?? "", scope, kept.filter((other) => other.id !== id));
      return null;
    });
  }

  /** The texts of the AI Directives kept for the project in `folder`, the oldest first. */
  directives(folder: string | null): string[] {
    return this.#kept(folder ?? "", "project").map((directive) => directive.text);
  }

  /** Runs `change` on the directive `id` of `scope`; it answers why it changed nothing. */
  #change(
    failed: string,
    folder: string | null,
    scope: AiDirectiveScope,
    id: string,
    change: (kept: AiDirective[], directive: AiDirective) => string | null,
  ): Result<null, ErrorMessage> {
    if (folder === null) {
      return { status: "error", error: { message: "Es ist kein Projekt geöffnet." } };
    }
    const kept = this.#kept(folder, scope);
    const directive = kept.find((other) => other.id === id);
    const reason =
      this.#failure(scope) ??
      (directive === undefined ? "Die Vorgabe gibt es nicht mehr." : change(kept, directive));
    return reason === null
      ? { status: "ok", data: null }
      : { status: "error", error: { message: `${failed}: ${reason}` } };
  }

  #failure(scope: AiDirectiveScope): string | undefined {
    return scope === "project" ? this.#memoryFailure : this.#globalMemoryFailure;
  }

  #kept(folder: string, scope: AiDirectiveScope): AiDirective[] {
    return scope === "project" ? (this.#directives.get(folder) ?? []) : this.#globalDirectives;
  }

  #keep(folder: string, scope: AiDirectiveScope, directives: AiDirective[]) {
    if (scope === "project") {
      this.#directives.set(folder, directives);
    } else {
      this.#globalDirectives = directives;
    }
  }

  #archive(folder: string) {
    let chats = this.#chats.get(folder);
    if (chats === undefined) {
      chats = { archive: [], current: null };
      this.#chats.set(folder, chats);
    }
    return chats;
  }

  #shownProvider(provider: MockAiProvider): AiProviderInfo {
    const models = provider.models ?? [];
    return {
      id: provider.id,
      name: provider.name,
      models: structuredClone(models),
      modelsAsOf: provider.modelsAsOf ?? "",
      defaultModel: this.#defaultModels.get(provider.id) ?? models[0]?.id ?? "",
    };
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
    if (account.key === undefined && (account.keyRequired ?? true)) {
      return { ok: false, message: `Für ${account.name} ist kein API-Key gesetzt.` };
    }
    return (
      account.check ?? {
        ok: true,
        message:
          account.key === undefined
            ? `${account.name} antwortet.`
            : `${account.name} antwortet, der API-Key funktioniert.`,
      }
    );
  }

  /**
   * Sets address and model name of the local server `provider` (without spaces around
   * them), like the core: an address must start with `http://` or `https://`.
   */
  setServer(provider: string, address: string, model: string): Result<AiAccount, ErrorMessage> {
    const account = this.#accounts.find((other) => other.provider === provider);
    if (account === undefined) {
      return { status: "error", error: { message: `Den KI-Anbieter „${provider}“ gibt es nicht.` } };
    }
    if (account.server === undefined) {
      return {
        status: "error",
        error: { message: `Für „${provider}“ lassen sich Adresse und Modell nicht einstellen.` },
      };
    }
    const trimmed = address.trim();
    if (trimmed !== "" && !/^https?:\/\//.test(trimmed)) {
      return {
        status: "error",
        error: { message: "Die Adresse muss mit http:// oder https:// beginnen." },
      };
    }
    account.server = { address: trimmed, model: model.trim() };
    return { status: "ok", data: shownAccount(account) };
  }

  /**
   * Sends an order and returns its ID; whatever it asks, it gets the next answer, and
   * without an open project (`projectOpen`) the core's message. (Tests watch the orders with
   * `vi.spyOn(backend, "sendAiOrder")`.)
   */
  send(projectOpen: boolean): number {
    const orderId = ++this.#lastOrderId;
    // A new order discards the open AI Change Set, like the core's.
    this.discardSet();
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
              ...(reply.usage === undefined ? {} : { usage: reply.usage }),
            };
      if (end.status === "answered" && reply?.openSet !== undefined) {
        this.#openSet = structuredClone(reply.openSet);
        this.#accepted = new Set();
      }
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

  /** The open AI Change Set (#223); `null` without one. */
  openSet(): AiOpenSet | null {
    return structuredClone(this.#openSet);
  }

  /** Answers the question about the lock of the entry `number` (#226): see {@link answerMockLock}. */
  answerLock(number: number, answer: AiLockAnswer): MockLockAnswer {
    return answerMockLock(this.#openSet, this.#accepted, number, answer);
  }

  /** Discards the open AI Change Set: opening or closing a project, a new order. */
  discardSet(): void {
    this.#openSet = null;
  }

  /**
   * Accepts or rejects the entries `numbers` of the open set like the core: an accepted
   * entry leaves the set and makes those that depend on it acceptable, a rejected one takes
   * those that depend on it along; the preview keeps only the components of the entries
   * left, and without one the set is gone. Returns why the decision cannot be made, `null`
   * once made.
   */
  decide(numbers: readonly number[], decision: AiDecision): string | null {
    const set = this.#openSet;
    if (set === null) {
      return "Es gibt keine offenen Vorschläge der KI.";
    }
    const asked = [...new Set(numbers)].sort((a, b) => a - b);
    for (const number of asked) {
      const entry = set.entries.find((open) => open.number === number);
      if (entry === undefined) {
        return `Es gibt keinen Eintrag ${number}.`;
      }
      if (decision === "reject") {
        continue;
      }
      if (entry.status !== "open") {
        return `Eintrag ${number} ist blockiert und kann nur abgelehnt werden.`;
      }
      const waiting = entry.dependsOn.find(
        (earlier) => !this.#accepted.has(earlier) && !asked.includes(earlier),
      );
      if (waiting !== undefined) {
        return `Eintrag ${number} ist noch nicht annehmbar: erst über Eintrag ${waiting} entscheiden.`;
      }
    }
    const gone = new Set(asked);
    if (decision === "accept") {
      asked.forEach((number) => this.#accepted.add(number));
    } else {
      for (const entry of set.entries) {
        if (entry.dependsOn.some((earlier) => gone.has(earlier))) {
          gone.add(entry.number);
        }
      }
    }
    const entries = set.entries
      .filter((entry) => !gone.has(entry.number))
      .map(
        (entry): AiOpenEntry => ({
          ...entry,
          acceptable:
            entry.status === "open" &&
            entry.dependsOn.every((earlier) => this.#accepted.has(earlier)),
        }),
      );
    if (!entries.some((entry) => entry.status === "open")) {
      this.#openSet = null;
      return null;
    }
    const shown = new Set(entries.flatMap((entry) => entry.changes.map((change) => change.entityId)));
    const keep = <T extends { entityId: string }>(items: readonly T[]) =>
      items.filter((item) => shown.has(item.entityId));
    // A mesh stays with its component or a promoted detail in it (#646).
    const keepMeshes = (meshes: readonly SceneMesh[]) =>
      meshes.filter((mesh) => componentsOf(mesh).some((id) => shown.has(id)));
    const scene = (preview: StoreyScene): StoreyScene => ({
      ...preview,
      meshes: keepMeshes(preview.meshes),
      walls: keep(preview.walls),
      cutPolygons: keep(preview.cutPolygons),
      outlines: keep(preview.outlines),
      lines: keep(preview.lines),
      planKeys: keep(preview.planKeys ?? []),
    });
    this.#openSet = {
      ...set,
      entries,
      preview: {
        scenes: set.preview.scenes.map(scene),
        ...(set.preview.viewScenes === undefined
          ? {}
          : {
              viewScenes: set.preview.viewScenes.map((view) => ({
                ...view,
                scene: scene(view.scene),
              })),
            }),
        allStoreysScene: {
          ...set.preview.allStoreysScene,
          meshes: keepMeshes(set.preview.allStoreysScene.meshes),
        },
      },
    };
    return null;
  }
}

/** What answering a question about a lock (#226) does in the mock. */
export type MockLockAnswer =
  | { status: "refused"; message: string }
  | { status: "answered"; unlock: string[] };

/**
 * Answers the question about the lock of the entry `number` of `set` (#226) like the core in
 * Approval: the entry becomes open, acceptable once the entries it depends on are accepted
 * (`accepted`), without its question and message. `unlock` gives the IDs whose AI Access
 * the mock frees; for a locked Layer (not `unlockable`) it is refused, as is an entry
 * without a question.
 */
export function answerMockLock(
  set: AiOpenSet | null,
  accepted: ReadonlySet<number>,
  number: number,
  answer: AiLockAnswer,
): MockLockAnswer {
  const entry = set?.entries.find((open) => open.number === number);
  const question = entry?.question;
  if (set === null || entry === undefined || question == null) {
    return { status: "refused", message: `Eintrag ${number} ist nicht für die KI gesperrt.` };
  }
  if (answer === "unlock" && !question.unlockable) {
    return {
      status: "refused",
      message: `Eintrag ${number} betrifft einen gesperrten Layer: den Layer entsperrt man im Ebenen-Panel; hier geht nur „Einmalig erlauben“.`,
    };
  }
  const opened: AiOpenEntry = {
    ...entry,
    status: "open",
    acceptable: entry.dependsOn.every((earlier) => accepted.has(earlier)),
    message: null,
    question: null,
  };
  set.entries = set.entries.map((open) => (open.number === number ? opened : open));
  return { status: "answered", unlock: answer === "unlock" ? question.entityIds : [] };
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
    ...(account.server === undefined ? {} : { server: { ...account.server } }),
  };
}

/** Whether two AI Directives say the same, but for upper and lower case. */
function sameText(one: string, other: string): boolean {
  return one.toLowerCase() === other.toLowerCase();
}
