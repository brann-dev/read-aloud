import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import type { Root } from "react-dom/client";

import { App } from "./App";
import { chooseBackend, isOnPhone } from "./backend/choose";
import { connect, createQueryClient } from "./backend/live";
import { Connecting, NotLetIn } from "./phone/NotLetIn";
import { NotLetInError } from "./phone/pairing";
import { createAppRouter } from "./router";
import { showAppearance } from "./settings/appearance";
import "./styles/base.css";
import { Broken } from "./ui/Broken";
import { speakOn } from "./words";

const reload = (): void => window.location.reload();

async function start(root: Root): Promise<void> {
  if (isOnPhone()) {
    speakOn("phone");
    root.render(<Connecting />);
  }
  const backend = await chooseBackend(() => root.render(<NotLetIn why="unknown" onRetry={reload} />));
  const queryClient = createQueryClient();
  connect(backend, queryClient);
  const router = createAppRouter({ backend, queryClient });
  root.render(
    <StrictMode>
      <App backend={backend} queryClient={queryClient} router={router} />
    </StrictMode>,
  );
}

showAppearance();
const holder = document.getElementById("root");
if (holder === null) throw new Error("index.html has no #root to put the app in");
const root = createRoot(holder);
start(root).catch((error: unknown) => {
  root.render(
    error instanceof NotLetInError ? (
      <NotLetIn why={error.why} onRetry={reload} />
    ) : (
      <Broken error={error} onRetry={reload} />
    ),
  );
});
