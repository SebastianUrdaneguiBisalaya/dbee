import { AppHeader } from "#components/app-header";
import { Empty, EmptyDescription, EmptyHeader, EmptyTitle } from "@dbee/ui/components/empty";

/** Window layout: header, connection rail, sidebar, content and status bar. */
export function App() {
  return (
    <div className="flex h-screen flex-col overflow-hidden select-none">
      <AppHeader />
      <div className="flex min-h-0 flex-1">
        <nav aria-label="Connections" className="w-20 shrink-0 border-r bg-sidebar" />
        <aside aria-label="Database" className="w-64 shrink-0 border-r bg-sidebar" />
        <main className="flex min-w-0 flex-1 flex-col">
          <Empty>
            <EmptyHeader>
              <EmptyTitle>No connection open</EmptyTitle>
              <EmptyDescription>Your connections will appear on the left.</EmptyDescription>
            </EmptyHeader>
          </Empty>
        </main>
      </div>
      <footer className="h-9 shrink-0 border-t bg-sidebar" />
    </div>
  );
}
