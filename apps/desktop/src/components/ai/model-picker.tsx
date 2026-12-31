import { useState } from "react";

import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";

import type { AiModel } from "../../ipc";
import { useMessages } from "../../stores/locale";

/** Chooses a model: the recommended ones first, and the rest on request. */
export function ModelPicker({
  models,
  selected,
  onSelect,
}: {
  models: AiModel[];
  /** The model in use, if it is one of this provider. */
  selected: string | null;
  onSelect: (model: string) => void;
}) {
  const [search, setSearch] = useState("");
  const [expanded, setExpanded] = useState(false);
  const t = useMessages().ai;
  const recommended = models.filter((model) => model.recommended);
  const others = models.filter((model) => !model.recommended);
  // The one in use is never hidden.
  const inUse = others.some(({ id }) => id === selected);
  const all = expanded || search !== "" || recommended.length === 0 || inUse;

  const item = ({ id, name }: AiModel) => (
    <CommandItem
      key={id}
      value={`${name} ${id}`}
      data-checked={id === selected}
      onSelect={() => onSelect(id)}
    >
      <span className="truncate">{name}</span>
      {id === selected && <span className="sr-only">{t.inUse}</span>}
    </CommandItem>
  );

  return (
    <Command label={t.model} className="h-auto border">
      <CommandInput value={search} onValueChange={setSearch} placeholder={t.search} />
      <CommandList className="max-h-56">
        <CommandEmpty>{t.noModels}</CommandEmpty>
        {recommended.length > 0 && (
          <CommandGroup heading={t.recommended}>{recommended.map(item)}</CommandGroup>
        )}
        {others.length > 0 &&
          (all ? (
            <CommandGroup heading={t.others}>{others.map(item)}</CommandGroup>
          ) : (
            <CommandGroup>
              <CommandItem value="show all" onSelect={() => setExpanded(true)}>
                {t.showAll(others.length)}
              </CommandItem>
            </CommandGroup>
          ))}
      </CommandList>
    </Command>
  );
}
