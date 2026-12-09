import { useState } from "react";

import { cn } from "@dbee/ui/lib/utils";

import type { Value } from "../../ipc";

// Longer values are cut, so a huge one cannot freeze the layout.
const MAX_TEXT = 1000;

const display = (value: Value) => {
  if (value.type === "null") return "NULL";
  if (value.type === "bytes") {
    const hex = value.value.slice(0, 32).map((byte) => byte.toString(16).padStart(2, "0"));
    return `\\x${hex.join("")}${value.value.length > 32 ? "…" : ""}`;
  }
  return String(value.value).slice(0, MAX_TEXT);
};

// What the editor starts with: the whole value, never the cut one.
const editable = (value: Value | undefined) =>
  value && value.type !== "null" ? String(value.value) : "";

// A text area turns every line break into "\n".
const normalized = (text: string) => text.replaceAll("\r\n", "\n");

/**
 * One cell. `change` is its pending value, and `edit` stores it as it is typed,
 * so scrolling the cell out of sight loses nothing.
 */
export function Cell({
  original,
  change,
  edit,
  left,
  width,
}: {
  /** Undefined for a new row. */
  original: Value | undefined;
  change: Value | undefined;
  /** Missing when the cell cannot be edited. */
  edit?: ((value: Value | undefined) => void) | undefined;
  left: number;
  width: number;
}) {
  // The pending value from before editing, which Escape brings back.
  const [editing, setEditing] = useState<{ before: Value | undefined } | null>(null);
  const value = change ?? original;
  const shown = value ? display(value) : "DEFAULT";
  const canEdit = edit !== undefined && original?.type !== "bytes";
  const start = () => canEdit && setEditing({ before: change });

  const type = (text: string) => {
    const unchanged =
      original && original.type !== "null" && text === normalized(editable(original));
    edit?.(unchanged ? undefined : { type: "text", value: text });
  };

  return (
    <td
      title={editing ? undefined : shown}
      tabIndex={canEdit ? 0 : undefined}
      onDoubleClick={start}
      onKeyDown={(event) => {
        if (editing || (event.key !== "Enter" && event.key !== "F2")) return;
        event.preventDefault();
        start();
      }}
      onBlur={(event) => {
        if (!event.currentTarget.contains(event.relatedTarget)) setEditing(null);
      }}
      className={cn(
        "absolute top-0 block h-full truncate border-r px-2 leading-7 outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset",
        (!value || value.type === "null") && "text-muted-foreground italic",
        change && "bg-primary/20",
      )}
      style={{ left, width }}
    >
      {editing && edit ? (
        <div className="absolute inset-0 flex bg-background not-italic">
          <textarea
            // Editing was just asked for on this cell.
            // oxlint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            aria-label="Value. Enter to keep, Shift and Enter for a new line."
            defaultValue={editable(value)}
            onChange={(event) => type(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") edit(editing.before);
              else if (event.key !== "Enter" || event.shiftKey) return;
              event.preventDefault();
              event.stopPropagation();
              const cell = event.currentTarget.closest("td");
              setEditing(null);
              cell?.focus();
            }}
            className="min-w-0 flex-1 resize-none px-2 leading-7 text-foreground ring-2 ring-ring outline-none ring-inset"
          />
          <button
            type="button"
            title="Set NULL"
            // WebKit does not focus a clicked button, so the editor would close first.
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => {
              edit(original?.type === "null" ? undefined : { type: "null" });
              setEditing(null);
            }}
            className="border-l px-1 text-[10px] text-muted-foreground hover:bg-muted"
          >
            NULL
          </button>
        </div>
      ) : (
        shown
      )}
    </td>
  );
}
