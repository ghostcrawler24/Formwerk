import { useEffect, useRef, useState } from "react";

import type { AiChatLine } from "../backend/BackendClient";
import "./AiDirective.css";

/** The line of the chat with the question about an AI Directive. */
export type DirectiveLine = Extract<AiChatLine, { kind: "directive" }>;

/** What the line says once the user decided, and in a conversation that is only read. */
const OUTCOME: Record<DirectiveLine["state"], string> = {
  open: "Vorgabe nicht entschieden",
  remembered: "✓ Vorgabe gemerkt",
  rejected: "✗ Vorgabe verworfen",
};

/** What the line says of a directive that was remembered and holds no more (#518). */
const LAPSED = "Vorgabe gemerkt, gilt so nicht mehr";

/**
 * The question of the AI whether to remember an AI Directive (#517), a line of the chat: the
 * whole text that would be kept, with *Merken* and *Verwerfen*. `onAnswer` gives the decision
 * on and answers with why it could not be kept, which shows under the question, still open;
 * left out (an earlier conversation), there is nothing to decide. Once decided, the line says
 * what became of it and takes the focus the buttons had. `lapsed` says that the directive,
 * once remembered, was deleted or changed since.
 */
export function AiDirectiveQuestion({
  line,
  lapsed = false,
  onAnswer,
}: {
  line: DirectiveLine;
  lapsed?: boolean;
  onAnswer?: (id: string, remember: boolean) => Promise<string | null>;
}) {
  const [refusal, setRefusal] = useState<string | null>(null);
  const outcome = useRef<HTMLSpanElement>(null);
  const answered = useRef(false);
  useEffect(() => {
    if (line.state !== "open" && answered.current) {
      answered.current = false;
      outcome.current?.focus();
    }
  }, [line.state]);

  function answer(remember: boolean) {
    if (onAnswer === undefined || answered.current) {
      return;
    }
    answered.current = true;
    setRefusal(null);
    void onAnswer(line.id, remember).then((reason) => {
      if (reason !== null) {
        answered.current = false;
        setRefusal(reason);
      }
    });
  }

  const asking = line.state === "open" && onAnswer !== undefined;
  const decided = line.state === "remembered" && lapsed ? LAPSED : OUTCOME[line.state];
  return (
    <div
      className="ai-directive"
      role="group"
      aria-label={asking ? "Vorgabe merken?" : decided}
    >
      <span ref={outcome} className="ai-directive-title" tabIndex={asking ? undefined : -1}>
        {asking ? "Vorgabe für dieses Projekt merken?" : decided}
      </span>
      <span className="ai-directive-text">{`„${line.text}“`}</span>
      {asking ? (
        <span className="ai-directive-actions">
          <button
            type="button"
            className="btn"
            title="Gilt in diesem Projekt ab dem nächsten Auftrag"
            onClick={() => answer(true)}
          >
            Merken
          </button>
          <button type="button" className="btn" onClick={() => answer(false)}>
            Verwerfen
          </button>
        </span>
      ) : null}
      {refusal === null ? null : (
        <span className="ai-directive-refusal" role="alert">
          {refusal}
        </span>
      )}
    </div>
  );
}
