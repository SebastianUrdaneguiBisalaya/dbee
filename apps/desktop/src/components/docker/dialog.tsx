import { FormProvider, useController, useForm, useWatch } from "react-hook-form";

import { DatabaseIcon, databaseNames } from "#components/connections/database-icon";
import { SwitchField, TextField } from "#components/connections/fields";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@dbee/ui/components/alert-dialog";
import { Button } from "@dbee/ui/components/button";
import {
  Dialog,
  DialogBody,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@dbee/ui/components/dialog";
import { Field, FieldDescription, FieldGroup, FieldLabel } from "@dbee/ui/components/field";
import { Spinner } from "@dbee/ui/components/spinner";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";

import type { Engine } from "../../ipc";
import { useDocker } from "../../stores/docker";
import { useMessages } from "../../stores/locale";

const engines: Engine[] = ["postgres", "mysql", "redis"];

const passwordModes = ["generate", "own"] as const;

type Values = {
  engine: Engine;
  name: string;
  passwordMode: (typeof passwordModes)[number];
  password: string;
  keepData: boolean;
};

const defaultValues: Values = {
  engine: "postgres",
  name: "",
  passwordMode: "generate",
  password: "",
  keepData: true,
};

/** Creates a database in a Docker container, open while the store says so. */
export function NewDatabaseDialog() {
  const { detection, busy, stage, error, create, cancel, close } = useDocker();
  const { detect, pickPath, detectAutomatically } = useDocker();
  // Kept here so that what was typed survives a failed or cancelled attempt.
  const form = useForm<Values>({ defaultValues });
  const t = useMessages();
  const d = t.docker;
  const ready = detection?.status === "ready";

  const submit = form.handleSubmit(({ engine, name, passwordMode, password, keepData }) =>
    create({
      engine,
      name,
      keepData,
      password:
        passwordMode === "own" ? { action: "own", value: password } : { action: "generate" },
    }),
  );

  return (
    // A creation is only stopped with its button, not by a stray key or click.
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && !stage && close()}>
      <DialogContent className="flex max-h-[90vh] flex-col sm:max-w-md" showCloseButton={!stage}>
        <DialogHeader>
          <DialogTitle>{d.title}</DialogTitle>
        </DialogHeader>
        <FormProvider {...form}>
          <form
            onSubmit={(event) => void submit(event)}
            noValidate
            className="flex min-h-0 flex-col gap-4"
          >
            <DialogBody className="flex flex-col gap-4">
              {ready && <Fields disabled={busy !== null} />}
              {!detection && busy && (
                <output className="flex items-center gap-2">
                  <Spinner />
                  {d.looking}
                </output>
              )}
              {detection?.status === "notFound" && <p>{d.notFound}</p>}
              {detection?.status === "notRunning" && <p>{d.notRunning}</p>}
              {stage && (
                <output className="flex items-center gap-2">
                  <Spinner />
                  {d.stages[stage]}
                </output>
              )}
              {error && <p className="text-destructive select-text">{error}</p>}
            </DialogBody>
            <DialogFooter>
              {stage ? (
                <Button type="button" variant="outline" onClick={cancel}>
                  {t.common.cancel}
                </Button>
              ) : (
                <>
                  <Button type="button" variant="outline" onClick={close}>
                    {t.common.close}
                  </Button>
                  {detection?.status === "notFound" && (
                    <>
                      <Button
                        type="button"
                        variant="outline"
                        disabled={busy !== null}
                        onClick={() => void detectAutomatically()}
                      >
                        {d.automatic}
                      </Button>
                      <Button
                        type="button"
                        disabled={busy !== null}
                        onClick={() => void pickPath()}
                      >
                        {d.choose}
                      </Button>
                    </>
                  )}
                  {(detection?.status === "notRunning" || (!detection && !busy)) && (
                    <Button type="button" onClick={() => void detect()}>
                      {t.common.retry}
                    </Button>
                  )}
                  {ready && <Button type="submit">{d.create}</Button>}
                </>
              )}
            </DialogFooter>
          </form>
        </FormProvider>
        <PullDialog />
      </DialogContent>
    </Dialog>
  );
}

function Fields({ disabled }: { disabled: boolean }) {
  const t = useMessages();
  const d = t.docker;
  const f = t.connections.form;

  return (
    <fieldset disabled={disabled}>
      <FieldGroup>
        <EnginePicker />
        <TextField<Values> name="name" label={f.name} required />
        <PasswordPicker />
        <SwitchField<Values> name="keepData" label={d.keepData} />
      </FieldGroup>
    </fieldset>
  );
}

function EnginePicker() {
  const { field } = useController<Values, "engine">({ name: "engine" });
  const t = useMessages().connections.form;

  return (
    <ToggleGroup
      aria-label={t.kind}
      variant="outline"
      value={[field.value]}
      onValueChange={([value]) => {
        const engine = engines.find((candidate) => candidate === value);
        if (engine) field.onChange(engine);
      }}
    >
      {engines.map((engine) => (
        <ToggleGroupItem key={engine} value={engine}>
          <DatabaseIcon kind={engine} className="size-4" />
          {databaseNames[engine]}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

function PasswordPicker() {
  const { field } = useController<Values, "passwordMode">({ name: "passwordMode" });
  const engine = useWatch<Values, "engine">({ name: "engine" });
  const d = useMessages().docker;

  return (
    <>
      <Field>
        <FieldLabel>{d.password}</FieldLabel>
        <ToggleGroup
          aria-label={d.password}
          variant="outline"
          value={[field.value]}
          onValueChange={([value]) => {
            const mode = passwordModes.find((candidate) => candidate === value);
            if (mode) field.onChange(mode);
          }}
        >
          {passwordModes.map((mode) => (
            <ToggleGroupItem key={mode} value={mode}>
              {d[mode]}
            </ToggleGroupItem>
          ))}
        </ToggleGroup>
      </Field>
      {field.value === "own" && (
        <>
          <TextField<Values>
            name="password"
            label={d.password}
            type="password"
            autoComplete="new-password"
            required
          />
          {engine === "mysql" && <FieldDescription>{d.mysqlPassword}</FieldDescription>}
        </>
      )}
    </>
  );
}

function PullDialog() {
  const pending = useDocker((state) => state.pending);
  const confirmPull = useDocker((state) => state.confirmPull);
  const t = useMessages();
  const p = t.docker.pull;
  if (!pending) return null;

  return (
    <AlertDialog open onOpenChange={(open) => !open && useDocker.setState({ pending: null })}>
      <AlertDialogContent>
        <AlertDialogHeader>
          <AlertDialogTitle>{p.title}</AlertDialogTitle>
        </AlertDialogHeader>
        <AlertDialogDescription>{p.body(pending.image)}</AlertDialogDescription>
        <AlertDialogFooter>
          <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
          <AlertDialogAction onClick={() => void confirmPull()}>{p.download}</AlertDialogAction>
        </AlertDialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}
