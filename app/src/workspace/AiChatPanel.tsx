import { memo, useEffect, useRef, useState } from "react";

import type {
  AiChatSummary,
  AiMemory,
  AiMode,
  AiSetEntry,
  ProjectState,
} from "../backend/BackendClient";
import { useBackendActivity, useLockReason } from "../backend/BackendContext";
import { useAction, useLayoutContract } from "../layout/contract";
import { SymbolButton } from "../layout/SymbolButton";
import { useAnswerEffect } from "../project/ProjectContext";
import { ACCOUNTS_DIALOG, AccountKeyField } from "./AccountsDialog";
import { maskedKey, useAiAccounts } from "./AiAccounts";
import { AiAttachmentBar } from "./AiAttachmentBar";
import { useAiAttachments } from "./AiAttachments";
import { chatDate, useAiChat, type AiChat, type ChatLine } from "./AiChat";
import {
  OtherRuns,
  ReadingTestRun,
  TestRunList,
  testChats,
  userChats,
  type Asking,
} from "./AiTestRuns";
import { AiDirectiveQuestion } from "./AiDirective";
import { isLapsed } from "./AiMemory";
import { AiMemoryList } from "./AiMemoryList";
import { modelNote } from "./AiModels";
import { lapsedLines, useAiOpenSet } from "./AiOpenSet";
import { AiPatchDetails } from "./AiPatchFields";
import { AiRoundsButton } from "./AiRoundsButton";
import { AiProposals, EntryChanges, shownIds } from "./AiProposals";
import { formatCost, formatTokens } from "./AiUsage";
import {
  isKnownReference,
  parseReferences,
  shownReference,
  useReferenceIndex,
  type ReferenceIndex,
} from "./AiReferences";
import { DeleteConfirm } from "./DeleteConfirm";
import { shownId } from "./IdAliases";
import {
  ReferenceSuggestions,
  ReferenceText,
  UNKNOWN_REFERENCE,
  referenceClass,
  uniqueReferences,
  useReferenceField,
} from "./References";
import {
  useCurrentSelectionTarget,
  type SelectionTarget,
  type SelectionTargets,
} from "./SelectionTarget";
import "./AiChatPanel.css";

/** The id of the panel „KI“ in the layout contract. */
export const AI_CHAT_PANEL = "ai-chat";

/** Title of the panel „KI“. */
export const AI_CHAT_TITLE = "KI";

/**
 * The panel „KI“ (#217): the chat with the AI in the mode Ask; what the AI selects (#229)
 * becomes the selection of the view shown, through `targets`. The lines stand in a list
 * „Verlauf“: what the user wrote on the right, the AI's answers on the left, system lines
 * with ✓ or ✗ (e.g. a component the AI read). The field „Nachricht an die KI“ is several
 * lines high: Enter sends, Shift+Enter breaks the line. While an order runs, the panel says
 * „arbeitet …“ and offers *Abbrechen*; the project stays usable meanwhile.
 *
 * In its head, „Verbindung“ shows the state of the API keys and unfolds a field for each
 * (#218); a line about a missing or refused key leads to *Einstellungen › Konten*. A local
 * OpenAI-compatible server (#219) chosen in the head is marked as experimental there.
 *
 * References (#228): `#storey-ground`, `#wall-001` and `#wall-001.height` in the text name
 * Storeys, components and their parameters. `@` and a search text open the list
 * „Vorschläge für Referenzen“ over all three; the arrow keys move, Enter or Tab and a click
 * put `#id` or `#id.parameter` in place of the `@…`, Escape closes it. *Auswahl übernehmen*
 * puts the IDs selected in the view shown (read from `targets`) at the cursor. The
 * references of the text stand as chips under the field, those the project does not know in
 * red; in the lines of the chat they are buttons that select the component in the view
 * shown, unknown ones red and without effect. The text goes to the AI as written.
 *
 * Its switch with the symbol `ai-chat` stands in the topbar (no key) and in the menu
 * „Einstellungen“, which shows the panel.
 *
 * After an order in Full Access (#222) the list „Änderungen der KI“ sums up its AI Change
 * Set: per entry ✓ and the components it created, changed or deleted, with its warnings
 * (⚠), or ✗ „blockiert“ with the kernel's message. The project state such an order leaves
 * goes to `onChanged`.
 *
 * After an order in Approval (#223) the open AI Change Set stands under the lines (see
 * {@link AiProposals}), read anew after every order and, while there is one, after every change;
 * while it is open, a note under the field says that a new order or closing the project discards
 * it. When a change of the user makes entries invalid, or ends the set so, a line of the chat
 * says it (see {@link lapsedLines}); a decision of the user and an order end it without a word.
 *
 * Whether to remember an AI Directive (#517) the AI asks in a line of the chat, in Full Access
 * as well (see {@link AiDirectiveQuestion}). *Vorgaben* in the head shows those kept, to change
 * and delete them (#518, see {@link AiMemoryList}).
 */
export const AiChatPanel = memo(function AiChatPanel({
  targets,
  onChanged,
}: {
  targets: SelectionTargets;
  onChanged?: (state: ProjectState) => void;
}) {
  const contract = useLayoutContract();
  const activity = useBackendActivity();
  // Why no order goes out now, while a long action runs.
  const locked = useLockReason();
  useAction({
    id: AI_CHAT_PANEL,
    icon: "ai-chat",
    label: AI_CHAT_TITLE,
    title: "KI: Fragen zum Projekt an die KI",
    group: "command",
    menu: "settings",
    run: () => contract.showPanel(AI_CHAT_PANEL),
  });
  const chat = useAiChat(targets, onChanged);
  const attachments = useAiAttachments();
  const index = useReferenceIndex();
  // The account of the provider chosen: a local server (#219) is marked as experimental.
  const accounts = useAiAccounts();
  const chosen = accounts.accounts?.find((account) => account.provider === chat.provider);
  const target = useCurrentSelectionTarget(targets);
  const { openSet, touchedBy, reload: reloadOpenSet } = useAiOpenSet();
  useAnswerEffect(touchedBy, () => {
    if (!chat.working) {
      reloadOpenSet();
    }
  }, [chat.working, reloadOpenSet]);
  // The open set last seen, and whether the next one comes from a decision or an order (no
  // word about lapsing then).
  const seen = useRef<{ openSet: typeof openSet; quiet: boolean }>({ openSet, quiet: true });
  useEffect(() => {
    const before = seen.current;
    seen.current = { openSet, quiet: false };
    if (!before.quiet && before.openSet !== null) {
      lapsedLines(before.openSet, openSet).forEach(chat.note);
    }
    // `chat.note` is a new function with every render; only a new set counts.
  }, [openSet]);
  const quiet = () => {
    seen.current.quiet = true;
  };
  const [text, setText] = useState("");
  const list = useReferenceField(index, text, setText);
  const { at, change, insert } = list;

  function takeSelection() {
    const ids = [...(target?.ids ?? [])].sort();
    if (ids.length > 0) {
      const spaced = at > 0 && !/\s/.test(text[at - 1]);
      insert(at, `${spaced ? " " : ""}${ids.map((id) => `#${shownId(index.aliases, id).shown}`).join(" ")} `);
    }
  }

  function send() {
    if (chat.working || text.trim() === "") {
      return;
    }
    // The answer to an order is only its number, so the chat asks itself (#502).
    const refusal = activity.refusal();
    if (refusal !== null) {
      chat.note({ kind: "system", ok: false, text: refusal });
      return;
    }
    quiet();
    chat.send(text, attachments.any ? attachments.toOrder() : undefined);
    attachments.clear();
    change("", 0);
  }

  const references = uniqueReferences(parseReferences(text));

  // The AI Directives (#518), or the earlier conversations (#282): the list, or one to read,
  // without a field to write in.
  if (chat.view.kind !== "chat") {
    return (
      <div className="ai-chat">
        <AiChatHead chat={chat} />
        {chat.view.kind === "memory" ? (
          <AiMemoryList store={chat.memory} onBack={chat.closeView} />
        ) : chat.view.kind === "history" ? (
          <ChatHistory
            chats={chat.view.chats}
            onRead={chat.read}
            onDelete={chat.deleteChats}
            onBack={chat.closeView}
          />
        ) : (
          <>
            <div className="ai-chat-reading">
              <button type="button" className="btn" onClick={chat.closeView}>
                Zurück zum Chat
              </button>
              <span className="ai-chat-reading-title">
                {`Gespräch vom ${chatDate(chat.view.record.started)}`}
              </span>
            </div>
            {chat.view.record.testRun == null ? null : (
              <ReadingTestRun test={chat.view.record.testRun} />
            )}
            <ChatLines
              key={chat.view.record.id}
              lines={chat.view.record.lines}
              memory={chat.memory.memory}
              index={index}
              target={target}
              onOpenAccounts={() => contract.openDialog(ACCOUNTS_DIALOG)}
            />
            {chat.view.others.length === 0 ? null : (
              <OtherRuns rows={chat.view.others} onRead={chat.read} />
            )}
          </>
        )}
      </div>
    );
  }

  return (
    <div className="ai-chat">
      <AiChatHead chat={chat} />
      <AiConnection />
      {chosen?.server == null ? null : (
        <p className="ai-chat-experimental" role="note">
          {`${chosen.name}: experimentell. Lokale Modelle rufen Werkzeuge nicht immer zuverlässig auf.`}
        </p>
      )}
      <ChatLines
        lines={chat.lines}
        memory={chat.memory.memory}
        index={index}
        target={target}
        onOpenAccounts={() => contract.openDialog(ACCOUNTS_DIALOG)}
        onAnswerDirective={chat.answerDirective}
      />
      {openSet !== null ? (
        <AiProposals
          openSet={openSet}
          target={target}
          onChanged={onChanged}
          onDecided={() => {
            quiet();
            reloadOpenSet();
          }}
          onNotice={(text) => chat.note({ kind: "system", ok: false, text })}
        />
      ) : null}
      <p className="ai-chat-status" role="status">
        {chat.working ? "arbeitet …" : ""}
      </p>
      {chat.working ? (
        <button type="button" className="btn" onClick={chat.cancel}>
          Abbrechen
        </button>
      ) : null}
      <ReferenceSuggestions id="ai-chat-suggestions" list={list} />
      <textarea
        ref={list.field}
        className="field-input ai-chat-input"
        aria-label="Nachricht an die KI"
        {...list.aria("ai-chat-suggestions")}
        placeholder="Frage zum Projekt, @ für Referenzen"
        rows={3}
        value={text}
        onChange={(event) =>
          change(event.target.value, event.target.selectionStart ?? event.target.value.length)
        }
        onSelect={(event) => list.onSelect(event.currentTarget.selectionStart)}
        onKeyDown={(event) => {
          if (event.nativeEvent.isComposing || list.onKeyDown(event)) {
            return;
          }
          if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            send();
          }
        }}
      />
      <AiAttachmentBar list={attachments} />
      {openSet !== null ? (
        <p className="ai-chat-hint">
          Ein neuer Auftrag oder „Projekt schließen“ verwirft die offenen Vorschläge.
        </p>
      ) : null}
      {references.length > 0 ? (
        <ul className="ai-chat-chips" aria-label="Referenzen im Auftrag">
          {references.map((reference) => {
            // The current ID, with „früher …“ in the tooltip (#461).
            const known = isKnownReference(reference, index);
            const shown = shownReference(reference, index);
            return (
              <li
                key={reference.text}
                className={referenceClass(reference, index)}
                title={known ? (shown.tooltip ?? undefined) : UNKNOWN_REFERENCE}
              >
                {known ? shown.text : reference.text}
              </li>
            );
          })}
        </ul>
      ) : null}
      <div className="ai-chat-actions">
        <button
          type="button"
          className="btn"
          disabled={target === null || target.ids.size === 0}
          title="Die IDs der Auswahl der aktiven View in den Auftrag einfügen"
          onClick={takeSelection}
        >
          Auswahl übernehmen
        </button>
        <AiRoundsButton chat={chat} />
        <button
          type="button"
          className="btn"
          disabled={chat.working || locked !== null || text.trim() === ""}
          title={locked ?? undefined}
          onClick={send}
        >
          Senden
        </button>
      </div>
      {chat.usage === null ? null : (
        <p className="ai-chat-usage" role="note" aria-label="Verbrauch des letzten Auftrags">
          Letzter Auftrag: {formatTokens(chat.usage.input)} Tokens ein ·{" "}
          {formatTokens(chat.usage.output)} aus · {formatCost(chat.usage.cost)}
        </p>
      )}
    </div>
  );
});

/** The AI Interaction Modes the head offers, with the names the user knows. */
const MODES: readonly { value: AiMode; label: string }[] = [
  { value: "ask", label: "Ask" },
  { value: "approval", label: "Approval" },
  { value: "fullAccess", label: "Full Access" },
];

/**
 * The head of the chat (#220): the provider, the model and the mode, independent of each
 * other. The model is a field with the models of the provider's adapter to pick from; any
 * other name can be typed, and the note beside it says what the model reads (pictures,
 * PDFs) or that the name is the user's own. Provider and model are left out while there is
 * no provider to choose. The mode „Full Access“ is red, as the AI then changes the project
 * without asking. *Neuer Chat* empties the chat and starts with the standard model in the
 * Approval Mode. *Verlauf* (#282) shows the list of the earlier conversations instead of the
 * chat, *Vorgaben* (#518) what the AI remembers; provider, model and mode are then left out.
 */
function AiChatHead({ chat }: { chat: AiChat }) {
  const provider = chat.providers.find((other) => other.id === chat.provider);
  const writing = chat.view.kind === "chat";
  return (
    <div className="ai-chat-head">
      {writing && chat.providers.length > 0 ? (
        <>
          <select
            className="field-input ai-chat-provider"
            aria-label="Anbieter"
            value={chat.provider ?? ""}
            onChange={(event) => chat.setProvider(event.target.value)}
          >
            {chat.providers.map((other) => (
              <option key={other.id} value={other.id}>
                {other.name}
              </option>
            ))}
          </select>
          <input
            className="field-input ai-chat-model"
            aria-label="Modell"
            list="ai-chat-models"
            autoComplete="off"
            spellCheck={false}
            placeholder="Standardmodell des Anbieters"
            title={
              provider === undefined || provider.modelsAsOf === ""
                ? undefined
                : `Modellliste vom ${provider.modelsAsOf}; ein anderer Name kann eingetragen werden`
            }
            value={chat.model}
            onChange={(event) => chat.setModel(event.target.value)}
          />
          <datalist id="ai-chat-models">
            {provider?.models.map((model) => (
              <option key={model.id} value={model.id} label={model.name} />
            ))}
          </datalist>
          <span className="ai-chat-model-note">{modelNote(provider, chat.model)}</span>
        </>
      ) : null}
      {writing ? (
        <select
          className={`field-input ai-chat-mode${chat.mode === "fullAccess" ? " ai-chat-mode-full-access" : ""}`}
          aria-label="Modus"
          value={chat.mode}
          onChange={(event) => chat.setMode(event.target.value as AiMode)}
        >
          {MODES.map((mode) => (
            <option key={mode.value} value={mode.value}>
              {mode.label}
            </option>
          ))}
        </select>
      ) : null}
      <SymbolButton
        icon="history"
        name="Verlauf"
        size={16}
        className="btn ai-chat-history"
        pressed={chat.view.kind === "history" || chat.view.kind === "reading"}
        onClick={chat.openHistory}
      />
      <SymbolButton
        icon="ai-directives"
        name="Vorgaben"
        size={16}
        className="btn ai-chat-history"
        pressed={chat.view.kind === "memory"}
        onClick={chat.openMemory}
      />
      <button type="button" className="btn ai-chat-new" onClick={chat.newChat}>
        Neuer Chat
      </button>
    </div>
  );
}

/**
 * The list „Frühere Gespräche“ (#282), the newest first: an entry opens the conversation to
 * read, and the bin beside it asks before it deletes. `chats` is `null` while the list loads.
 */
function ChatHistory({
  chats,
  onRead,
  onDelete,
  onBack,
}: {
  chats: readonly AiChatSummary[] | null;
  onRead: (id: string) => void;
  onDelete: (ids: readonly string[]) => Promise<boolean>;
  onBack: () => void;
}) {
  // What waits for the answer of the user before it is deleted.
  const [asking, setAsking] = useState<Asking>(null);
  // Which of the two lists shows (#297), if the project has test runs; left out: the one of
  // the user, or, with none of those, the runs.
  const [picked, setPicked] = useState<"chats" | "runs" | null>(null);
  const tests = chats === null ? [] : testChats(chats);
  const own = chats === null ? [] : userChats(chats);
  const filter = tests.length === 0 ? "chats" : (picked ?? (own.length === 0 ? "runs" : "chats"));
  return (
    <div className="ai-chat-history-view">
      <div className="ai-chat-reading">
        <button type="button" className="btn" onClick={onBack}>
          Zurück zum Chat
        </button>
      </div>
      {tests.length === 0 ? null : (
        <div role="group" aria-label="Filter" className="ai-chat-history-filter">
          {(
            [
              ["chats", "Gespräche", "ai-chat"],
              ["runs", "Testläufe", "validation"],
            ] as const
          ).map(([key, name, icon]) => (
            <SymbolButton
              key={key}
              icon={icon}
              name={name}
              size={16}
              className="btn ai-chat-history"
              pressed={filter === key}
              onClick={() => setPicked(key)}
            />
          ))}
        </div>
      )}
      {chats === null ? null : filter === "runs" ? (
        <TestRunList
          rows={tests}
          asking={asking}
          onAsk={setAsking}
          onRead={onRead}
          onDelete={onDelete}
        />
      ) : own.length === 0 ? (
        <p className="ai-chat-history-empty" role="note">
          Noch keine früheren Gespräche.
        </p>
      ) : (
        <ul className="ai-chat-history-list" aria-label="Frühere Gespräche">
          {own.map((row) => {
            const date = chatDate(row.started);
            return (
              <li key={row.id} className="ai-chat-history-item">
                {asking?.kind === "chat" && asking.id === row.id ? (
                  <DeleteConfirm
                    question={`Gespräch vom ${date} löschen?`}
                    onClose={() => setAsking(null)}
                    onDelete={() => void onDelete([row.id])}
                  />
                ) : (
                  <>
                    <button
                      type="button"
                      className="btn ai-chat-history-open"
                      aria-label={`Gespräch vom ${date} lesen`}
                      onClick={() => onRead(row.id)}
                    >
                      <span className="ai-chat-history-date">{date}</span>
                      <span className="ai-chat-history-meta">
                        {[row.provider, row.model].filter(Boolean).join(" · ")}
                        {` · ${row.lines} ${row.lines === 1 ? "Zeile" : "Zeilen"}`}
                      </span>
                      {row.firstUser === undefined ? null : (
                        <span className="ai-chat-history-first">{row.firstUser}</span>
                      )}
                    </button>
                    <SymbolButton
                      icon="delete"
                      name={`Gespräch vom ${date} löschen`}
                      size={16}
                      className="btn ai-chat-history-delete"
                      onClick={() => setAsking({ kind: "chat", id: row.id })}
                    />
                  </>
                )}
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}

/**
 * The lines of the chat as the list „Verlauf“, scrolled to the newest. A line about the API
 * key (`account`, #218) offers „Einstellungen › Konten“, which calls `onOpenAccounts`. The
 * questions about AI Directives (#517) go to `onAnswerDirective`; left out, they are only read.
 * `memory` tells which of them still hold.
 */
function ChatLines({
  lines,
  memory,
  index,
  target,
  onOpenAccounts,
  onAnswerDirective,
}: {
  lines: readonly ChatLine[];
  memory: AiMemory | null;
  index: ReferenceIndex;
  target: SelectionTarget | null;
  onOpenAccounts: () => void;
  onAnswerDirective?: AiChat["answerDirective"];
}) {
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    const element = list.current;
    if (element !== null) {
      element.scrollTop = element.scrollHeight;
    }
    // Only a new line scrolls, not the answer to a question further up.
  }, [lines.length]);
  return (
    <ol ref={list} className="ai-chat-lines" aria-label="Verlauf">
      {lines.map((line, position) => (
        <li key={position} className={`ai-chat-line ai-chat-from-${line.kind}`}>
          {line.kind === "changeSet" ? (
            <ChangeSetSummary entries={line.entries} target={target} />
          ) : null}
          {line.kind === "directive" ? (
            <AiDirectiveQuestion
              key={line.id}
              line={line}
              lapsed={isLapsed(memory, line.text)}
              onAnswer={onAnswerDirective}
            />
          ) : null}
          {line.kind === "system" ? `${line.ok ? "✓" : "✗"} ${line.text}` : null}
          {line.kind === "account" ? (
            <>
              {`✗ ${line.text}`}{" "}
              <button type="button" className="btn ai-chat-accounts" onClick={onOpenAccounts}>
                Einstellungen › Konten
              </button>
            </>
          ) : null}
          {line.kind === "user" || line.kind === "ai" ? (
            <ReferenceText text={line.text} index={index} target={target} />
          ) : null}
        </li>
      ))}
    </ol>
  );
}

/**
 * The summary of an AI Change Set (#222): the list „Änderungen der KI“, an item per entry; a
 * click on one selects its components and moves the view to them (#522).
 */
function ChangeSetSummary({
  entries,
  target,
}: {
  entries: readonly AiSetEntry[];
  target: SelectionTarget | null;
}) {
  return (
    <ul className="ai-change-set" aria-label="Änderungen der KI">
      {entries.map((entry, index) => (
        <li key={index} className={`ai-change-entry ai-change-${entry.status}`}>
          <button
            type="button"
            className="ai-proposal-show"
            title="Im Modell auswählen"
            onClick={() => target?.show(shownIds(entry))}
          >
            <span className="ai-change-title">
              {entry.status === "accepted" ? `✓ ${entry.title}` : `✗ ${entry.title}: blockiert`}
            </span>
            <EntryChanges entry={entry} />
            {entry.warnings.map((warning, at) => (
              <span key={at} className="ai-change-detail ai-change-warning">
                {`⚠ ${warning}`}
              </span>
            ))}
            {entry.message != null ? (
              <span className="ai-change-detail ai-change-message">{entry.message}</span>
            ) : null}
          </button>
          {entry.patch != null ? (
            <AiPatchDetails patch={entry.patch} label={`Felder von „${entry.title}“`} />
          ) : null}
        </li>
      ))}
    </ul>
  );
}

/**
 * The connection in the head of the chat (#218), unfolded with „Verbindung“: per provider
 * that takes a key a dot (set or not) and the state of its key, masked; unfolded, a field
 * per provider to set the key at once. Without such a provider it shows nothing.
 */
function AiConnection() {
  const accounts = useAiAccounts();
  const [open, setOpen] = useState(false);
  const [refusal, setRefusal] = useState<string | null>(null);
  const shown = accounts.accounts ?? [];
  if (shown.length === 0) {
    return null;
  }
  return (
    <div className="ai-chat-connection">
      <button
        type="button"
        className="ai-chat-connection-toggle"
        aria-expanded={open}
        onClick={() => setOpen((before) => !before)}
      >
        <span className="ai-chat-connection-label">Verbindung</span>
        {shown.map((account) => (
          <span key={account.provider} className="ai-chat-connection-state">
            <span
              className={`ai-chat-dot ${account.keySet ? "ai-chat-dot-set" : "ai-chat-dot-unset"}`}
              aria-hidden="true"
            />
            {account.keySet
              ? `${account.name}: API-Key ${maskedKey(account)}`
              : `${account.name}: kein API-Key`}
          </span>
        ))}
      </button>
      {open ? (
        <div className="ai-chat-connection-keys">
          {shown.map((account) => (
            <AccountKeyField
              key={account.provider}
              account={account}
              accounts={accounts}
              onRefusal={setRefusal}
            />
          ))}
          {refusal === null ? null : (
            <p className="dialog-refusal" role="alert">
              {refusal}
            </p>
          )}
        </div>
      ) : null}
    </div>
  );
}
