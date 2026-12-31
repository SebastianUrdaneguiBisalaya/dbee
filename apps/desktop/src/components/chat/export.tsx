import { Download } from "lucide-react";
import { useState } from "react";

import { Spinner } from "#components/spinner";
import { errorMessage } from "#lib/errors";
import { fileName, toPng, toSvg, type Picture } from "#lib/image";
import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import { toast } from "@dbee/ui/components/sonner";

import { saveImage, type ExportFormat } from "../../ipc";
import { useMessages } from "../../stores/locale";

/** Saves or copies what a result shows, and exports all of its rows. */
export function ExportMenu({
  title,
  kind,
  note,
  picture,
  onExport,
}: {
  title: string | null;
  kind: "chart" | "table";
  /** What the image leaves out, if anything. */
  note: string | null;
  /** Draws the image of what is shown. */
  picture: () => Picture;
  /** Null while the rows cannot be exported. */
  onExport: ((format: ExportFormat) => void) | null;
}) {
  const t = useMessages();
  const c = t.chat;
  const [busy, setBusy] = useState(false);

  const attempt = async (action: () => Promise<string | null>) => {
    setBusy(true);
    try {
      const done = await action();
      if (done) toast.success(done);
    } catch (error) {
      toast.error(c.imageFailed, { description: errorMessage(error) });
    } finally {
      setBusy(false);
    }
  };

  const save = (format: "svg" | "png") =>
    attempt(async () => {
      const drawn = picture();
      const bytes =
        format === "svg"
          ? new TextEncoder().encode(await toSvg(drawn))
          : new Uint8Array(await (await toPng(drawn)).arrayBuffer());
      return (await saveImage(fileName(title) ?? kind, format, bytes)) ? c.imageSaved : null;
    });

  const copy = () =>
    attempt(async () => {
      // WebKit only copies during the click, so it gets the image as a promise.
      const image = new ClipboardItem({ "image/png": toPng(picture()) });
      await navigator.clipboard.write([image]);
      return t.common.copied;
    });

  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <Button
            variant="ghost"
            size="icon-sm"
            disabled={busy}
            aria-label={t.tabs.export.label}
            title={t.tabs.export.label}
          />
        }
      >
        {busy ? <Spinner /> : <Download />}
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end" className="min-w-48">
        <DropdownMenuGroup>
          {note && <DropdownMenuLabel>{c.imageOf(note)}</DropdownMenuLabel>}
          <DropdownMenuItem onClick={() => void copy()}>{c.copyImage}</DropdownMenuItem>
          <DropdownMenuItem onClick={() => void save("svg")}>{c.saveAs("SVG")}</DropdownMenuItem>
          <DropdownMenuItem onClick={() => void save("png")}>{c.saveAs("PNG")}</DropdownMenuItem>
        </DropdownMenuGroup>
        <DropdownMenuSeparator />
        <DropdownMenuGroup>
          <DropdownMenuLabel>{c.allRows}</DropdownMenuLabel>
          <DropdownMenuItem disabled={!onExport} onClick={() => onExport?.("csv")}>
            {c.saveAs("CSV")}
          </DropdownMenuItem>
          <DropdownMenuItem disabled={!onExport} onClick={() => onExport?.("json")}>
            {c.saveAs("JSON")}
          </DropdownMenuItem>
        </DropdownMenuGroup>
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
