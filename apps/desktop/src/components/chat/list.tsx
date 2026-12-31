import { useVirtualizer } from "@tanstack/react-virtual";
import { Ellipsis, SquarePen, Trash2 } from "lucide-react";
import { useRef, useState } from "react";

import { errorMessage } from "#lib/errors";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@dbee/ui/components/alert-dialog";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import { Input } from "@dbee/ui/components/input";
import { toast } from "@dbee/ui/components/sonner";

import type { Conversation } from "../../ipc";
import { currentThread, useChat } from "../../stores/chat";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

const ROW_HEIGHT = 48;

const when = new Intl.DateTimeFormat(undefined, { dateStyle: "short" });

const report = (failure: unknown) => toast.error(errorMessage(failure));

function RenameDialog({ conversation, close }: { conversation: Conversation; close: () => void }) {
  const [title, setTitle] = useState(conversation.title);
  const t = useMessages();
  const save = async () => {
    try {
      await useChat.getState().rename(conversation.id, title);
      close();
    } catch (failure) {
      report(failure);
    }
  };
  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent closeLabel={t.common.close}>
        <form
          className="grid gap-4"
          onSubmit={(event) => {
            event.preventDefault();
            if (title.trim() !== "") void save();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t.chat.rename}</DialogTitle>
          </DialogHeader>
          <DialogBody>
            <Input
              aria-label={t.chat.name}
              value={title}
              maxLength={200}
              onFocus={(event) => event.target.select()}
              onChange={(event) => setTitle(event.target.value)}
            />
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={close}>
              {t.common.cancel}
            </Button>
            <Button type="submit" disabled={title.trim() === ""}>
              {t.common.save}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

/** The saved conversations, the latest used first. */
export function ConversationList({ create }: { create: () => void }) {
  const { list, search, more, listError, setSearch, open, loadMore, refresh } = useChat();
  const current = useChat((state) => currentThread(state)?.conversation?.id);
  const connections = useConnections((state) => state.connections);
  const [renaming, setRenaming] = useState<Conversation | null>(null);
  const [deleting, setDeleting] = useState<Conversation | "all" | null>(null);
  const scroller = useRef<HTMLDivElement>(null);
  const t = useMessages();
  const c = t.chat;
  const conversations = list ?? [];

  // The React Compiler is not used, so nothing memoizes what it returns.
  // oxlint-disable-next-line react/incompatible-library
  const virtualizer = useVirtualizer({
    count: conversations.length,
    getScrollElement: () => scroller.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 10,
  });

  const remove = async () => {
    const target = deleting;
    setDeleting(null);
    if (!target) return;
    const { clear, remove: removeOne } = useChat.getState();
    try {
      await (target === "all" ? clear() : removeOne(target.id));
    } catch (failure) {
      report(failure);
    }
  };

  return (
    <aside aria-label={c.history} className="flex w-64 shrink-0 flex-col border-r bg-sidebar">
      <div className="flex items-center gap-1 px-3 pt-3">
        <h2 className="mr-auto text-sm font-medium">{c.history}</h2>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={c.deleteAll}
          title={c.deleteAll}
          disabled={conversations.length === 0}
          onClick={() => setDeleting("all")}
        >
          <Trash2 />
        </Button>
        <Button
          variant="ghost"
          size="icon-sm"
          aria-label={c.create}
          title={c.create}
          onClick={create}
        >
          <SquarePen />
        </Button>
      </div>
      <div className="border-b p-2">
        <Input
          type="search"
          aria-label={c.searchLabel}
          placeholder={c.search}
          value={search}
          onChange={(event) => setSearch(event.target.value)}
        />
      </div>
      {listError && (
        <div className="flex flex-col items-start gap-2 p-3 text-sm">
          <p className="text-destructive select-text">{listError}</p>
          <Button variant="outline" size="sm" onClick={() => void refresh()}>
            {t.common.retry}
          </Button>
        </div>
      )}
      {list?.length === 0 && !listError && (
        <p className="p-3 text-sm text-muted-foreground">
          {search.trim() === "" ? c.none : c.notFound}
        </p>
      )}
      <div ref={scroller} className="min-h-0 flex-1 overflow-auto py-1">
        <ul className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map(({ index, start }) => {
            const conversation = conversations[index];
            if (!conversation) return null;
            const { id, title, connection, updatedAt } = conversation;
            const name = connections.find((item) => item.id === connection)?.name;
            return (
              <li
                key={id}
                className="group absolute inset-x-0 top-0 px-1.5 py-0.5"
                style={{ height: ROW_HEIGHT, transform: `translateY(${start}px)` }}
              >
                <button
                  type="button"
                  title={title}
                  aria-current={id === current}
                  onClick={() => open(conversation)}
                  className="flex size-full min-w-0 flex-col justify-center rounded-lg pr-8 pl-2 text-left outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/50 aria-current:bg-muted"
                >
                  <span className="w-full truncate text-sm">{title}</span>
                  <span className="w-full truncate text-xs text-muted-foreground">
                    {name && `${name} · `}
                    {when.format(updatedAt)}
                  </span>
                </button>
                <DropdownMenu>
                  <DropdownMenuTrigger
                    render={
                      <Button
                        variant="ghost"
                        size="icon-xs"
                        aria-label={c.options(title)}
                        title={c.options(title)}
                        className="absolute top-3 right-3 opacity-0 group-focus-within:opacity-100 group-hover:opacity-100 aria-expanded:opacity-100"
                      />
                    }
                  >
                    <Ellipsis />
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end" className="w-auto">
                    <DropdownMenuItem onClick={() => setRenaming(conversation)}>
                      {c.rename}
                    </DropdownMenuItem>
                    <DropdownMenuItem
                      variant="destructive"
                      onClick={() => setDeleting(conversation)}
                    >
                      {t.common.delete}
                    </DropdownMenuItem>
                  </DropdownMenuContent>
                </DropdownMenu>
              </li>
            );
          })}
        </ul>
      </div>
      {more && (
        <footer className="border-t p-2">
          <Button variant="outline" size="xs" onClick={() => void loadMore()}>
            {t.common.loadMore}
          </Button>
        </footer>
      )}
      {renaming && (
        <RenameDialog key={renaming.id} conversation={renaming} close={() => setRenaming(null)} />
      )}
      <AlertDialog open={deleting !== null} onOpenChange={(next) => !next && setDeleting(null)}>
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {deleting === "all" ? c.confirmAllTitle : c.confirmTitle}
            </AlertDialogTitle>
          </AlertDialogHeader>
          <AlertDialogDescription>
            {deleting === "all" ? c.confirmAllBody : c.confirmBody(deleting?.title ?? "")}
          </AlertDialogDescription>
          <AlertDialogFooter>
            <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
            <AlertDialogAction variant="destructive" onClick={() => void remove()}>
              {t.common.delete}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </aside>
  );
}
