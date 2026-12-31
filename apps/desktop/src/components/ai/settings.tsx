import { Check } from "lucide-react";
import { useState } from "react";

import { ModelPicker } from "#components/ai/model-picker";
import { Spinner } from "#components/spinner";
import { keyPages, providerNames, providers } from "#lib/ai";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Field, FieldDescription, FieldLabel } from "@dbee/ui/components/field";
import { Input } from "@dbee/ui/components/input";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import { useAi } from "../../stores/ai";
import { useMessages } from "../../stores/locale";

/** Configures the AI providers and the model in use. */
export function AiSettingsDialog() {
  const { provider, configured, choice, models, busy, error } = useAi();
  const { select, load, remove, choose, close } = useAi();
  const t = useMessages();
  const saved = configured?.includes(provider) ?? false;
  const listed = saved ? models[provider] : undefined;

  return (
    <Dialog open onOpenChange={(open) => !open && close()}>
      <DialogContent closeLabel={t.common.close} className="flex max-h-[90vh] flex-col sm:max-w-md">
        <DialogHeader>
          <DialogTitle>{t.ai.title}</DialogTitle>
          <DialogDescription>{t.ai.description}</DialogDescription>
        </DialogHeader>
        <DialogBody className="flex flex-col gap-4">
          <p className="text-sm text-muted-foreground">{`${t.ai.sent} ${t.ai.rows}`}</p>
          <ToggleGroup
            aria-label={t.ai.provider}
            variant="outline"
            value={[provider]}
            onValueChange={([value]) => {
              const next = providers.find((candidate) => candidate === value);
              if (next) select(next);
            }}
          >
            {providers.map((candidate) => (
              <ToggleGroupItem key={candidate} value={candidate}>
                {providerNames[candidate]}
                {configured?.includes(candidate) && (
                  <>
                    <Check aria-hidden className="size-3.5" />
                    <span className="sr-only">{t.ai.configured}</span>
                  </>
                )}
              </ToggleGroupItem>
            ))}
          </ToggleGroup>
          {/* What was typed for one provider must not reach another. */}
          <KeyForm key={provider} saved={saved} />
          {busy && (
            <output className="flex items-center gap-2 text-sm">
              <Spinner />
              {t.ai.connecting}
            </output>
          )}
          {error && (
            <p role="alert" className="text-sm text-destructive select-text">
              {error}
            </p>
          )}
          {listed && (
            <div className="flex flex-col gap-2">
              <p className="text-sm font-medium">{t.ai.model}</p>
              <ModelPicker
                key={provider}
                models={listed}
                selected={choice?.provider === provider ? choice.model : null}
                onSelect={(model) => void choose(model)}
              />
            </div>
          )}
          {choice && (
            <p className="text-xs text-muted-foreground select-text">
              {t.ai.current(choice.model, providerNames[choice.provider])}
            </p>
          )}
        </DialogBody>
        <DialogFooter>
          {saved && (
            <>
              <Button variant="outline" disabled={busy !== null} onClick={() => void remove()}>
                {t.ai.remove}
              </Button>
              <Button variant="outline" disabled={busy !== null} onClick={() => void load()}>
                {t.ai.test}
              </Button>
            </>
          )}
          <Button variant="outline" onClick={close}>
            {t.common.close}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}

function KeyForm({ saved }: { saved: boolean }) {
  const { provider, configured, busy, save } = useAi();
  const [key, setKey] = useState("");
  const t = useMessages();

  const submit = async () => {
    // Kept if it was not saved, to be corrected.
    if (await save(key)) setKey("");
  };

  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void submit();
      }}
    >
      <Field>
        <FieldLabel htmlFor="ai-key">{t.ai.key(providerNames[provider])}</FieldLabel>
        <div className="flex gap-2">
          <Input
            id="ai-key"
            type="password"
            autoComplete="off"
            autoCapitalize="off"
            spellCheck={false}
            placeholder={saved ? t.ai.replace : undefined}
            value={key}
            onChange={(event) => setKey(event.target.value)}
          />
          <Button
            type="submit"
            disabled={configured === null || busy !== null || key.trim() === ""}
          >
            {t.common.save}
          </Button>
        </div>
        <FieldDescription className="select-text">
          {t.ai.createKey(keyPages[provider])}
        </FieldDescription>
      </Field>
    </form>
  );
}
