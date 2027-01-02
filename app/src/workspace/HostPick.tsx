import { createContext, useContext, useMemo, useRef, useState, type ReactNode } from "react";

import { useBackend } from "../backend/BackendContext";
import { useShortcuts } from "../shortcuts/useShortcuts";
import type { ChangeHandler } from "./Changes";
import { useCancelInputSignal, type InputCancelling } from "./InputCancelling";

/**
 * Choosing the host of „In Block aufnehmen“ (#642): the components to take in wait until a
 * click names the component they sit in from now on. It belongs to the workspace, not to a view,
 * as the click may come in a floor plan, in 3D or in the panel *Bauteile*, also after switching
 * between them. While it is on, those three hand their clicks to {@link HostPick.pick} and
 * select nothing; the views show {@link HostPick.hint}. Escape ends it wherever the user is.
 */
export interface HostPick {
  /** Whether a host is being chosen. */
  readonly on: boolean;
  /** What to do now, for the status bar; `null` while it is off. */
  readonly hint: string | null;
  /** Lets the user choose the host of the components `entityIds`. */
  readonly start: (entityIds: readonly string[]) => void;
  /**
   * Takes the waiting components into the component `hostId`, as one change through
   * `moveIntoBlock`. Accepted, the choice ends; refused by the core, e.g. for a host that sits
   * in one of them, its message is shown and the choice goes on with another click. `null`, a
   * click beside every component, does nothing.
   */
  readonly pick: (hostId: string | null) => void;
  /** Ends the choice without a change. Whether it was on. */
  readonly cancel: () => boolean;
}

/** Without a {@link HostPickProvider}: never on. */
const NO_HOST_PICK: HostPick = {
  on: false,
  hint: null,
  start: () => {},
  pick: () => {},
  cancel: () => false,
};

const HostPickContext = createContext<HostPick>(NO_HOST_PICK);

/** The {@link HostPick} of the workspace. */
export function useHostPick(): HostPick {
  return useContext(HostPickContext);
}

/** The components that wait for their host, begun at a signal of the {@link InputCancelling}. */
interface Waiting {
  readonly entityIds: readonly string[];
  readonly signal: number;
}

/**
 * Gives the components inside the one {@link HostPick}. The answer of the backend goes to
 * `handleChange`. Each signal of `inputCancelling` (Rückgängig and Wiederholen) ends the choice,
 * as the components may be gone in the other state; it renders nothing inside anew (#627).
 */
export function HostPickProvider({
  handleChange,
  inputCancelling,
  children,
}: {
  handleChange: ChangeHandler;
  inputCancelling: InputCancelling;
  children: ReactNode;
}) {
  const backend = useBackend();
  const cancelInputSignal = useCancelInputSignal(inputCancelling);
  const [begun, setBegun] = useState<Waiting | null>(null);
  const waiting = begun?.signal === cancelInputSignal ? begun : null;
  // The choice whose change the backend works on, so that a double click sends it once.
  const sending = useRef<Waiting | null>(null);

  // While it is off the value stays the same after each signal, which so renders no panel (#628).
  const value = useMemo((): HostPick => {
    const start = (entityIds: readonly string[]) =>
      setBegun({ entityIds, signal: inputCancelling.signal() });
    if (waiting === null) {
      return {
        ...NO_HOST_PICK,
        start,
        // For a menu that was open before the choice began and so still holds this one.
        cancel: () => {
          setBegun(null);
          return false;
        },
      };
    }
    const count = waiting.entityIds.length;
    return {
      on: true,
      hint:
        `Host für ${count === 1 ? "1 Bauteil" : `${count} Bauteile`} anklicken: Grundriss, ` +
        "3D oder Liste „Bauteile“. Escape bricht ab.",
      start,
      pick: (hostId) => {
        if (hostId === null || sending.current === waiting) {
          return;
        }
        sending.current = waiting;
        void backend
          .moveIntoBlock({ entityIds: [...waiting.entityIds], hostRef: hostId })
          .then((result) => {
            if (handleChange(result) === "accepted") {
              // Not a choice begun meanwhile.
              setBegun((current) => (current === waiting ? null : current));
            }
          })
          .finally(() => {
            if (sending.current === waiting) {
              sending.current = null;
            }
          });
      },
      cancel: () => {
        setBegun(null);
        return true;
      },
    };
  }, [backend, handleChange, waiting, inputCancelling]);

  // Before the keys of the view, which go on with the next Escape.
  useShortcuts(value.on ? { Escape: value.cancel } : {}, { overriding: true });

  return <HostPickContext.Provider value={value}>{children}</HostPickContext.Provider>;
}
