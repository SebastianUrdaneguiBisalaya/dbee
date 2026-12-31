import {
  CircleArrowUp,
  CircleQuestionMark,
  History,
  Languages,
  MessageSquareText,
  Moon,
  Search,
  Sparkles,
  Sun,
} from "lucide-react";

import { CurrentConnection } from "#components/connections/current";
import { switchAssistant, useSqlConnection } from "#lib/actions";
import { isMac } from "#lib/platform";
import { keysOf } from "#lib/shortcuts";
import { Button } from "@dbee/ui/components/button";
import { Kbd } from "@dbee/ui/components/kbd";
import { cn } from "@dbee/ui/lib/utils";

import logo from "../../src-tauri/icons/128x128.png";
import { useAi } from "../stores/ai";
import { useLocale, useMessages } from "../stores/locale";
import { usePalette } from "../stores/palette";
import { showShortcuts, toggleHistory, usePanels } from "../stores/panels";
import { useTheme } from "../stores/theme";
import { useUpdates } from "../stores/updates";

/** Top bar. On macOS it is also the title bar, so its empty space drags the window. */
export function AppHeader() {
  const toggle = useTheme((state) => state.toggle);
  const chat = usePanels((state) => state.chat);
  const history = usePanels((state) => state.history && !state.chat);
  const assistant = usePanels((state) => state.assistant && !state.chat);
  const connection = useSqlConnection();
  const t = useMessages().app.header;
  const switchLanguage = useLocale((state) => state.toggle);

  return (
    <header
      data-tauri-drag-region
      // The window buttons of macOS sit over the left edge.
      className={cn(
        "relative flex h-11 shrink-0 items-center gap-2 border-b",
        isMac ? "pr-2 pl-24" : "pr-2.5 pl-4",
      )}
    >
      <img src={logo} alt="" className="pointer-events-none size-5" />
      <span className="pointer-events-none font-heading text-sm font-semibold">dbee</span>
      <div data-tauri-drag-region className="h-full flex-1" />
      {/* A conversation is about a connection of its own. */}
      {!chat && <CurrentConnection />}
      <div data-tauri-drag-region className="h-full flex-1" />
      <Button
        variant="secondary"
        size="sm"
        // So that it does not cover the environment in a narrow window.
        className="w-44 justify-start text-muted-foreground max-[960px]:w-20"
        aria-label={t.search}
        onClick={() => usePalette.setState({ open: true })}
      >
        <Search data-icon="inline-start" />
        <Kbd>{keysOf("search")}</Kbd>
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t.history}
        title={`${t.history} (${keysOf("history")})`}
        aria-pressed={history}
        onClick={toggleHistory}
      >
        <History />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t.assistant}
        title={`${t.assistant} (${keysOf("assistant")})`}
        aria-pressed={assistant && connection !== null}
        // There has to be a database to talk about, and Redis is not one.
        disabled={connection === null}
        onClick={switchAssistant}
      >
        <MessageSquareText />
      </Button>
      <Button variant="ghost" size="icon-sm" aria-label={t.theme} onClick={toggle}>
        <Moon className="dark:hidden" />
        <Sun className="hidden dark:block" />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t.language}
        title={`${t.language} (${t.otherLanguage})`}
        onClick={switchLanguage}
      >
        <Languages />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t.updates}
        title={t.updates}
        onClick={() => void useUpdates.getState().check()}
      >
        <CircleArrowUp />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t.shortcuts}
        title={`${t.shortcuts} (${keysOf("shortcuts")})`}
        onClick={showShortcuts}
      >
        <CircleQuestionMark />
      </Button>
      <Button
        variant="ghost"
        size="icon-sm"
        aria-label={t.ai}
        title={t.ai}
        onClick={() => void useAi.getState().show()}
      >
        <Sparkles />
      </Button>
    </header>
  );
}
