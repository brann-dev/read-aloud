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

import { openIfSilent } from "./backend/actions";
import { useBackend } from "./backend/context";
import {
  libraryQuery,
  ownWordsQuery,
  phonesQuery,
  playbackQuery,
  qualityQuery,
  readingQuery,
  savingsQuery,
  setupQuery,
  sleepTimerQuery,
  updatesQuery,
} from "./backend/live";
import { speedQuery } from "./backend/speed";
import type { Backend } from "./backend/types";
import { Desk } from "./desk/Desk";
import { LibraryPage } from "./desk/LibraryPage";
import { startingDocument } from "./desk/start";
import { PickVoice } from "./first-run/PickVoice";
import { Welcome } from "./first-run/Welcome";
import { ListenOnPhone } from "./phones/ListenOnPhone";
import { Licences } from "./settings/Licences";
import { Settings } from "./settings/Settings";
import { TextPage } from "./text/TextPage";
import { Announcer } from "./ui/announcer";
import { Broken } from "./ui/Broken";

export type AppContext = { backend: Backend; queryClient: QueryClient };

const rootRoute = createRootRouteWithContext<AppContext>()({
  component: () => (
    <Announcer>
      <Outlet />
    </Announcer>
  ),
});

/** The window with its three regions. The routes under it are what the middle one shows. */
const deskRoute = createRoute({
  getParentRoute: () => rootRoute,
  id: "desk",
  // Everything the regions go by is here before they are drawn for the first time.
  beforeLoad: async ({ context: { backend, queryClient }, location }) => {
    const [setup] = await Promise.all([
      queryClient.ensureQueryData(setupQuery(backend)),
      queryClient.ensureQueryData(libraryQuery(backend)),
      queryClient.ensureQueryData(readingQuery(backend)),
      queryClient.ensureQueryData(playbackQuery(backend)),
      queryClient.ensureQueryData(speedQuery(backend)),
      queryClient.ensureQueryData(sleepTimerQuery(backend)),
      queryClient.ensureQueryData(savingsQuery(backend.saver)),
      queryClient.ensureQueryData(qualityQuery(backend.quality)),
    ]);
    // Somebody who has not pressed Get started yet begins there, whatever the address says.
    if (setup.state === "needed" && location.pathname !== "/welcome") {
      throw redirect({ to: "/welcome", replace: true });
    }
  },
  component: Desk,
});

/** The app opens on what was open last, ready to play and not playing. */
const startRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/",
  beforeLoad: async ({ context: { backend, queryClient } }) => {
    const library = await queryClient.ensureQueryData(libraryQuery(backend));
    const reading = await queryClient.ensureQueryData(readingQuery(backend));
    const id = startingDocument(library, reading);
    if (id === null) throw redirect({ to: "/library", replace: true });
    // Before the page is drawn, so that the player does not come up empty first. If it is
    // refused the page still shows the text, and offers to listen to it.
    await openIfSilent(backend, queryClient, id).catch(() => undefined);
    throw redirect({ to: "/read/$id", params: { id }, replace: true });
  },
});

const welcomeRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/welcome",
  component: Welcome,
});

const voiceRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/voice",
  component: PickVoice,
});

const libraryRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/library",
  component: LibraryPage,
});

const readRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/read/$id",
  params: {
    // An address that is not a number is no document, and leads to the start.
    parse: ({ id }) => ({ id: Number(id) }),
    stringify: ({ id }) => ({ id: String(id) }),
  },
  component: function ReadPage() {
    const { id } = readRoute.useParams();
    return <TextPage key={id} id={id} />;
  },
});

const settingsRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/settings",
  // Where to begin, for whoever comes from the player for other voices.
  validateSearch: (search): { to?: "sets" } => (search["to"] === "sets" ? { to: "sets" } : {}),
  beforeLoad: async ({ context: { backend, queryClient } }) => {
    if (backend.updates !== null) await queryClient.ensureQueryData(updatesQuery(backend.updates));
    if (backend.ownWords !== null) await queryClient.ensureQueryData(ownWordsQuery(backend.ownWords));
  },
  component: function SettingsPage() {
    return <Settings beginsAtSets={settingsRoute.useSearch().to === "sets"} />;
  },
});

const licencesRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/licences",
  component: Licences,
});

const phonesRoute = createRoute({
  getParentRoute: () => deskRoute,
  path: "/phones",
  // A phone has no phones to let in.
  beforeLoad: async ({ context: { backend, queryClient } }) => {
    if (backend.phones === null) throw redirect({ to: "/", replace: true });
    await queryClient.ensureQueryData(phonesQuery(backend.phones));
  },
  component: function PhonesPage() {
    const { phones } = useBackend();
    return phones === null ? null : <ListenOnPhone door={phones} />;
  },
});

const routeTree = rootRoute.addChildren([
  deskRoute.addChildren([
    startRoute,
    welcomeRoute,
    voiceRoute,
    libraryRoute,
    readRoute,
    phonesRoute,
    settingsRoute,
    licencesRoute,
  ]),
]);

/** The address is kept after a #, so that any server, and Tauri's own protocol, will do. */
export function createAppRouter(context: AppContext, history: RouterHistory = createHashHistory()) {
  const router = createRouter({
    routeTree,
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
