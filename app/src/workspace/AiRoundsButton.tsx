import { useEffect, useRef, useState } from "react";

import { SymbolButton } from "../layout/SymbolButton";
import type { AiChat } from "./AiChat";
import "./AiRoundsButton.css";

/**
 * *Höchstens Runden* (#452): the symbol beside the field of the chat; its tooltip names the
 * number now set, and it opens a small popup with the field. A whole number from 1 to 100
 * is taken over at once and holds for every following order, saved for the user; anything
 * else (0, 101, empty) is not taken over and the field is marked until it is right or the
 * popup closes, which brings the number set back. Escape closes the popup.
 */
export function AiRoundsButton({ chat }: { chat: AiChat }) {
  const [open, setOpen] = useState(false);
  const [draft, setDraft] = useState(String(chat.maxRounds));
  const field = useRef<HTMLInputElement>(null);
  const number = /^\d+$/.test(draft.trim()) ? Number(draft) : NaN;
  const valid = Number.isInteger(number) && number >= 1 && number <= 100;

  useEffect(() => {
    if (open) {
      field.current?.focus();
      field.current?.select();
    }
  }, [open]);

  function toggle() {
    setDraft(String(chat.maxRounds));
    setOpen((now) => !now);
  }

  return (
    <span className="ai-rounds">
      <SymbolButton
        icon="ai-rounds"
        name="Höchstens Runden"
        title={`Höchstens Runden: ${chat.maxRounds}`}
        size={16}
        className="btn ai-rounds-button"
        pressed={open}
        onClick={toggle}
      />
      {open ? (
        <div
          className="ai-rounds-popup popup"
          role="dialog"
          aria-label="Höchstens Runden"
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.stopPropagation();
              setOpen(false);
            }
          }}
        >
          <label className="ai-rounds-label">
            Höchstens Runden
            <input
              ref={field}
              type="number"
              className="field-input ai-rounds-field"
              min={1}
              max={100}
              step={1}
              value={draft}
              aria-invalid={valid ? undefined : true}
              onChange={(event) => {
                setDraft(event.target.value);
                const rounds = Number(event.target.value);
                if (/^\d+$/.test(event.target.value.trim()) && rounds >= 1 && rounds <= 100) {
                  chat.setMaxRounds(rounds);
                }
              }}
            />
          </label>
          <p className="ai-rounds-note">1 bis 100, gilt für alle folgenden Aufträge.</p>
        </div>
      ) : null}
    </span>
  );
}
