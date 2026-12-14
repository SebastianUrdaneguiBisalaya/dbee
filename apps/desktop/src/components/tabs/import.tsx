import { Upload } from "lucide-react";
import { useState } from "react";

import { ConnectionMark } from "#components/connections/mark";
import { errorMessage } from "#lib/errors";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Label } from "@dbee/ui/components/label";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { toast } from "@dbee/ui/components/sonner";
import { Spinner } from "@dbee/ui/components/spinner";
import { Switch } from "@dbee/ui/components/switch";

import { cancelOperation, csvSample, importCsv, pickFile, type TableRef } from "../../ipc";
import { messages, useMessages } from "../../stores/locale";
import { isDirty, useTabs, type Tab } from "../../stores/tabs";

// Records shown to tell the fields apart.
const SAMPLE = 5;
const SKIP = "";

type Source = { path: string; records: (string | null)[][] };

// By name when the file has a header, and by position otherwise.
const guess = ({ records }: Source, columns: string[], header: boolean) => {
  const width = Math.max(0, ...records.map((record) => record.length));
  return Array.from({ length: width }, (_, index) => {
    if (!header) return columns[index] ?? SKIP;
    const name = records[0]?.[index]?.trim().toLowerCase();
    return columns.find((column) => column.toLowerCase() === name) ?? SKIP;
  });
};

function ImportDialog({
  tab,
  table,
  source,
  close,
}: {
  tab: Tab & { session: string };
  table: TableRef;
  source: Source;
  close: () => void;
}) {
  const load = useTabs((state) => state.load);
  const columns = tab.page?.columns.map(({ name }) => name) ?? [];
  const [header, setHeader] = useState(true);
  const [mapping, setMapping] = useState(() => guess(source, columns, true));
  const [importing, setImporting] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const t = useMessages();
  const i = t.tabs.import;
  const items = [
    { value: SKIP, label: i.skip },
    ...columns.map((name) => ({ value: name, label: name })),
  ];
  const example = source.records[header ? 1 : 0];

  const run = async () => {
    const operation = crypto.randomUUID();
    setImporting(operation);
    setError(null);
    try {
      const count = await importCsv({
        operation,
        session: tab.session,
        import: { table, columns: mapping.map((column) => column || null), header },
        path: source.path,
      });
      toast.success(i.imported(count));
      close();
      void load(tab.id, 0);
    } catch (failure) {
      setError(errorMessage(failure));
    }
    setImporting(null);
  };

  return (
    // It cannot be closed while importing, to not lose the outcome.
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !importing && close()}>
      <DialogContent closeLabel={t.common.close} className="flex max-h-[80vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{i.title(table.name)}</DialogTitle>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-3">
          <ConnectionMark id={tab.connection} />
          <p className="break-all text-muted-foreground select-text">{source.path}</p>
          <Label>
            <Switch
              checked={header}
              onCheckedChange={(checked) => {
                setHeader(checked);
                setMapping(guess(source, columns, checked));
              }}
            />
            {i.header}
          </Label>
          {mapping.map((column, index) => {
            const name = (header && source.records[0]?.[index]) || i.field(index + 1);
            return (
              // The fields of a file never move.
              // oxlint-disable-next-line react/no-array-index-key
              <div key={index} className="grid grid-cols-2 items-center gap-3">
                <div className="min-w-0">
                  <p className="truncate font-medium">{name}</p>
                  <p className="truncate text-xs text-muted-foreground">{example?.[index]}</p>
                </div>
                <Select
                  items={items}
                  value={column}
                  onValueChange={(next) =>
                    setMapping(
                      mapping.map((old, other) => (other === index ? (next ?? SKIP) : old)),
                    )
                  }
                >
                  <SelectTrigger aria-label={i.column(name)} className="w-full">
                    <SelectValue />
                  </SelectTrigger>
                  <SelectContent>
                    {items.map(({ value, label }) => (
                      <SelectItem key={value} value={value}>
                        {label}
                      </SelectItem>
                    ))}
                  </SelectContent>
                </Select>
              </div>
            );
          })}
          {error && <p className="text-destructive select-text">{error}</p>}
        </DialogBody>
        <DialogFooter>
          {importing ? (
            <Button variant="outline" onClick={() => void cancelOperation(importing)}>
              <Spinner data-icon="inline-start" />
              {t.common.cancel}
            </Button>
          ) : (
            <Button variant="outline" onClick={close}>
              {t.common.close}
            </Button>
          )}
          <Button
            disabled={importing !== null || mapping.every((column) => column === SKIP)}
            onClick={() => void run()}
          >
            {i.confirm}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

/** Adds the rows of a CSV file to the table of a tab. */
export function ImportButton({ tab }: { tab: Tab }) {
  const [source, setSource] = useState<Source | null>(null);
  const { table, session, loading } = tab;
  const t = useMessages().tabs;
  if (!table || !session) return null;

  const pick = async () => {
    // The rows are loaded again afterwards, which pending changes prevent.
    if (isDirty(tab)) {
      toast.warning(t.unapplied, { description: t.import.unapplied });
      return;
    }
    try {
      const path = await pickFile(messages().tabs.import.button, ["csv", "tsv", "txt"]);
      if (!path) return;
      setSource({ path, records: await csvSample(path, SAMPLE) });
    } catch (error) {
      toast.error(errorMessage(error));
    }
  };

  return (
    <>
      <Button variant="outline" size="sm" disabled={loading !== null} onClick={() => void pick()}>
        <Upload data-icon="inline-start" />
        {t.import.button}
      </Button>
      {source && (
        <ImportDialog
          tab={{ ...tab, session }}
          table={table}
          source={source}
          close={() => setSource(null)}
        />
      )}
    </>
  );
}
