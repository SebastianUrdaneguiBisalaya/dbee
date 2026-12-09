import { lazy, Suspense, useEffect } from "react";

import { AppHeader } from "#components/app-header";
import { DeleteConnectionDialog, HostKeyDialog } from "#components/connections/dialogs";
import { ConnectionRail } from "#components/connections/rail";
import { Workspace } from "#components/connections/workspace";
import { StatusBar } from "#components/status-bar";

import { useConnections } from "./stores/connections";

// The form and its libraries load when first opened, to keep startup fast.
const ConnectionDialog = lazy(async () => {
  const form = await import("#components/connections/form");
  return { default: form.ConnectionDialog };
});

/** Window layout: header, connection rail, sidebar, content and status bar. */
export function App() {
  const load = useConnections((state) => state.load);
  useEffect(() => void load(), [load]);
  const editing = useConnections((state) => state.editing !== null);

  return (
    <div className="flex h-screen flex-col overflow-hidden select-none">
      <AppHeader />
      <div className="flex min-h-0 flex-1">
        <ConnectionRail />
        <aside aria-label="Database" className="w-64 shrink-0 border-r bg-sidebar" />
        <main className="flex min-w-0 flex-1 flex-col">
          <Workspace />
        </main>
      </div>
      <StatusBar />
      {editing && (
        <Suspense>
          <ConnectionDialog />
        </Suspense>
      )}
      <DeleteConnectionDialog />
      {/* Last, so it opens above the form that is testing a connection. */}
      <HostKeyDialog />
    </div>
  );
}
