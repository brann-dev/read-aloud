import { StrictMode } from "react";
import { createRoot } from "react-dom/client";
import type { Root } from "react-dom/client";

import { App } from "./App";
import { chooseBackend } from "./backend/choose";
import { connect, createQueryClient } from "./backend/live";
import { createAppRouter } from "./router";
import { showAppearance } from "./settings/appearance";
import "./styles/base.css";
import { Broken } from "./ui/Broken";

async function start(root: Root): Promise<void> {
  const backend = await chooseBackend();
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
  root.render(<Broken error={error} onRetry={() => window.location.reload()} />);
});
