import { useEffect, useRef, useState } from "react";

import type { AiChatLine, AiOrderEnd, ProjectState } from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";
import type { SelectionTargets } from "./SelectionTarget";

/** A line of the chat: what the user wrote, or a line an order added. */
export type ChatLine = { readonly kind: "user"; readonly text: string } | AiChatLine;

/** The chat of the panel „KI“: its lines and whether an order is running. */
export interface AiChat {
  /** The lines, the oldest first. */
  readonly lines: readonly ChatLine[];
  /** Whether an order is running. */
  readonly working: boolean;
  /** Sends `text` as an order in the mode Ask; nothing while an order is running. */
  send(text: string): void;
  /** Cancels the running order: the chat says „Abgebrochen“ at once and drops its end. */
  cancel(): void;
}

/** The running order: its ID once `sendAiOrder` gave it. */
interface RunningOrder {
  orderId: number | null;
}

/** The line the chat shows for a cancelled order, as the core words it. */
const CANCELLED: ChatLine = { kind: "system", ok: false, text: "Abgebrochen" };

/**
 * The chat with the AI (#217) for the session: an order goes out with `sendAiOrder`, and
 * its end comes as the event `aiOrderEnded` and adds its lines. One order runs at a time;
 * an end that comes before the ID of its order waits for it, the end of a cancelled order
 * is dropped. The components an order selected (#229) become the selection of the view shown
 * in `targets`, instead of the one it has. An order that changed the project (Full Access,
 * #222) changed it in the background: the chat then reads its state anew and hands it to
 * `onChanged`.
 */
export function useAiChat(
  targets: SelectionTargets,
  onChanged?: (state: ProjectState) => void,
): AiChat {
  const backend = useBackend();
  const [lines, setLines] = useState<readonly ChatLine[]>([]);
  const [working, setWorking] = useState(false);
  const running = useRef<RunningOrder | null>(null);
  // Ends whose order had no ID yet, by its ID.
  const early = useRef(new Map<number, AiOrderEnd>());
  // The listener of the ends lives as long as the backend; it reaches the latest `onChanged`.
  const changed = useRef(onChanged);
  changed.current = onChanged;

  function finish(end: AiOrderEnd) {
    running.current = null;
    early.current.clear();
    setWorking(false);
    setLines((before) => [...before, ...end.lines]);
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

  return {
    lines,
    working,
    send(text) {
      if (running.current !== null || text.trim() === "") {
        return;
      }
      const order: RunningOrder = { orderId: null };
      running.current = order;
      setWorking(true);
      setLines((before) => [...before, { kind: "user", text }]);
      void backend.sendAiOrder({ text, mode: "ask" }).then((orderId) => {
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
      });
    },
    cancel() {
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
      setLines((before) => [...before, CANCELLED]);
    },
  };
}
