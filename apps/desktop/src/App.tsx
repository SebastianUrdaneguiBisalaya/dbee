import { useHotkeyAction } from "@usehotkeys/react";
import { lazy, Suspense, useEffect, useState } from "react";

import { AppHeader } from "#components/app-header";
import { DeleteConnectionDialog, HostKeyDialog } from "#components/connections/dialogs";
import { ConnectionRail } from "#components/connections/rail";
import { Workspace } from "#components/connections/workspace";
import { Sidebar } from "#components/schema/sidebar";
import { Spinner } from "#components/spinner";
import { StatusBar } from "#components/status-bar";
import { DiscardDialog } from "#components/tabs/discard";
import { closeTab, dialogOpen, newQuery, switchAssistant, useSqlConnection } from "#lib/actions";
import {
  ResizableHandle,
  ResizablePanel,
  ResizablePanelGroup,
} from "@dbee/ui/components/resizable";
import { toast, Toaster } from "@dbee/ui/components/sonner";

import { guardWindowClose, type ConnectionId } from "./ipc";
import { useAi } from "./stores/ai";
import { useConnections } from "./stores/connections";
import { useDocker, useLocalDatabases } from "./stores/docker";
import { useHostKey } from "./stores/host-key";
import { messages, useMessages } from "./stores/locale";
import { usePalette } from "./stores/palette";
import { showShortcuts, toggleChat, toggleHistory, usePanels } from "./stores/panels";
import { hasUnsaved, useTabs } from "./stores/tabs";
import { useTheme } from "./stores/theme";
import { useUpdates } from "./stores/updates";

// The form and its libraries load when first opened, to keep startup fast.
const ConnectionDialog = lazy(async () => {
  const form = await import("#components/connections/form");
  return { default: form.ConnectionDialog };
});

const CommandPalette = lazy(async () => {
  const palette = await import("#components/command-palette");
  return { default: palette.CommandPalette };
});

const NewDatabaseDialog = lazy(async () => {
  const dialog = await import("#components/docker/dialog");
  return { default: dialog.NewDatabaseDialog };
});

const LocalDatabasesDialog = lazy(async () => {
  const dialog = await import("#components/docker/manage");
  return { default: dialog.LocalDatabasesDialog };
});

// Loaded when first opened, like the dialogs above.
const HistoryPanel = lazy(async () => {
  const history = await import("#components/history-panel");
  return { default: history.HistoryPanel };
});

const ShortcutsDialog = lazy(async () => {
  const dialog = await import("#components/shortcuts-dialog");
  return { default: dialog.ShortcutsDialog };
});

const UpdatesDialog = lazy(async () => {
  const dialog = await import("#components/updates-dialog");
  return { default: dialog.UpdatesDialog };
});

const AiSettingsDialog = lazy(async () => {
  const dialog = await import("#components/ai/settings");
  return { default: dialog.AiSettingsDialog };
});

// Markdown and highlighting load when the chat is first opened.
const ChatPage = lazy(async () => {
  const page = await import("#components/chat/page");
  return { default: page.ChatPage };
});

const ChatSidebar = lazy(async () => {
  const sidebar = await import("#components/chat/sidebar");
  return { default: sidebar.ChatSidebar };
});

const idle = { enabled: () => !dialogOpen(), ignoreInputs: false, preventDefault: true };

/** The chat about `connection` at the side of the tabs, with the width it had. */
function Assistant({ connection }: { connection: ConnectionId }) {
  const [width] = useState(() => usePanels.getState().assistantWidth);
  const label = useMessages().chat.sidebar.resize;
  return (
    <>
      <ResizableHandle withHandle aria-label={label} />
      <ResizablePanel
        id="assistant"
        defaultSize={width}
        minSize={288}
        // The rest of a wider window is for the tabs.
        groupResizeBehavior="preserve-pixel-size"
        onResize={({ inPixels }) => {
          if (inPixels > 0) usePanels.setState({ assistantWidth: inPixels });
        }}
      >
        <Suspense fallback={<Spinner className="m-3" />}>
          <ChatSidebar key={connection} connection={connection} />
        </Suspense>
      </ResizablePanel>
    </>
  );
}

/** Window layout: header, connection rail, sidebar, content and status bar. */
export function App() {
  const load = useConnections((state) => state.load);
  useEffect(() => void load(), [load]);
  useEffect(() => {
    // Without the guard, closing loses unsaved changes silently, so the user is told.
    const listening = guardWindowClose(
      () => useTabs.getState().tabs.some(hasUnsaved),
      (close) => useTabs.setState({ discarding: close }),
    ).catch((error: unknown) => {
      console.error(error);
      toast.warning(messages().app.errors.closeGuard);
      return null;
    });
    return () => void listening.then((stop) => stop?.());
  }, []);
  const theme = useTheme((state) => state.theme);
  const t = useMessages().common;
  const editing = useConnections((state) => state.editing !== null);
  const deleting = useConnections((state) => state.deleting !== null);
  const asking = useHostKey((state) => state.prompt !== null);
  const searching = usePalette((state) => state.open);
  const updating = useUpdates((state) => state.open);
  const creating = useDocker((state) => state.open);
  const configuring = useAi((state) => state.open);
  const managing = useLocalDatabases((state) => state.open);
  const history = usePanels((state) => state.history);
  const chat = usePanels((state) => state.chat);
  const beside = usePanels((state) => state.assistant);
  const connection = useSqlConnection();
  const assistant = beside ? connection : null;
  const helping = usePanels((state) => state.shortcuts);
  useHotkeyAction(
    "search",
    () => usePalette.setState({ open: !searching }),
    // It must not cover a dialog that is waiting for an answer.
    {
      enabled: !editing && !deleting && !asking && !creating && !managing && !configuring,
      ignoreInputs: false,
      preventDefault: true,
    },
  );
  useHotkeyAction("history", toggleHistory, idle);
  useHotkeyAction("shortcuts", showShortcuts, idle);
  useHotkeyAction("chat", toggleChat, idle);
  useHotkeyAction("assistant", switchAssistant, idle);
  useHotkeyAction("newConnection", () => useConnections.setState({ editing: "new" }), idle);
  useHotkeyAction("newQuery", newQuery, idle);
  useHotkeyAction("closeTab", closeTab, idle);
  // Reloading the webview would lose every tab. The table view reloads instead.
  useHotkeyAction("reload", () => {}, { ignoreInputs: false, preventDefault: true });

  return (
    <div className="flex h-screen flex-col overflow-hidden select-none">
      <AppHeader />
      <div className="flex min-h-0 flex-1">
        <ConnectionRail />
        {chat ? (
          <Suspense fallback={<Spinner className="m-3" />}>
            <ChatPage />
          </Suspense>
        ) : (
          <>
            {/* In a narrow window the tabs need its place more. */}
            <Sidebar
              className={history || assistant !== null ? "max-[1040px]:hidden" : undefined}
            />
            <ResizablePanelGroup orientation="horizontal" className="min-w-0 flex-1">
              <ResizablePanel id="workspace" minSize={360}>
                <main className="flex h-full min-w-0 flex-col">
                  <Workspace />
                  <StatusBar />
                </main>
              </ResizablePanel>
              {assistant !== null && <Assistant connection={assistant} />}
            </ResizablePanelGroup>
            {history && (
              <Suspense>
                <HistoryPanel />
              </Suspense>
            )}
          </>
        )}
      </div>
      {editing && (
        <Suspense>
          <ConnectionDialog />
        </Suspense>
      )}
      {creating && (
        <Suspense>
          <NewDatabaseDialog />
        </Suspense>
      )}
      {managing && (
        <Suspense>
          <LocalDatabasesDialog />
        </Suspense>
      )}
      {configuring && (
        <Suspense>
          <AiSettingsDialog />
        </Suspense>
      )}
      {searching && (
        <Suspense>
          <CommandPalette />
        </Suspense>
      )}
      {helping && (
        <Suspense>
          <ShortcutsDialog />
        </Suspense>
      )}
      {updating && (
        <Suspense>
          <UpdatesDialog />
        </Suspense>
      )}
      <DeleteConnectionDialog />
      <DiscardDialog />
      <Toaster
        theme={theme ?? "system"}
        position="bottom-center"
        containerAriaLabel={t.notifications}
      />
      {/* Last, so it opens above the form that is testing a connection. */}
      <HostKeyDialog />
    </div>
  );
}
