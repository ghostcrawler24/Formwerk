import { invoke } from "@tauri-apps/api/core";

import { receivedState } from "../profile";
import type { CoreClient } from "./BackendClient";
import { commands, events } from "./bindings";
import { meshesFromBytes } from "./MeshBytes";

/**
 * {@link CoreClient} of the desktop app: the commands generated from Rust, which call the
 * Rust side through Tauri's IPC, `meshes`, whose bytes it reads here, plus the event at the end
 * of an AI order. A command that
 * answers with the state of the project leaves an entry of the profile (#491).
 */
export const tauriBackendClient: CoreClient = {
  ...withProfile(commands),

  async meshes(keys) {
    const answer = await invoke<ArrayBuffer | number[]>("meshes", { keys });
    // A list where the webview blocks Tauri's own protocol and the answer comes as text.
    return meshesFromBytes(Array.isArray(answer) ? Uint8Array.from(answer).buffer : answer);
  },

  onAiOrderEnded(listener) {
    const listening = events.aiOrderEnded.listen((event) => listener(event.payload));
    return () => void listening.then((stop) => stop());
  },

  onBackendProgress(listener) {
    const listening = events.backendProgress.listen((event) => listener(event.payload));
    return () => void listening.then((stop) => stop());
  },
};

/** The commands `all`, each measured when its answer holds the state of the project. */
function withProfile<Commands extends object>(all: Commands): Commands {
  type Command = (...input: unknown[]) => Promise<unknown>;
  const measured = Object.entries(all as Record<string, Command>).map(
    ([name, command]): [string, Command] => [
      name,
      async (...input) => {
        const start = performance.now();
        const answer = await command(...input);
        if (holdsProjectState(answer)) {
          receivedState({ command: name, start });
        }
        return answer;
      },
    ],
  );
  return Object.fromEntries(measured) as Commands;
}

/**
 * Whether `answer` is an accepted one with a `ProjectState`, alone or in a `ChangeResult`, or with
 * what is drawn otherwise in it (`DisplayChange`, #666).
 */
function holdsProjectState(answer: unknown): boolean {
  const data = field(answer, "data");
  return Array.isArray(field(data, "scenes")) || Array.isArray(field(field(data, "state"), "scenes"));
}

/** The field `name` of `value`, `undefined` if it has none. */
function field(value: unknown, name: string): unknown {
  return typeof value === "object" && value !== null
    ? (value as Record<string, unknown>)[name]
    : undefined;
}
