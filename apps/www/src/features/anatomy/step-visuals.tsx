import { Lock, Play } from "lucide-react";
import type { ReactNode } from "react";

import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Spinner } from "@dbee/ui/components/spinner";
import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { Redis } from "@dbee/ui/components/svgs/redis";

const keyword = "text-primary";

/** Sample rows. The same row shape the app grid draws. */
const rows = [
  ["10001", "Alice Johnson", "paid", "129.00"],
  ["10002", "Bob Smith", "paid", "249.00"],
  ["10004", "David Wilson", "pending", "89.00"],
];

function Connect() {
  return (
    <div className="flex flex-col gap-3 text-sm">
      <div className="flex items-center gap-3">
        <Postgresql className="size-5" aria-hidden />
        <span>shop_production</span>
        <Badge variant="outline">
          <Lock data-icon="inline-start" />
          Read-only
        </Badge>
      </div>
      <div className="flex items-center gap-3">
        <Redis className="size-5" aria-hidden />
        <span>cache</span>
      </div>
      <div className="flex gap-4 border-t pt-3 text-xs text-muted-foreground">
        <span className="flex items-center gap-1">
          <Lock className="size-3" />
          TLS
        </span>
        <span>SSH bastion.example.com</span>
      </div>
    </div>
  );
}

function Write() {
  return (
    <div className="relative font-mono text-sm leading-7">
      <div>
        <span className={keyword}>SELECT</span> o.id, o.status, o.total
      </div>
      <div>
        <span className={keyword}>FROM</span> orders o
      </div>
      <div>
        <span className={keyword}>WHERE</span> o.st
      </div>
      <ul className="mt-1 w-44 rounded-lg border bg-popover p-1 text-popover-foreground shadow-md">
        <li className="rounded-md bg-muted px-2 py-1">status</li>
        <li className="px-2 py-1">store_id</li>
      </ul>
    </div>
  );
}

function Run() {
  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center gap-2">
        <Button size="sm">
          <Play data-icon="inline-start" />
          Run
        </Button>
        <Button variant="ghost" size="sm">
          Commit
        </Button>
        <Button variant="ghost" size="sm">
          Rollback
        </Button>
        <Badge variant="secondary">
          <span className="size-1.5 rounded-full bg-primary" />
          In transaction
        </Badge>
      </div>
      <div className="flex items-center gap-2 text-xs text-muted-foreground">
        <Spinner />
        <Button variant="outline" size="xs">
          Cancel
        </Button>
      </div>
    </div>
  );
}

function Read() {
  return (
    <div className="flex flex-col gap-3">
      <div className="flex flex-wrap gap-2">
        <Badge variant="secondary">status = paid</Badge>
        <Badge variant="secondary">total &gt; 100</Badge>
      </div>
      <div className="font-mono text-xs">
        {rows.map((row) => (
          <div key={row[0]} className="flex border-b py-1.5">
            <span className="w-16 text-muted-foreground">{row[0]}</span>
            <span className="flex-1">{row[1]}</span>
            <span className="w-16">{row[2]}</span>
            <span className="w-14 text-right">{row[3]}</span>
          </div>
        ))}
      </div>
    </div>
  );
}

function Change() {
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-center gap-2 rounded-lg bg-primary/10 px-3 py-1 text-xs">
        <span className="size-2 shrink-0 rounded-full bg-primary" />
        <span>3 pending changes</span>
        <Button variant="ghost" size="xs" className="ml-auto">
          Preview SQL
        </Button>
        <Button variant="ghost" size="xs">
          Discard
        </Button>
        <Button size="xs">Commit</Button>
      </div>
      <div className="flex flex-col gap-2 rounded-xl border bg-popover p-4">
        <div className="font-heading text-base font-medium">Run this statement?</div>
        <p className="text-sm text-muted-foreground">It removes rows.</p>
        <pre className="rounded-lg bg-muted p-2 text-xs">DELETE FROM orders WHERE id = 10016</pre>
        <div className="flex justify-end gap-2">
          <Button variant="outline" size="sm">
            Cancel
          </Button>
          <Button variant="destructive" size="sm">
            Run
          </Button>
        </div>
      </div>
    </div>
  );
}

/** One small illustration per step, in the same order as the copy. */
export const stepVisuals: ReactNode[] = [
  <Connect key="connect" />,
  <Write key="write" />,
  <Run key="run" />,
  <Read key="read" />,
  <Change key="change" />,
];
