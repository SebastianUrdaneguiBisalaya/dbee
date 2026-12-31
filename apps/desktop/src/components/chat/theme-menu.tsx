import { Palette } from "lucide-react";

import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuRadioGroup,
  DropdownMenuRadioItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";

import type { ChartTheme } from "../../ipc";
import { useMessages } from "../../stores/locale";

const THEMES: ChartTheme[] = [
  "dbee",
  "economist",
  "nyt",
  "bbc",
  "nature",
  "mckinsey",
  "datawrapper",
  "powerbiLight",
  "powerbi",
  "apple",
  "material",
  "swiss",
  "deStijl",
  "pop",
  "cartoon",
];

/** Picks the look of a chart. */
export function ThemeMenu({
  theme,
  onChange,
}: {
  theme: ChartTheme;
  onChange: (theme: ChartTheme) => void;
}) {
  const c = useMessages().chat;
  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={<Button variant="ghost" size="icon-sm" aria-label={c.theme} title={c.theme} />}
      >
        <Palette />
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="max-h-80 min-w-44">
        <DropdownMenuRadioGroup value={theme} onValueChange={onChange}>
          {THEMES.map((name) => (
            <DropdownMenuRadioItem key={name} value={name}>
              {c.themes[name]}
            </DropdownMenuRadioItem>
          ))}
        </DropdownMenuRadioGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
