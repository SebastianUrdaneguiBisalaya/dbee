import { ChevronRight, KeyRound, Link } from "lucide-react";
import { useEffect, type ReactNode } from "react";

import { fullName, Structure } from "#components/schema/structure";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "@dbee/ui/components/collapsible";
import { Skeleton } from "@dbee/ui/components/skeleton";

import { useMessages } from "../../stores/locale";
import { useTabs, type Details, type Tab } from "../../stores/tabs";

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <Collapsible defaultOpen>
      <CollapsibleTrigger className="group/section flex w-full items-center gap-1 px-3 py-1 text-xs font-medium text-muted-foreground hover:text-foreground">
        <ChevronRight className="size-3.5 transition-transform group-data-[panel-open]/section:rotate-90" />
        {title}
      </CollapsibleTrigger>
      <CollapsibleContent className="pb-1">{children}</CollapsibleContent>
    </Collapsible>
  );
}

const line = "flex items-center gap-2 px-3 py-0.5 text-xs";

function Summary({ comment, columns, indexes, foreignKeys, referencingKeys }: Details) {
  const keyed = new Set(foreignKeys.flatMap((key) => key.columns));
  const t = useMessages().schema.structure;
  return (
    <>
      {comment && (
        <p className="line-clamp-3 px-3 pb-1 text-xs select-text" title={comment}>
          {comment}
        </p>
      )}
      <Section title={t.columns(columns.length)}>
        {columns.map((column) => {
          const Icon =
            column.primaryKeyPosition !== null ? KeyRound : keyed.has(column.name) ? Link : null;
          return (
            <div
              key={column.name}
              className={line}
              title={column.comment ?? column.default ?? undefined}
            >
              <span className="flex size-3.5 shrink-0 items-center text-muted-foreground">
                {Icon && <Icon className="size-3.5" />}
              </span>
              <span className="truncate select-text">{column.name}</span>
              <span className="ml-auto shrink-0 truncate text-muted-foreground">
                {column.typeName}
                {!column.nullable && " not null"}
              </span>
            </div>
          );
        })}
      </Section>
      <Section title={t.indexes(indexes.length)}>
        {indexes.map((index) => (
          <div key={index.name} className={line} title={index.columns.join(", ")}>
            <span className="truncate select-text">{index.name}</span>
            <span className="ml-auto shrink-0 text-muted-foreground">
              {index.primary ? t.primaryShort : index.unique ? t.uniqueShort : ""}
            </span>
          </div>
        ))}
      </Section>
      <Section title={t.relations(foreignKeys.length + referencingKeys.length)}>
        {foreignKeys.map((key) => (
          <div key={JSON.stringify(key)} className={line}>
            <span className="truncate select-text">
              {key.columns.join(", ")} → {fullName(key.referencedTable)}
            </span>
          </div>
        ))}
        {referencingKeys.map((key) => (
          <div key={JSON.stringify(key)} className={line}>
            <span className="truncate select-text">
              {fullName(key.table)} ({key.columns.join(", ")}) →
            </span>
          </div>
        ))}
      </Section>
    </>
  );
}

// Widths vary so the placeholder reads as a list, not a block.
const placeholders = [
  ["w-16", "w-20"],
  ["w-24", "w-14"],
  ["w-20", "w-24"],
  ["w-14", "w-16"],
];

// Columns, indexes and relations, with as many lines as a small table.
const sections = [
  ["columns", 4],
  ["indexes", 1],
  ["relations", 2],
] as const;

/** The shape of the summary while the structure loads. */
function SummarySkeleton() {
  const t = useMessages().schema.structure;
  return (
    <output aria-label={t.loading} className="flex flex-col gap-3 px-3 py-1">
      {sections.map(([section, count]) => (
        <div key={section} className="flex flex-col gap-2">
          <Skeleton className="h-3 w-20" />
          {placeholders.slice(0, count).map(([name, type]) => (
            <div key={name} className="flex items-center gap-2 pl-4">
              <Skeleton className={`h-3 ${name}`} />
              <Skeleton className={`ml-auto h-3 ${type}`} />
            </div>
          ))}
        </div>
      ))}
    </output>
  );
}

/** Columns, indexes and relations of the table of the active tab. */
export function StructurePanel({ tab }: { tab: Tab }) {
  const describe = useTabs((state) => state.describe);
  const { id, table, session, structure } = tab;
  const t = useMessages().schema.structure;
  // The same structure the Structure view of the tab shows, read once.
  useEffect(() => {
    if (table && session && !structure) void describe(id);
  }, [table, session, structure, describe, id]);
  if (!table) return null;

  return (
    <section aria-label={t.title} className="flex max-h-[45%] min-h-0 flex-col border-t">
      <h2 className="px-3 pt-2 text-sm font-medium">{t.title}</h2>
      {/* `truncate` hides overflow, so without `shrink-0` a tall summary squashes the name. */}
      <p
        className="shrink-0 truncate px-3 pb-1 text-xs text-muted-foreground"
        title={fullName(table)}
      >
        {table.name}
      </p>
      <div className="min-h-0 overflow-auto pb-2">
        {!structure || structure.status === "loading" ? (
          <SummarySkeleton />
        ) : structure.status === "ready" ? (
          <Summary {...structure.data} />
        ) : (
          <Structure structure={structure} retry={() => void describe(id)} />
        )}
      </div>
    </section>
  );
}
