import { createContext, useContext } from "react";

import type { Backend } from "./types";

const BackendContext = createContext<Backend | null>(null);

export const BackendProvider = BackendContext.Provider;

export function useBackend(): Backend {
  const backend = useContext(BackendContext);
  if (backend === null) throw new Error("useBackend was called outside a BackendProvider");
  return backend;
}
