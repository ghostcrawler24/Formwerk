import { useEffect, useRef, useState } from "react";

import { useAction, useLayoutContract } from "../layout/contract";
import { useAiChat, type ChatLine } from "./AiChat";

/** The id of the panel „KI“ in the layout contract. */
export const AI_CHAT_PANEL = "ai-chat";

/** Title of the panel „KI“. */
export const AI_CHAT_TITLE = "KI";

/**
 * The panel „KI“ (#217): the chat with the AI in the mode Ask. The lines stand in a list
 * „Verlauf“: what the user wrote on the right, the AI's answers on the left, system lines
 * with ✓ or ✗ (e.g. a component the AI read). The field „Nachricht an die KI“ is several
 * lines high: Enter sends, Shift+Enter breaks the line. While an order runs, the panel says
 * „arbeitet …“ and offers *Abbrechen*; the project stays usable meanwhile.
 *
 * Its switch with the symbol `ai-chat` stands in the topbar (no key) and in the menu
 * „Einstellungen“, which shows the panel.
 */
export function AiChatPanel() {
  const contract = useLayoutContract();
  useAction({
    id: AI_CHAT_PANEL,
    icon: "ai-chat",
    label: AI_CHAT_TITLE,
    title: "KI: Fragen zum Projekt an die KI",
    group: "command",
    menu: "settings",
    panel: AI_CHAT_PANEL,
    run: () => contract.showPanel(AI_CHAT_PANEL),
  });
  const chat = useAiChat();
  const [text, setText] = useState("");

  function send() {
    if (chat.working || text.trim() === "") {
      return;
    }
    chat.send(text);
    setText("");
  }

  return (
    <div className="ai-chat">
      <ChatLines lines={chat.lines} />
      <p className="ai-chat-status" role="status">
        {chat.working ? "arbeitet …" : ""}
      </p>
      {chat.working ? (
        <button type="button" className="btn" onClick={chat.cancel}>
          Abbrechen
        </button>
      ) : null}
      <textarea
        className="field-input ai-chat-input"
        aria-label="Nachricht an die KI"
        placeholder="Frage zum Projekt"
        rows={3}
        value={text}
        onChange={(event) => setText(event.target.value)}
        onKeyDown={(event) => {
          if (event.key === "Enter" && !event.shiftKey && !event.nativeEvent.isComposing) {
            event.preventDefault();
            send();
          }
        }}
      />
      <button
        type="button"
        className="btn"
        disabled={chat.working || text.trim() === ""}
        onClick={send}
      >
        Senden
      </button>
    </div>
  );
}

/** The lines of the chat as the list „Verlauf“, scrolled to the newest. */
function ChatLines({ lines }: { lines: readonly ChatLine[] }) {
  const list = useRef<HTMLOListElement>(null);
  useEffect(() => {
    const element = list.current;
    if (element !== null) {
      element.scrollTop = element.scrollHeight;
    }
  }, [lines]);
  return (
    <ol ref={list} className="ai-chat-lines" aria-label="Verlauf">
      {lines.map((line, index) => (
        <li key={index} className={`ai-chat-line ai-chat-from-${line.kind}`}>
          {line.kind === "system" ? `${line.ok ? "✓" : "✗"} ${line.text}` : line.text}
        </li>
      ))}
    </ol>
  );
}
