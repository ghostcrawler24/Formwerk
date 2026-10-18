import type { BackendClient } from "./backend/BackendClient";
import { BackendProvider } from "./backend/BackendContext";
import { StartScreen } from "./start/StartScreen";

/** The UI of Formwerk. It reaches the core only through `backend`. */
export function App({ backend }: { backend: BackendClient }) {
  return (
    <BackendProvider backend={backend}>
      <StartScreen />
    </BackendProvider>
  );
}
