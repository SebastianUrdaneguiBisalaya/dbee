import { formatHotkey } from "@usehotkeys/core";
import { useShortcuts } from "@usehotkeys/react";

import { isAction, isGroup } from "#lib/shortcuts";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Kbd } from "@dbee/ui/components/kbd";

import { useMessages } from "../stores/locale";
import { usePanels } from "../stores/panels";

/** Lists every keyboard shortcut by group. */
export function ShortcutsDialog() {
  const { app, common } = useMessages();
  const t = app.shortcuts;
  const shortcuts = useShortcuts();
  const groups = [...new Set(shortcuts.map(({ group }) => group ?? ""))];
  const groupName = (group: string) => (isGroup(group) ? t.groups[group] : group);

  return (
    <Dialog open onOpenChange={(open) => usePanels.setState({ shortcuts: open })}>
      <DialogContent closeLabel={common.close} className="flex max-h-[80vh] flex-col sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t.title}</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-4">
          {groups.map((group) => (
            <section key={group} className="flex flex-col gap-1">
              <h3 className="text-xs font-medium text-muted-foreground">{groupName(group)}</h3>
              <dl className="flex flex-col gap-1 text-sm">
                {shortcuts
                  .filter((shortcut) => (shortcut.group ?? "") === group)
                  .map(({ action, keys }) => (
                    <div key={action} className="flex items-center justify-between gap-3">
                      <dt>{isAction(action) ? t.actions[action] : action}</dt>
                      <dd className="flex gap-1">
                        {keys.map((combo) => (
                          <Kbd key={combo}>{formatHotkey(combo)}</Kbd>
                        ))}
                      </dd>
                    </div>
                  ))}
              </dl>
            </section>
          ))}
        </DialogBody>
      </DialogContent>
    </Dialog>
  );
}
