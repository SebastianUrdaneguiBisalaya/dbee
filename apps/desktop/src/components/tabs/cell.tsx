import { ArrowUpRight } from "lucide-react";
import { useState } from "react";

import { fromHex, MAX_TYPED_BYTES, toHex } from "#lib/bytes";
import { cn } from "@dbee/ui/lib/utils";

import type { Value } from "../../ipc";
import { useMessages } from "../../stores/locale";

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
const editable = (value: Value | undefined) => {
  if (!value || value.type === "null") return "";
  return value.type === "bytes" ? toHex(value.value) : String(value.value);
};

// A text area turns every line break into "\n".
const normalized = (text: string) => text.replaceAll("\r\n", "\n");

// An empty cell has only the type of its column to say what it takes.
const isBinary = (value: Value | undefined, typeName: string) =>
  value && value.type !== "null" ? value.type === "bytes" : /bytea|blob/i.test(typeName);

const action = "border-l px-1 text-[10px] text-muted-foreground hover:bg-muted";

/**
 * One cell. `change` is its pending value, and `edit` stores it as it is typed,
 * so scrolling the cell out of sight loses nothing.
 */
export function Cell({
  original,
  change,
  typeName,
  edit,
  attach,
  left,
  width,
  link,
}: {
  /** Undefined for a new row. */
  original: Value | undefined;
  change: Value | undefined;
  typeName: string;
  /** Missing when the cell cannot be edited. */
  edit?: ((value: Value | undefined) => void) | undefined;
  /** Fills a binary cell with a file. */
  attach?: (() => void) | undefined;
  left: number;
  width: number;
  /** Opens the row this value references, for a foreign key. */
  link?: { label: string; open: () => void } | undefined;
}) {
  // The pending value from before editing, which Escape brings back.
  const [editing, setEditing] = useState<{ before: Value | undefined } | null>(null);
  const [invalid, setInvalid] = useState(false);
  const t = useMessages().tabs.cell;
  const value = change ?? original;
  const shown = value ? display(value) : "DEFAULT";
  const binary = isBinary(original, typeName);
  const tooLarge = value?.type === "bytes" && value.value.length > MAX_TYPED_BYTES;
  const start = () => {
    if (!edit) return;
    setInvalid(false);
    setEditing({ before: change });
  };

  const type = (text: string) => {
    const unchanged =
      original && original.type !== "null" && text === normalized(editable(original));
    if (unchanged) edit?.(undefined);
    else if (!binary) edit?.({ type: "text", value: text });
    else {
      const bytes = fromHex(text);
      // Half a byte must not leave an earlier value behind.
      edit?.(bytes ? { type: "bytes", value: bytes } : editing?.before);
      setInvalid(!bytes);
      return;
    }
    setInvalid(false);
  };

  return (
    <td
      title={editing ? undefined : shown}
      tabIndex={edit ? 0 : undefined}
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
        "group absolute top-0 block h-full truncate border-r px-2 leading-7 outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset",
        (!value || value.type === "null") && "text-muted-foreground italic",
        change && "bg-primary/20",
        link && "pr-7",
      )}
      style={{ left, width }}
    >
      {editing && edit ? (
        <div className="absolute inset-0 flex bg-background not-italic">
          <textarea
            // Editing was just asked for on this cell.
            // oxlint-disable-next-line jsx-a11y/no-autofocus
            autoFocus
            aria-label={t.editor}
            aria-invalid={invalid}
            readOnly={tooLarge}
            defaultValue={tooLarge ? shown : editable(value)}
            onChange={(event) => type(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Escape") edit(editing.before);
              else if (event.key !== "Enter" || event.shiftKey) return;
              event.preventDefault();
              event.stopPropagation();
              if (invalid && event.key === "Enter") return;
              const cell = event.currentTarget.closest("td");
              setEditing(null);
              cell?.focus();
            }}
            className="min-w-0 flex-1 resize-none px-2 leading-7 text-foreground ring-2 ring-ring outline-none ring-inset aria-invalid:ring-destructive"
          />
          {binary && attach && (
            <button
              type="button"
              title={t.loadFile}
              // WebKit does not focus a clicked button, so the editor would close first.
              onMouseDown={(event) => event.preventDefault()}
              onClick={() => {
                setEditing(null);
                attach();
              }}
              className={action}
            >
              {t.file}
            </button>
          )}
          <button
            type="button"
            title={t.setNull}
            onMouseDown={(event) => event.preventDefault()}
            onClick={() => {
              edit(original?.type === "null" ? undefined : { type: "null" });
              setEditing(null);
            }}
            className={action}
          >
            NULL
          </button>
        </div>
      ) : (
        <>
          {shown}
          {link && (
            <button
              type="button"
              aria-label={link.label}
              title={link.label}
              onClick={link.open}
              // Opening the editor too would leave it behind in the old tab.
              onDoubleClick={(event) => event.stopPropagation()}
              // Enter on the button opens the row, not the editor of the cell.
              onKeyDown={(event) => event.stopPropagation()}
              className="absolute inset-y-0 right-0 flex w-6 items-center justify-center text-muted-foreground not-italic opacity-0 outline-none group-hover:opacity-100 hover:text-foreground focus-visible:opacity-100 focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
            >
              <ArrowUpRight className="size-3.5" />
            </button>
          )}
        </>
      )}
    </td>
  );
}
