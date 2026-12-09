import { History, Moon, Search, Settings, Sun } from "lucide-react";

import { isMac, modifier } from "#lib/platform";
import { Button } from "@dbee/ui/components/button";
import { Kbd } from "@dbee/ui/components/kbd";
import { cn } from "@dbee/ui/lib/utils";

import logo from "../../src-tauri/icons/128x128.png";
import { useTheme } from "../stores/theme";

/** Top bar. On macOS it is also the title bar, so its empty space drags the window. */
export function AppHeader() {
  const toggle = useTheme((state) => state.toggle);

  return (
    <header
      data-tauri-drag-region
      // The window buttons of macOS sit over the left edge.
      className={cn(
        "flex h-14 shrink-0 items-center gap-3 border-b pr-3",
        isMac ? "pl-24" : "pl-4",
      )}
    >
      <img src={logo} alt="" className="pointer-events-none size-7" />
      <span className="pointer-events-none font-heading text-base font-semibold">dbee</span>
      <div data-tauri-drag-region className="h-full flex-1" />
      {/* Enabled by the command palette, history and settings features. */}
      <Button variant="secondary" className="w-44 justify-start text-muted-foreground" disabled>
        <Search data-icon="inline-start" />
        <Kbd>{modifier}K</Kbd>
      </Button>
      <Button variant="ghost" size="icon" aria-label="History" disabled>
        <History />
      </Button>
      <Button variant="ghost" size="icon" aria-label="Switch theme" onClick={toggle}>
        <Moon className="dark:hidden" />
        <Sun className="hidden dark:block" />
      </Button>
      <Button variant="ghost" size="icon" aria-label="Settings" disabled>
        <Settings />
      </Button>
    </header>
  );
}
