import type { BackendClient } from "./BackendClient";
import { commands, events } from "./bindings";

/**
 * {@link BackendClient} of the desktop app: the commands generated from Rust, which call the
 * Rust side through Tauri's IPC, plus the event at the end of an AI order.
 */
export const tauriBackendClient: BackendClient = {
  ...commands,

  onAiOrderEnded(listener) {
    const listening = events.aiOrderEnded.listen((event) => listener(event.payload));
    return () => void listening.then((stop) => stop());
  },
};
