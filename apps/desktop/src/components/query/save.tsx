import { useHotkeyAction } from "@usehotkeys/react";
import { Bookmark } from "lucide-react";
import { useState, type RefObject } from "react";

import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Popover, PopoverContent, PopoverTrigger } from "@dbee/ui/components/popover";
import { toast } from "@dbee/ui/components/sonner";

import { useMessages } from "../../stores/locale";
import { useSaved } from "../../stores/saved";
import type { QueryState, Tab } from "../../stores/tabs";

/** Saves the SQL of the editor under a name, to open it again from the palette. */
export function SaveQuery({
  tab,
  editor,
  container,
}: {
  tab: Tab;
  editor: QueryState;
  /** The view of the tab, where the shortcut applies. */
  container: RefObject<HTMLElement | null>;
}) {
  const [open, setOpen] = useState(false);
  const [name, setName] = useState("");
  const [saving, setSaving] = useState(false);
  const list = useSaved((state) => state.lists[tab.connection]);
  const t = useMessages().query.save;
  const empty = editor.sql.trim() === "";
  const trimmed = name.trim();
  const replaces =
    list?.status === "ready" &&
    list.data.some((query) => query.name.toLowerCase() === trimmed.toLowerCase());

  const show = (next: boolean) => {
    if (next) {
      // A tab opened from a saved query is saved under its name again.
      setName(!tab.table && typeof editor.title === "string" ? editor.title : "");
      void useSaved.getState().load(tab.connection);
    }
    setOpen(next);
  };

  useHotkeyAction("saveQuery", () => !empty && show(true), {
    element: container,
    ignoreInputs: false,
    preventDefault: true,
  });

  const save = async () => {
    if (!trimmed || empty || saving) return;
    setSaving(true);
    try {
      await useSaved.getState().save(tab.connection, trimmed, editor.sql);
      toast.success(t.saved(trimmed));
      setOpen(false);
    } catch (error) {
      toast.error(errorMessage(error));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Popover open={open} onOpenChange={show}>
      <PopoverTrigger render={<Button variant="ghost" size="sm" disabled={empty} title={t.hint} />}>
        <Bookmark data-icon="inline-start" />
        {t.label}
      </PopoverTrigger>
      <PopoverContent align="start">
        <form
          className="flex flex-col gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            void save();
          }}
        >
          <Input
            aria-label={t.name}
            placeholder={t.name}
            value={name}
            maxLength={200}
            onChange={(event) => setName(event.target.value)}
          />
          {replaces && <p className="text-xs text-muted-foreground">{t.replaces}</p>}
          <Button type="submit" size="sm" disabled={!trimmed || saving}>
            {replaces ? t.replace : t.label}
          </Button>
        </form>
      </PopoverContent>
    </Popover>
  );
}
