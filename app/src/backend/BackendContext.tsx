import { createContext, useContext, type ReactNode } from "react";

import type { BackendClient } from "./BackendClient";

const BackendContext = createContext<BackendClient | null>(null);

/** Makes `backend` the {@link BackendClient} of every component inside. */
export function BackendProvider({
  backend,
  children,
}: {
  backend: BackendClient;
  children: ReactNode;
}) {
  return <BackendContext.Provider value={backend}>{children}</BackendContext.Provider>;
}

/** The {@link BackendClient} of the app, the only way for a component to reach the core. */
export function useBackend(): BackendClient {
  const backend = useContext(BackendContext);
  if (backend === null) {
    throw new Error("useBackend needs a BackendProvider around the component");
  }
  return backend;
}
