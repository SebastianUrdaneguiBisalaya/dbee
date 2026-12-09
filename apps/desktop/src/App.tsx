import { useHotkeys } from "@usehotkeys/react";
import { lazy, Suspense, useEffect } from "react";

import { AppHeader } from "#components/app-header";
import { DeleteConnectionDialog, HostKeyDialog } from "#components/connections/dialogs";
import { ConnectionRail } from "#components/connections/rail";
import { Workspace } from "#components/connections/workspace";
import { Sidebar } from "#components/schema/sidebar";
import { StatusBar } from "#components/status-bar";
import { DiscardDialog } from "#components/tabs/discard";
import { Toaster } from "@dbee/ui/components/sonner";

import { guardWindowClose } from "./ipc";
import { useConnections } from "./stores/connections";
import { useHostKey } from "./stores/host-key";
import { usePalette } from "./stores/palette";
import { hasUnsaved, useTabs } from "./stores/tabs";
import { useTheme } from "./stores/theme";

// The form and its libraries load when first opened, to keep startup fast.
const ConnectionDialog = lazy(async () => {
  const form = await import("#components/connections/form");
  return { default: form.ConnectionDialog };
});

const CommandPalette = lazy(async () => {
  const palette = await import("#components/command-palette");
  return { default: palette.CommandPalette };
});

/** Window layout: header, connection rail, sidebar, content and status bar. */
export function App() {
  const load = useConnections((state) => state.load);
  useEffect(() => void load(), [load]);
  useEffect(() => {
    const listening = guardWindowClose(
      () => useTabs.getState().tabs.some(hasUnsaved),
      (close) => useTabs.setState({ discarding: close }),
    );
    return () => void listening.then((stop) => stop());
  }, []);
  const theme = useTheme((state) => state.theme);
  const editing = useConnections((state) => state.editing !== null);
  const deleting = useConnections((state) => state.deleting !== null);
  const asking = useHostKey((state) => state.prompt !== null);
  const searching = usePalette((state) => state.open);
  useHotkeys(
    "mod+k",
    (event) => {
      event.preventDefault();
      usePalette.setState({ open: !searching });
    },
    // It must not cover a dialog that is waiting for an answer.
    { enabled: !editing && !deleting && !asking, label: "Search" },
  );

  return (
    <div className="flex h-screen flex-col overflow-hidden select-none">
      <AppHeader />
      <div className="flex min-h-0 flex-1">
        <ConnectionRail />
        <Sidebar />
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
      {searching && (
        <Suspense>
          <CommandPalette />
        </Suspense>
      )}
      <DeleteConnectionDialog />
      <DiscardDialog />
      <Toaster theme={theme ?? "system"} position="bottom-center" />
      {/* Last, so it opens above the form that is testing a connection. */}
      <HostKeyDialog />
    </div>
  );
}
