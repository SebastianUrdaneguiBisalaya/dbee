import { createContext, isValidElement, memo, use, useMemo, type ReactNode } from "react";
import ReactMarkdown, { type Components } from "react-markdown";
import remarkGfm from "remark-gfm";

import { CopyButton } from "#components/chat/copy";
import { InsertButton } from "#components/chat/insert";
import { OpenButton } from "#components/chat/open";
import { SqlCode } from "#components/chat/sql";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@dbee/ui/components/table";

import type { Dialect } from "../../ipc";
import { useMessages } from "../../stores/locale";

type Source = {
  thread: string;
  /** Identifies the text among those of the conversation. */
  block: string;
  /** Whether more text may come, so its SQL may be cut. */
  writing: boolean;
};

// The components of the text are shared by every answer, so they read it here.
const SourceContext = createContext<Source | null>(null);

function CodeBlock({
  children,
  dialect,
  start,
}: {
  children?: ReactNode;
  dialect: Dialect;
  /** Where it is in the text, which does not change as it grows. */
  start: number;
}) {
  const source = use(SourceContext);
  const t = useMessages().chat;
  const code = isValidElement<{ className?: string; children?: ReactNode }>(children)
    ? children.props
    : { children };
  const text = String(code.children ?? "").replace(/\n$/, "");
  const isSql = /language-(sql|postgres|mysql|sqlite|plpgsql)/i.test(code.className ?? "");
  return (
    <div className="flex items-start gap-2 rounded-lg border bg-muted/40 py-2 pr-1.5 pl-3">
      <div className="min-w-0 flex-1 overflow-x-auto py-0.5">
        {isSql ? (
          <SqlCode code={text} dialect={dialect} />
        ) : (
          <pre className="font-mono text-xs leading-relaxed">{text}</pre>
        )}
      </div>
      {isSql &&
        source &&
        [InsertButton, OpenButton].map((Action, index) => (
          <Action
            // oxlint-disable-next-line react/no-array-index-key
            key={index}
            thread={source.thread}
            block={`${source.block}:${start}`}
            sql={text}
            disabled={source.writing}
          />
        ))}
      <CopyButton text={text} label={t.copyCode} />
    </div>
  );
}

const heading = "font-heading font-semibold";

// Raw HTML is shown as text, which is what `react-markdown` does by default.
const components = (dialect: Dialect): Components => ({
  h1: ({ children }) => <h3 className={`${heading} text-base`}>{children}</h3>,
  h2: ({ children }) => <h3 className={`${heading} text-base`}>{children}</h3>,
  h3: ({ children }) => <h4 className={`${heading} text-sm`}>{children}</h4>,
  h4: ({ children }) => <h5 className={`${heading} text-sm`}>{children}</h5>,
  ul: ({ children }) => <ul className="list-disc space-y-1 pl-5">{children}</ul>,
  ol: ({ children, start }) => (
    <ol start={start} className="list-decimal space-y-1 pl-5">
      {children}
    </ol>
  ),
  blockquote: ({ children }) => (
    <blockquote className="border-l-2 pl-3 text-muted-foreground">{children}</blockquote>
  ),
  hr: () => <hr />,
  pre: ({ children, node }) => (
    <CodeBlock dialect={dialect} start={node?.position?.start.offset ?? 0}>
      {children}
    </CodeBlock>
  ),
  code: ({ children }) => (
    <code className="rounded bg-muted px-1 py-0.5 font-mono text-[0.85em] break-words">
      {children}
    </code>
  ),
  // Following it would replace the app, so its address is shown instead.
  a: ({ children, href }) => (
    <span>
      {children}
      {href && href !== children && (
        <span className="break-all text-muted-foreground"> ({href})</span>
      )}
    </span>
  ),
  // Loading it would tell its server that the answer was read.
  img: ({ alt }) => <span className="text-muted-foreground">[{alt}]</span>,
  table: ({ children }) => (
    <div className="overflow-hidden rounded-lg border">
      <Table>{children}</Table>
    </div>
  ),
  thead: ({ children }) => <TableHeader>{children}</TableHeader>,
  tbody: ({ children }) => <TableBody>{children}</TableBody>,
  tr: ({ children }) => <TableRow>{children}</TableRow>,
  th: ({ children }) => <TableHead>{children}</TableHead>,
  td: ({ children }) => <TableCell>{children}</TableCell>,
});

// The same object each time, or every block would be created again.
const styles: Record<Dialect, Components> = {
  postgres: components("postgres"),
  mysql: components("mysql"),
  sqlite: components("sqlite"),
};
const plugins = [remarkGfm];

/** The text of an answer. It cannot load or open anything. */
export const Markdown = memo(function Markdown({
  text,
  dialect,
  thread,
  block,
  writing,
}: {
  text: string;
  dialect: Dialect;
} & Source) {
  const source = useMemo(() => ({ thread, block, writing }), [thread, block, writing]);
  return (
    <div className="flex min-w-0 flex-col gap-3 text-sm leading-relaxed break-words select-text">
      <SourceContext value={source}>
        <ReactMarkdown remarkPlugins={plugins} components={styles[dialect]}>
          {text}
        </ReactMarkdown>
      </SourceContext>
    </div>
  );
});
