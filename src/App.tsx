import { QueryClientProvider } from "@tanstack/react-query";
import { RouterProvider } from "@tanstack/react-router";

import { BackendProvider } from "./backend/context";
import type { AppContext, createAppRouter } from "./router";

type Props = AppContext & { router: ReturnType<typeof createAppRouter> };

export function App({ backend, queryClient, router }: Props) {
  return (
    <BackendProvider value={backend}>
      <QueryClientProvider client={queryClient}>
        <RouterProvider router={router} />
      </QueryClientProvider>
    </BackendProvider>
  );
}
