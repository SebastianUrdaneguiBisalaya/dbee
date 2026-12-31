import { ChevronDown, Settings2 } from "lucide-react";
import { useState } from "react";

import { Spinner } from "#components/spinner";
import { providerNames, providers } from "#lib/ai";
import {
  Command,
  CommandEmpty,
  CommandGroup,
  CommandInput,
  CommandItem,
  CommandList,
} from "@dbee/ui/components/command";
import { InputGroupButton } from "@dbee/ui/components/input-group";
import { Popover, PopoverContent, PopoverTrigger } from "@dbee/ui/components/popover";

import { useAi } from "../../stores/ai";
import { useMessages } from "../../stores/locale";

/** The model in use, and those of every configured provider to change it. */
export function ModelMenu() {
  const { configured, choice, models, failures } = useAi();
  const [open, setOpen] = useState(false);
  const [search, setSearch] = useState("");
  const t = useMessages();
  const known = choice && models[choice.provider]?.find(({ id }) => id === choice.model);
  const name = known?.name ?? choice?.model ?? t.chat.chooseModel;

  const show = (next: boolean) => {
    setOpen(next);
    setSearch("");
    if (next) void useAi.getState().loadModels();
  };

  return (
    <Popover open={open} onOpenChange={show}>
      <PopoverTrigger
        render={
          <InputGroupButton
            className="min-w-0 shrink font-normal"
            aria-label={`${t.ai.model}: ${name}`}
            title={choice ? `${name} · ${providerNames[choice.provider]}` : name}
          />
        }
      >
        <span className="truncate">{name}</span>
        <ChevronDown />
      </PopoverTrigger>
      <PopoverContent side="top" align="start" className="w-80 p-0">
        <Command label={t.ai.model}>
          <CommandInput value={search} onValueChange={setSearch} placeholder={t.ai.search} />
          <CommandList className="max-h-72">
            <CommandEmpty>{t.ai.noModels}</CommandEmpty>
            {providers
              .filter((provider) => configured?.includes(provider))
              .map((provider) => {
                const all = models[provider];
                const recommended = all?.filter((model) => model.recommended) ?? [];
                // The rest appear when they are searched, and the one in use always.
                const shown =
                  search !== "" || recommended.length === 0
                    ? (all ?? [])
                    : (all ?? []).filter(
                        (model) =>
                          model.recommended ||
                          (choice?.provider === provider && choice.model === model.id),
                      );
                return (
                  <CommandGroup key={provider} heading={providerNames[provider]}>
                    {shown.map((model) => {
                      const inUse = choice?.provider === provider && choice.model === model.id;
                      return (
                        <CommandItem
                          key={model.id}
                          value={`${providerNames[provider]} ${model.name} ${model.id}`}
                          data-checked={inUse}
                          onSelect={() => {
                            show(false);
                            void useAi.getState().choose(model.id, provider);
                          }}
                        >
                          <span className="truncate">{model.name}</span>
                          {inUse && <span className="sr-only">{t.ai.inUse}</span>}
                        </CommandItem>
                      );
                    })}
                    {!all && (
                      <CommandItem disabled value={provider}>
                        {failures[provider] ?? <Spinner />}
                      </CommandItem>
                    )}
                  </CommandGroup>
                );
              })}
            <CommandGroup forceMount>
              <CommandItem
                forceMount
                onSelect={() => {
                  show(false);
                  void useAi.getState().show();
                }}
              >
                <Settings2 />
                {t.chat.configure}
              </CommandItem>
            </CommandGroup>
          </CommandList>
        </Command>
      </PopoverContent>
    </Popover>
  );
}
