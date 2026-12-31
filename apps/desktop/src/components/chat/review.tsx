import { useState } from "react";

import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import { toast } from "@dbee/ui/components/sonner";

import { decideRows, type RowsDecision } from "../../ipc";
import type { RowsReview } from "../../stores/chat";
import { useMessages } from "../../stores/locale";

/** The exact rows that the model asks to read, and what the user decides about them. */
export function Review({ review }: { review: RowsReview }) {
  const [decided, setDecided] = useState(false);
  const c = useMessages().chat.analysis;
  const { operation, query, provider, rows } = review;

  const decide = async (decision: RowsDecision) => {
    setDecided(true);
    try {
      await decideRows({ operation, query, decision });
    } catch (error) {
      setDecided(false);
      toast.error(errorMessage(error));
    }
  };

  return (
    <section aria-label={c.review(provider)} className="border-t">
      <div className="flex flex-col gap-1 px-3 pt-2.5 text-sm">
        <p className="font-medium">{c.review(provider)}</p>
        <p className="text-xs text-muted-foreground">
          {rows.rows.length === 0 ? c.empty : rows.partial ? c.partial : c.exact}
        </p>
      </div>
      {rows.rows.length > 0 && (
        <section
          // Focusable, so the keyboard can scroll it.
          // oxlint-disable-next-line jsx-a11y/no-noninteractive-tabindex
          tabIndex={0}
          aria-label={c.rows}
          className="mx-3 mt-2 max-h-64 overflow-auto rounded-md border text-xs outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
        >
          {/* The limits of what is sent keep it small enough to draw it all. */}
          <table className="w-full select-text">
            <thead className="sticky top-0 bg-muted">
              <tr>
                {rows.columns.map((name, index) => (
                  // oxlint-disable-next-line react/no-array-index-key
                  <th key={index} scope="col" className="px-2 py-1 text-left font-medium">
                    {name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.rows.map((row, line) => (
                // oxlint-disable-next-line react/no-array-index-key
                <tr key={line} className="border-t">
                  {row.map((value, index) => (
                    <td
                      // oxlint-disable-next-line react/no-array-index-key
                      key={index}
                      className="max-w-80 min-w-16 px-2 py-1 align-top break-words whitespace-pre-wrap"
                    >
                      {value ?? <span className="text-muted-foreground italic">NULL</span>}
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </section>
      )}
      <div className="flex flex-wrap justify-end gap-2 px-3 py-2.5">
        <Button
          variant="outline"
          size="sm"
          disabled={decided}
          onClick={() => void decide("refuse")}
        >
          {c.refuse}
        </Button>
        <Button
          variant="outline"
          size="sm"
          disabled={decided}
          title={c.alwaysHint}
          onClick={() => void decide("conversation")}
        >
          {c.always}
        </Button>
        <Button size="sm" disabled={decided} onClick={() => void decide("once")}>
          {c.once}
        </Button>
      </div>
    </section>
  );
}
