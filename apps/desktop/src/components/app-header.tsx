import { History, Moon, Search, Settings, Sun } from "lucide-react";

import { CurrentConnection } from "#components/connections/current";
import { isMac, modifier } from "#lib/platform";
import { Button } from "@dbee/ui/components/button";
import { Kbd } from "@dbee/ui/components/kbd";
import { cn } from "@dbee/ui/lib/utils";

import logo from "../../src-tauri/icons/128x128.png";
import { usePalette } from "../stores/palette";
import { useTheme } from "../stores/theme";

/** Top bar. On macOS it is also the title bar, so its empty space drags the window. */
export function AppHeader() {
  const toggle = useTheme((state) => state.toggle);

  return (
    <header
      data-tauri-drag-region
      // The window buttons of macOS sit over the left edge.
      className={cn(
        "flex h-11 shrink-0 items-center gap-2 border-b",
        isMac ? "pr-2 pl-24" : "pr-2.5 pl-4",
      )}
    >
      <img src={logo} alt="" className="pointer-events-none size-5" />
      <span className="pointer-events-none font-heading text-sm font-semibold">dbee</span>
      <div data-tauri-drag-region className="h-full flex-1" />
      <CurrentConnection />
      <div data-tauri-drag-region className="h-full flex-1" />
      <Button
        variant="secondary"
        size="sm"
        className="w-44 justify-start text-muted-foreground"
        aria-label="Search"
        onClick={() => usePalette.setState({ open: true })}
      >
        <Search data-icon="inline-start" />
        <Kbd>{modifier}K</Kbd>
      </Button>
      {/* Enabled by the history and settings features. */}
      <Button variant="ghost" size="icon-sm" aria-label="History" disabled>
        <History />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Switch theme" onClick={toggle}>
        <Moon className="dark:hidden" />
        <Sun className="hidden dark:block" />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label="Settings" disabled>
        <Settings />
      </Button>
    </header>
  );
}
