import type { QueryClient } from "@tanstack/react-query";
import {
  createHashHistory,
  createRootRouteWithContext,
  createRoute,
  createRouter,
  Navigate,
  Outlet,
  redirect,
} from "@tanstack/react-router";
import type { RouterHistory } from "@tanstack/react-router";

import { stopSpeaking } from "./backend/actions";
import { keys, playbackQuery, setupQuery } from "./backend/live";
import type { Opened } from "./backend/live";
import type { Backend, Setup } from "./backend/types";
import { Paste } from "./paste/Paste";
import { Player } from "./player/Player";
import { Announcer } from "./ui/announcer";
import { Broken } from "./ui/Broken";
import { Welcome } from "./welcome/Welcome";

export type AppContext = { backend: Backend; queryClient: QueryClient };

const rootRoute = createRootRouteWithContext<AppContext>()({
  component: () => (
    <Announcer>
      <Outlet />
    </Announcer>
  ),
});

const startRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/",
  beforeLoad: () => {
    throw redirect({ to: "/paste", replace: true });
  },
});

/** Only for somebody who has not pressed Get started yet. */
const welcomeRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/welcome",
  beforeLoad: async ({ context }) => {
    const { state } = await setupOf(context);
    if (state !== "needed") throw redirect({ to: "/paste", replace: true });
  },
  component: Welcome,
});

const pasteRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/paste",
  beforeLoad: async ({ context }) => {
    const { state } = await setupOf(context);
    if (state === "needed") throw redirect({ to: "/welcome", replace: true });
  },
  component: Paste,
});

const playerRoute = createRoute({
  getParentRoute: () => rootRoute,
  path: "/player",
  beforeLoad: async ({ context }) => {
    await setupOf(context);
    await context.queryClient.ensureQueryData(playbackQuery(context.backend));
    // Nothing is opened yet when the window is loaded again on this page.
    const opened = context.queryClient.getQueryData<Opened | null>(keys.opened) ?? null;
    if (opened === null) throw redirect({ to: "/paste", replace: true });
    return { document: opened.document };
  },
  // Here and not in the link: Escape and the window's own Back lead out of the page too.
  onLeave: ({ context }) => stopSpeaking(context.backend, context.queryClient),
  component: function PlayerPage() {
    const { document } = playerRoute.useRouteContext();
    return <Player document={document} />;
  },
});

function setupOf({ backend, queryClient }: AppContext): Promise<Setup> {
  return queryClient.ensureQueryData(setupQuery(backend));
}

/** The address is kept after a #, so that any server, and Tauri's own protocol, will do. */
export function createAppRouter(context: AppContext, history: RouterHistory = createHashHistory()) {
  const router = createRouter({
    routeTree: rootRoute.addChildren([startRoute, welcomeRoute, pasteRoute, playerRoute]),
    history,
    context,
    defaultErrorComponent: ({ error }) => (
      <Broken error={error} onRetry={() => void router.invalidate()} />
    ),
    defaultNotFoundComponent: () => <Navigate to="/" replace />,
  });
  return router;
}

declare module "@tanstack/react-router" {
  interface Register {
    router: ReturnType<typeof createAppRouter>;
  }
}
