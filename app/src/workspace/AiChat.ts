import { useEffect, useRef, useState } from "react";

import type {
  AiChatLine,
  AiChatRecord,
  AiChatSummary,
  AiMode,
  AiOrder,
  AiOrderAttachments,
  AiOrderEnd,
  AiOrderUsage,
  AiProviderInfo,
  ProjectState,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import { useAiMemory, type AiMemoryStore } from "./AiMemory";
import { useAiProviders } from "./AiModels";
import type { TestChatSummary } from "./AiTestRuns";
import type { SelectionTargets } from "./SelectionTarget";

/** A line of the chat: what the user wrote, or a line an order added. */
export type ChatLine = AiChatLine;

/** The most rounds of an order when the user set no number; as in the core (#452). */
export const DEFAULT_MAX_ROUNDS = 10;

/** The AI Interaction Mode a new chat starts in. */
export const START_MODE: AiMode = "approval";

/**
 * What the panel shows (#282): the chat, the list of the earlier conversations, one of them
 * to read (`record`), or the list of the AI Directives (#518), without a field to write in.
 */
export type ChatView =
  | { readonly kind: "chat" }
  | { readonly kind: "history"; readonly chats: readonly AiChatSummary[] | null }
  | {
      readonly kind: "reading";
      readonly record: AiChatRecord;
      /** The other runs of the same test order (#297), the newest first; none for a chat. */
      readonly others: readonly TestChatSummary[];
    }
  | { readonly kind: "memory" };

/** The chat of the panel „KI“: its lines, its choice of provider, model and mode. */
export interface AiChat {
  /** The lines, the oldest first. */
  readonly lines: readonly ChatLine[];
  /** Whether an order is running. */
  readonly working: boolean;
  /** The providers the chat can choose from, with their models. */
  readonly providers: readonly AiProviderInfo[];
  /** The ID of the provider chosen; `null` while there is none to choose. */
  readonly provider: string | null;
  /** The model chosen, any name; empty for the provider's own standard. */
  readonly model: string;
  /** The AI Interaction Mode chosen. */
  readonly mode: AiMode;
  /** What the last order of this session took (#231); `null` before an order ended. */
  readonly usage: AiOrderUsage | null;
  /** The most rounds an order may take (#452), the setting of the user: 10 until they set one. */
  readonly maxRounds: number;
  /**
   * Sets the most rounds of the following orders; a whole number from 1 to 100 is kept for the
   * user, any other value changes nothing.
   */
  setMaxRounds(rounds: number): void;
  /** Chooses the provider `id`; the model becomes its standard model. */
  setProvider(id: string): void;
  /** Chooses the model `name`, one of the provider's list or any other. */
  setModel(name: string): void;
  /** Chooses the AI Interaction Mode. */
  setMode(mode: AiMode): void;
  /**
   * *Neuer Chat*: empties the chat and starts it with the standard model of the provider
   * chosen, in the Approval Mode. A running order is cancelled.
   */
  newChat(): void;
  /**
   * Sends `text` as an order with the choice, and the files and links attached (#230); the
   * line of the user names them. Nothing while an order is running.
   */
  send(text: string, attachments?: AiOrderAttachments): void;
  /** Cancels the running order: the chat says „Abgebrochen“ at once and drops its end. */
  cancel(): void;
  /** Adds `line` to the chat, a line of the system about the open AI Change Set (#223). */
  note(line: ChatLine): void;
  /**
   * Answers the question about the AI Directive `id` (#517), *Merken* or *Verwerfen*; its line
   * keeps the decision. Gives why the directive could not be kept, the question then stays
   * open; `null` once decided.
   */
  answerDirective(id: string, remember: boolean): Promise<string | null>;
  /** The AI Directives that hold in the open project (#518). */
  readonly memory: AiMemoryStore;
  /** *Vorgaben*: shows the list of the AI Directives, read anew. */
  openMemory(): void;
  /** What the panel shows (#282). */
  readonly view: ChatView;
  /** *Verlauf*: shows the list of the earlier conversations, read anew. */
  openHistory(): void;
  /** Reads the conversation `id` of the list, to look at it only. */
  read(id: string): void;
  /** *Zurück zum Chat*: shows the current conversation again. */
  closeView(): void;
  /**
   * Deletes the conversations `ids` (one, or those of a test run, #297) and takes them out of
   * the list. The current one empties the chat. Answers whether all went.
   */
  deleteChats(ids: readonly string[]): Promise<boolean>;
}

/** The beginning of a conversation for people: `2026-11-01T09:30:00Z` as „01.11.2026, 09:30 UTC“. */
export function chatDate(started: string | null | undefined): string {
  const match = /^(\d{4})-(\d{2})-(\d{2})T(\d{2}:\d{2})/.exec(started ?? "");
  return match === null ? (started ?? "") : `${match[3]}.${match[2]}.${match[1]}, ${match[4]} UTC`;
}

/** The day of a conversation: `2026-11-01T09:30:00Z` as „01.11.2026“. */
export function chatDay(started: string | null | undefined): string {
  return chatDate(started).split(",")[0] ?? "";
}

/** The provider and model of a chat; `null`: the standard of the providers. */
interface Choice {
  provider: string | null;
  model: string | null;
}

/** The running order: its ID once `sendAiOrder` gave it. */
interface RunningOrder {
  orderId: number | null;
}

/** The line the chat shows for a cancelled order, as the core words it. */
const CANCELLED: ChatLine = { kind: "system", ok: false, text: "Abgebrochen" };

/**
 * The chat with the AI (#217): an order goes out with `sendAiOrder`, and
 * its end comes as the event `aiOrderEnded` and adds its lines. One order runs at a time;
 * an end that comes before the ID of its order waits for it, the end of a cancelled order
 * is dropped. The components an order selected (#229) become the selection of the view shown
 * in `targets`, instead of the one it has. An order that changed the project (Full Access,
 * #222) changed it in the background: the chat then reads its state anew and hands it to
 * `onChanged`.
 *
 * An order belongs to the open project: when the chat goes with it (the project is closed),
 * the running order is cancelled.
 *
 * The order carries the provider, model and mode chosen (#220). The chat lies in the
 * user-local folder per project, never in the project: it is loaded when the chat opens and
 * saved with every change, together with the provider and model (not the mode: a chat that
 * comes back starts in the Approval Mode, so Full Access is never on by itself). The core
 * gives the AI the earlier orders of the conversation from there (#565), so an order goes out
 * only once the chat is saved with it.
 */
export function useAiChat(
  targets: SelectionTargets,
  onChanged?: (state: ProjectState) => void,
): AiChat {
  const backend = useBackend();
  const [lines, setLines] = useState<readonly ChatLine[]>([]);
  // The lines as last changed: an order saves them before React shows them (#565).
  const latest = useRef<readonly ChatLine[]>([]);
  const [working, setWorking] = useState(false);
  const { providers } = useAiProviders();
  const [choice, setChoice] = useState<Choice>({ provider: null, model: null });
  const [mode, setMode] = useState<AiMode>(START_MODE);
  const [usage, setUsage] = useState<AiOrderUsage | null>(null);
  const [maxRounds, setMaxRoundsState] = useState(DEFAULT_MAX_ROUNDS);
  const [view, setView] = useState<ChatView>({ kind: "chat" });
  const memory = useAiMemory();
  // Whether the saved chat is loaded, and the last chat loaded or saved (as text).
  const [loaded, setLoaded] = useState(false);
  const isLoaded = useRef(false);
  const saved = useRef("");
  // The first load on its way.
  const loading = useRef<Promise<unknown>>(Promise.resolve());
  // The last save on its way.
  const saving = useRef<Promise<unknown>>(Promise.resolve());
  const running = useRef<RunningOrder | null>(null);
  // Ends whose order had no ID yet, by its ID.
  const early = useRef(new Map<number, AiOrderEnd>());
  // The listener of the ends lives as long as the backend; it reaches the latest `onChanged`.
  const changed = useRef(onChanged);
  changed.current = onChanged;

  const provider = providers.find((other) => other.id === choice.provider) ?? providers[0];
  const model = choice.model ?? provider?.defaultModel ?? "";

  /** Changes the lines of the chat. */
  function changeLines(change: (before: readonly ChatLine[]) => readonly ChatLine[]) {
    latest.current = change(latest.current);
    setLines(latest.current);
  }

  /**
   * Takes the current conversation of the backend over as the chat. On the first load the lines
   * of a message sent before it came stay after it (#466); otherwise it replaces the chat.
   */
  async function load(isCurrent: () => boolean = () => true, keepSent = false) {
    const result = await backend.aiChat();
    if (!isCurrent() || result.status !== "ok") {
      return;
    }
    const { provider, model, lines } = result.data;
    saved.current = JSON.stringify({ provider: provider ?? null, model: model ?? null, lines });
    changeLines((sent) => (keepSent ? [...lines, ...sent] : lines));
    setChoice({ provider: provider ?? null, model: model ?? null });
    isLoaded.current = true;
    setLoaded(true);
  }

  useEffect(() => {
    let current = true;
    loading.current = load(() => current, true);
    return () => {
      current = false;
    };
  }, [backend]);

  // The setting of the user (#452) lies in the user-local folder of the backend.
  useEffect(() => {
    let current = true;
    void backend.aiMaxRounds().then((rounds) => {
      if (current) {
        setMaxRoundsState(rounds);
      }
    });
    return () => {
      current = false;
    };
  }, [backend]);

  /** Saves the chat with its latest lines, unless it is saved already or not loaded yet. */
  function save() {
    if (!isLoaded.current) {
      return;
    }
    const lines = latest.current;
    const id = provider?.id ?? null;
    const text = JSON.stringify({ provider: id, model: id === null ? null : model, lines });
    if (text === saved.current) {
      return;
    }
    saved.current = text;
    saving.current = backend.saveAiChat({
      ...(id === null ? {} : { provider: id, model }),
      lines: [...lines],
    });
  }

  useEffect(save, [backend, loaded, lines, provider?.id, model]);
  // With the choice as last shown, for an order that waited for the chat to load.
  const latestSave = useRef(save);
  latestSave.current = save;

  function finish(end: AiOrderEnd) {
    running.current = null;
    early.current.clear();
    setWorking(false);
    changeLines((before) => [...before, ...end.lines]);
    setUsage(end.usage ?? null);
    if (end.select !== undefined && end.select.length > 0) {
      targets.current()?.select(end.select, "replace");
    }
    if (end.changed === true) {
      void backend.projectState().then((result) => {
        if (result.status === "ok") {
          changed.current?.(result.data);
        }
      });
    }
  }

  useEffect(
    () =>
      backend.onAiOrderEnded(({ orderId, end }) => {
        const order = running.current;
        if (order?.orderId === orderId) {
          finish(end);
        } else if (order !== null && order.orderId === null) {
          early.current.set(orderId, end);
        }
      }),
    [backend, targets],
  );

  // Closing the project takes the chat away: its running order goes with it.
  useEffect(
    () => () => {
      const order = running.current;
      if (order?.orderId != null) {
        void backend.cancelAiOrder(order.orderId);
      }
      running.current = null;
    },
    [backend],
  );

  function cancel() {
    const order = running.current;
    if (order === null) {
      return;
    }
    if (order.orderId !== null) {
      void backend.cancelAiOrder(order.orderId);
    }
    running.current = null;
    early.current.clear();
    setWorking(false);
    changeLines((before) => [...before, CANCELLED]);
  }

  async function deleteChats(ids: readonly string[]): Promise<boolean> {
    const gone = new Set<string>();
    for (const id of ids) {
      const result = await backend.deleteAiChat(id);
      if (result.status === "ok") {
        gone.add(id);
      }
    }
    setView((now) =>
      now.kind === "history" && now.chats !== null
        ? { kind: "history", chats: now.chats.filter((row) => !gone.has(row.id)) }
        : now,
    );
    // The current conversation may be the one that went: the chat then starts empty.
    if (gone.size > 0 && running.current === null) {
      await load();
    }
    return gone.size === ids.length;
  }

  return {
    lines,
    working,
    providers,
    provider: provider?.id ?? null,
    model,
    mode,
    usage,
    maxRounds,
    setMaxRounds(rounds) {
      if (!Number.isInteger(rounds) || rounds < 1 || rounds > 100) {
        return;
      }
      setMaxRoundsState(rounds);
      void backend.setAiMaxRounds(rounds).then((result) => {
        if (result.status !== "ok") {
          void backend.aiMaxRounds().then(setMaxRoundsState);
        }
      });
    },
    setProvider: (id) => setChoice({ provider: id, model: null }),
    setModel: (name) => setChoice({ provider: provider?.id ?? null, model: name }),
    setMode,
    newChat() {
      cancel();
      void backend.newAiChat();
      changeLines(() => []);
      setChoice({ provider: provider?.id ?? null, model: null });
      setMode(START_MODE);
      setUsage(null);
      setView({ kind: "chat" });
    },
    view,
    openHistory() {
      setView({ kind: "history", chats: null });
      void backend.aiChats().then((result) => {
        setView((now) =>
          now.kind === "history"
            ? { kind: "history", chats: result.status === "ok" ? result.data : [] }
            : now,
        );
      });
    },
    read(id) {
      void (async () => {
        const result = await backend.aiChatById(id);
        if (result.status !== "ok") {
          return;
        }
        const record = result.data;
        const task = record.testRun?.task.id;
        let others: TestChatSummary[] = [];
        if (task !== undefined) {
          // The other results of the same order (#297): the same order in another run.
          const list = await backend.aiChats();
          if (list.status === "ok") {
            others = list.data.filter(
              (row): row is TestChatSummary =>
                row.id !== id &&
                row.testRun?.task.id === task &&
                row.testRun.run !== record.testRun?.run,
            );
          }
        }
        setView({ kind: "reading", record, others });
      })();
    },
    closeView: () => setView({ kind: "chat" }),
    memory,
    openMemory() {
      setView({ kind: "memory" });
      void memory.reload();
    },
    deleteChats,
    send(text, attachments) {
      if (running.current !== null || text.trim() === "") {
        return;
      }
      const order: RunningOrder = { orderId: null };
      running.current = order;
      setWorking(true);
      const attached =
        attachments === undefined
          ? []
          : [...(attachments.files ?? []).map((file) => file.name), ...(attachments.links ?? [])];
      changeLines((before) => [
        ...before,
        {
          kind: "user",
          text: attached.length === 0 ? text : `${text}\n📎 ${attached.join(", ")}`,
          mode,
        },
      ]);
      const request: AiOrder = {
        text,
        mode,
        ...(provider === undefined ? {} : { provider: provider.id }),
        ...(model === "" ? {} : { model }),
        // Left out for the standard: the core then takes its 10 (#452).
        ...(maxRounds === DEFAULT_MAX_ROUNDS ? {} : { maxRounds }),
      };
      void (async () => {
        // The core takes the earlier orders of the conversation from its file (#565): the chat
        // is saved with the line of this order before the order goes out.
        await Promise.allSettled([loading.current]);
        if (running.current !== order) {
          return;
        }
        latestSave.current();
        // Not saved, the order only knows less of the conversation.
        await Promise.allSettled([saving.current]);
        if (running.current !== order) {
          // Cancelled before it went out.
          return;
        }
        const orderId = await (attachments === undefined || attached.length === 0
          ? backend.sendAiOrder(request)
          : backend.sendAiOrder(request, attachments));
        if (running.current !== order) {
          // Cancelled before its ID came.
          void backend.cancelAiOrder(orderId);
          return;
        }
        order.orderId = orderId;
        const end = early.current.get(orderId);
        if (end !== undefined) {
          finish(end);
        }
      })();
    },
    cancel,
    note: (line) => changeLines((before) => [...before, line]),
    async answerDirective(id, remember) {
      if (remember) {
        // The core keeps the text of the question as the conversation is saved; a click right
        // after the question appeared comes before the effect that saves it.
        save();
        await saving.current;
        const result = await backend.rememberAiDirective(id);
        if (result.status === "error") {
          return result.error.message;
        }
        // Before the line says „gemerkt“: it looks up whether the directive holds.
        await memory.reload();
      }
      const state = remember ? "remembered" : "rejected";
      changeLines((before) =>
        before.map((line) =>
          line.kind === "directive" && line.id === id ? { ...line, state } : line,
        ),
      );
      return null;
    },
  };
}
