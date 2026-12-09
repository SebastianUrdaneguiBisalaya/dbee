import { ListFilter, Plus, X } from "lucide-react";
import { useState, type ReactNode } from "react";

import { SortMenu } from "#components/tabs/sort";
import { Badge } from "@dbee/ui/components/badge";
import { Button } from "@dbee/ui/components/button";
import { Input } from "@dbee/ui/components/input";
import { Popover, PopoverContent, PopoverTrigger } from "@dbee/ui/components/popover";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { Separator } from "@dbee/ui/components/separator";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { Column, Condition, Filter, Value } from "../../ipc";
import { useTabs, type Tab } from "../../stores/tabs";

type Operator = Condition["operator"];

const operators: { value: Operator; label: string }[] = [
  { value: "equals", label: "=" },
  { value: "notEquals", label: "≠" },
  { value: "lessThan", label: "<" },
  { value: "lessOrEqual", label: "≤" },
  { value: "greaterThan", label: ">" },
  { value: "greaterOrEqual", label: "≥" },
  { value: "contains", label: "contains" },
  { value: "startsWith", label: "starts with" },
  { value: "endsWith", label: "ends with" },
  { value: "in", label: "in" },
  { value: "isNull", label: "is null" },
  { value: "isNotNull", label: "is not null" },
];

const takesNoValue = (operator: Operator) => operator === "isNull" || operator === "isNotNull";

// Sent as text: the database converts it to the type of the column.
const textValue = (value: string): Value => ({ type: "text", value });

const toCondition = (operator: Operator, input: string): Condition => {
  switch (operator) {
    case "isNull":
    case "isNotNull":
      return { operator };
    case "contains":
    case "startsWith":
    case "endsWith":
      return { operator, operand: input };
    case "in":
      return { operator, operand: input.split(",").map((item) => textValue(item.trim())) };
    default:
      return { operator, operand: textValue(input) };
  }
};

const shown = (value: string | Value) =>
  typeof value === "string" ? value : "value" in value ? String(value.value) : "NULL";

const describe = ({ column, condition }: Filter) => {
  const label = operators.find(({ value }) => value === condition.operator)?.label;
  if (!("operand" in condition)) return `${column} ${label}`;
  const { operand } = condition;
  const text = Array.isArray(operand) ? operand.map(shown).join(", ") : shown(operand);
  return `${column} ${label} ${text}`;
};

function AddFilter({ columns, add }: { columns: Column[]; add: (filter: Filter) => void }) {
  const [open, setOpen] = useState(false);
  const [column, setColumn] = useState("");
  const [operator, setOperator] = useState<Operator>("equals");
  const [input, setInput] = useState("");
  // The first column until another one is chosen.
  const chosen = column || (columns[0]?.name ?? "");
  const items = columns.map(({ name }) => ({ value: name, label: name }));

  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger render={<Button variant="outline" size="sm" />}>
        <Plus data-icon="inline-start" />
        Add filter
      </PopoverTrigger>
      <PopoverContent align="start">
        <form
          className="flex flex-col gap-2"
          onSubmit={(event) => {
            event.preventDefault();
            add({ column: chosen, condition: toCondition(operator, input) });
            setInput("");
            setOpen(false);
          }}
        >
          <Select items={items} value={chosen} onValueChange={(next) => setColumn(next ?? "")}>
            <SelectTrigger aria-label="Column" className="w-full">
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
          <Select
            items={operators}
            value={operator}
            onValueChange={(next) => next && setOperator(next)}
          >
            <SelectTrigger aria-label="Operator" className="w-full">
              <SelectValue />
            </SelectTrigger>
            <SelectContent>
              {operators.map(({ value, label }) => (
                <SelectItem key={value} value={value}>
                  {label}
                </SelectItem>
              ))}
            </SelectContent>
          </Select>
          {!takesNoValue(operator) && (
            <Input
              aria-label="Value"
              placeholder={operator === "in" ? "Values separated by commas" : "Value"}
              value={input}
              onChange={(event) => setInput(event.target.value)}
            />
          )}
          <Button type="submit" size="sm">
            Add filter
          </Button>
        </form>
      </PopoverContent>
    </Popover>
  );
}

/**
 * The filters of a tab as removable chips, its sort, and `actions` at the end
 * (export and import).
 */
export function Filters({ tab, actions }: { tab: Tab; actions?: ReactNode }) {
  const refine = useTabs((state) => state.refine);
  const { id, page, query, session } = tab;
  const { filters, mode } = query;
  if (!session || !page) return null;

  return (
    <div className="flex shrink-0 flex-wrap items-center gap-2 border-b px-3 py-1.5">
      <ListFilter aria-hidden className="size-4 text-muted-foreground" />
      {filters.map((filter) => {
        const label = describe(filter);
        return (
          <Badge key={JSON.stringify(filter)} variant="outline" className="h-7 max-w-64">
            <span className="truncate" title={label}>
              {label}
            </span>
            <button
              type="button"
              aria-label={`Remove filter ${label}`}
              onClick={() =>
                void refine(id, { filters: filters.filter((other) => other !== filter) })
              }
            >
              <X className="size-3" />
            </button>
          </Badge>
        );
      })}
      {filters.length > 1 && (
        <ToggleGroup
          size="sm"
          variant="outline"
          aria-label="Match"
          value={[mode]}
          onValueChange={([next]) => {
            if (next === "all" || next === "any") void refine(id, { mode: next });
          }}
        >
          <ToggleGroupItem value="all">Match all</ToggleGroupItem>
          <ToggleGroupItem value="any">any</ToggleGroupItem>
        </ToggleGroup>
      )}
      <AddFilter
        columns={page.columns}
        add={(filter) => {
          const repeated = filters.some(
            (other) => JSON.stringify(other) === JSON.stringify(filter),
          );
          if (!repeated) void refine(id, { filters: [...filters, filter] });
        }}
      />
      <Separator orientation="vertical" className="h-4" />
      <SortMenu
        columns={page.columns}
        sort={query.sort}
        onChange={(sort) => void refine(id, { sort })}
      />
      {actions && <div className="ml-auto flex items-center gap-2">{actions}</div>}
    </div>
  );
}
