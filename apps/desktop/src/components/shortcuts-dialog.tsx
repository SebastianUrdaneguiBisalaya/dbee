import { formatHotkey } from "@usehotkeys/core";
import { useShortcuts } from "@usehotkeys/react";

import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Kbd } from "@dbee/ui/components/kbd";

import { usePanels } from "../stores/panels";

/** Lists every keyboard shortcut by group. */
export function ShortcutsDialog() {
  const shortcuts = useShortcuts();
  const groups = [...new Set(shortcuts.map(({ group }) => group ?? ""))];

  return (
    <Dialog open onOpenChange={(open) => usePanels.setState({ shortcuts: open })}>
      <DialogContent className="flex max-h-[80vh] flex-col sm:max-w-md">
        <DialogHeader>
          <DialogTitle>Keyboard shortcuts</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-4">
          {groups.map((group) => (
            <section key={group} className="flex flex-col gap-1">
              <h3 className="text-xs font-medium text-muted-foreground">{group}</h3>
              <dl className="flex flex-col gap-1 text-sm">
                {shortcuts
                  .filter((shortcut) => (shortcut.group ?? "") === group)
                  .map(({ action, label, keys }) => (
                    <div key={action} className="flex items-center justify-between gap-3">
                      <dt>{label ?? action}</dt>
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
