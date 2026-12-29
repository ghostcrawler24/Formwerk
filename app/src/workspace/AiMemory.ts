import { useCallback, useEffect, useRef, useState } from "react";

import type {
  AiDirective,
  AiDirectiveScope,
  AiMemory,
  ErrorMessage,
  Result,
} from "../backend/BackendClient";
import { useBackend } from "../backend/BackendContext";

/** The AI Memory of the open project (#518), as the backend has it. */
export interface AiMemoryStore {
  /** The AI Directives of both scopes; `null` until they are read, and if they cannot be. */
  readonly memory: AiMemory | null;
  /** Why there is no memory to show; `null` with one, and while it is read. */
  readonly failure: string | null;
  /** Reads the memory anew. */
  reload(): Promise<void>;
  /** Changes the text of `directive`. Gives why it was refused, `null` once done. */
  edit(directive: AiDirective, text: string): Promise<string | null>;
  /** Makes `directive` hold `to`. Gives why it was refused, `null` once done. */
  move(directive: AiDirective, to: AiDirectiveScope): Promise<string | null>;
  /** Deletes `directive`. Gives why it was refused, `null` once done. */
  remove(directive: AiDirective): Promise<string | null>;
}

/**
 * The AI Memory of the open project. After every change, refused or not, it is read anew, so it
 * shows what the backend has; of several answers on their way the latest asked for counts.
 */
export function useAiMemory(): AiMemoryStore {
  const backend = useBackend();
  const [read, setRead] = useState<Pick<AiMemoryStore, "memory" | "failure">>({
    memory: null,
    failure: null,
  });
  const newest = useRef(0);

  const reload = useCallback(async () => {
    const call = ++newest.current;
    const result = await backend.aiMemory();
    if (call === newest.current) {
      setRead(
        result.status === "ok"
          ? { memory: result.data, failure: null }
          : { memory: null, failure: result.error.message },
      );
    }
  }, [backend]);

  useEffect(() => {
    void reload();
  }, [reload]);

  async function change(call: Promise<Result<null, ErrorMessage>>): Promise<string | null> {
    const result = await call;
    await reload();
    return result.status === "ok" ? null : result.error.message;
  }

  return {
    ...read,
    reload,
    edit: ({ scope, id }, text) => change(backend.editAiDirective(scope, id, text)),
    move: ({ scope, id }, to) => change(backend.moveAiDirective(scope, id, to)),
    remove: ({ scope, id }) => change(backend.deleteAiDirective(scope, id)),
  };
}

/**
 * Whether a directive with `text` holds no more, as it was deleted or changed. Without the
 * whole memory nobody knows, so the answer is no.
 */
export function isLapsed(memory: AiMemory | null, text: string): boolean {
  if (memory === null || memory.project.failure != null || memory.global.failure != null) {
    return false;
  }
  return ![...memory.project.directives, ...memory.global.directives].some(
    (directive) => directive.text.toLowerCase() === text.toLowerCase(),
  );
}
