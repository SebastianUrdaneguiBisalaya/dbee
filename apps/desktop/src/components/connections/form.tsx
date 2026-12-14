import { useEffect, useState } from "react";
import { FormProvider, useController, useForm, useFormContext, useWatch } from "react-hook-form";

import { DatabaseIcon, databaseNames } from "#components/connections/database-icon";
import {
  FileField,
  NumberField,
  SecretField,
  SwitchField,
  TextField,
} from "#components/connections/fields";
import { colorClasses, environmentColors } from "#lib/colors";
import {
  defaultPorts,
  emptyValues,
  toRequest,
  toValues,
  type FormValues,
} from "#lib/connection-form";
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
import { Field, FieldGroup, FieldLabel } from "@dbee/ui/components/field";
import { Input } from "@dbee/ui/components/input";
import {
  Select,
  SelectContent,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@dbee/ui/components/select";
import { Spinner } from "@dbee/ui/components/spinner";
import { ToggleGroup, ToggleGroupItem } from "@dbee/ui/components/toggle-group";
import { cn } from "@dbee/ui/lib/utils";

import {
  cancelOperation,
  importConnection,
  saveConnection,
  savedSecrets,
  testConnection,
  type Connection,
  type Environment,
  type EnvironmentColor,
  type SavedSecrets,
  type TlsMode,
} from "../../ipc";
import { useConnections } from "../../stores/connections";
import { withHostKey } from "../../stores/host-key";
import { useMessages } from "../../stores/locale";
import { useTabs } from "../../stores/tabs";

const kinds = ["postgres", "mysql", "sqlite", "redis"] as const;

const tlsModes: TlsMode[] = ["disable", "prefer", "require", "verify-full"];

const closeDialog = () => useConnections.setState({ editing: null });

/** Dialog to create or edit a connection, open while the store says so. */
export function ConnectionDialog() {
  const editing = useConnections((state) => state.editing);
  // Opened to create one: still true once a URL import turns it into an edit.
  const [fresh, setFresh] = useState(false);
  if (editing === "new" && !fresh) setFresh(true);
  if (editing === null && fresh) setFresh(false);
  const t = useMessages().connections.form;
  const closeLabel = useMessages().common.close;
  if (!editing) return null;
  const connection = editing === "new" ? null : editing;

  return (
    // An accidental click outside must not discard what was typed.
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && closeDialog()}>
      <DialogContent closeLabel={closeLabel} className="flex max-h-[90vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{connection ? t.editTitle : t.newTitle}</DialogTitle>
        </DialogHeader>
        <ConnectionForm
          key={connection?.id ?? "new"}
          connection={connection}
          fresh={fresh}
          close={closeDialog}
        />
      </DialogContent>
    </Dialog>
  );
}

// The URL is saved at once, so its password never comes back to the interface.
function UrlImport() {
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
  const t = useMessages().connections.form;
  const importUrl = async () => {
    try {
      const connection = await importConnection(url);
      await useConnections.getState().saved(connection);
      useConnections.setState({ editing: connection });
    } catch (failure) {
      setError(errorMessage(failure));
    }
  };

  return (
    <Field>
      <FieldLabel htmlFor="url">{t.importUrl}</FieldLabel>
      <div className="flex gap-2">
        <Input
          id="url"
          // It may hold a password.
          type="password"
          autoComplete="off"
          placeholder={t.urlPlaceholder}
          value={url}
          onChange={(event) => setUrl(event.target.value)}
          // Enter would otherwise save the form around it.
          onKeyDown={(event) => {
            if (event.key !== "Enter") return;
            event.preventDefault();
            if (url) void importUrl();
          }}
        />
        <Button type="button" variant="outline" disabled={!url} onClick={() => void importUrl()}>
          {t.import}
        </Button>
      </div>
      {error && <p className="text-sm text-destructive">{error}</p>}
    </Field>
  );
}

type Status = { type: "success" | "error"; message: string } | null;

function ConnectionForm({
  connection,
  fresh,
  close,
}: {
  connection: Connection | null;
  /** Whether it is a new connection, so it opens once saved. */
  fresh: boolean;
  close: () => void;
}) {
  const form = useForm<FormValues>({
    defaultValues: connection ? toValues(connection) : emptyValues,
  });
  const [secrets, setSecrets] = useState<SavedSecrets>({ password: false, ssh: false });
  const [status, setStatus] = useState<Status>(null);
  const [testing, setTesting] = useState<string | null>(null);
  const id = connection?.id ?? null;
  const t = useMessages();
  const f = t.connections.form;

  useEffect(() => {
    if (!id) return;
    savedSecrets(id)
      .then(setSecrets)
      .catch((error: unknown) => setStatus({ type: "error", message: errorMessage(error) }));
  }, [id]);

  const store = async (values: FormValues) => {
    try {
      const saved = await saveConnection({ id, ...toRequest(values) });
      await useConnections.getState().saved(saved);
      close();
      // Straight into a connection just created.
      if (fresh) void useConnections.getState().open(saved.id);
    } catch (error) {
      setStatus({ type: "error", message: errorMessage(error) });
    }
  };

  // Saving reopens the connection, which closes its tabs.
  const save = form.handleSubmit((values) => {
    useTabs.getState().guard(
      (tab) => tab.connection === id,
      () => void store(values),
    );
  });

  const test = form.handleSubmit(async (values) => {
    const operation = crypto.randomUUID();
    setTesting(operation);
    setStatus(null);
    try {
      await withHostKey((approvedFingerprint) =>
        testConnection({ operation, id, ...toRequest(values), approvedFingerprint }),
      );
      setStatus({ type: "success", message: f.works });
    } catch (error) {
      setStatus({ type: "error", message: errorMessage(error) });
    }
    setTesting(null);
  });

  // Closing the dialog stops a running test.
  useEffect(
    () => () => {
      if (testing) void cancelOperation(testing);
    },
    [testing],
  );

  const kind = useWatch({ control: form.control, name: "kind" });

  return (
    <FormProvider {...form}>
      <form
        onSubmit={(event) => void save(event)}
        noValidate
        className="flex min-h-0 flex-col gap-4"
      >
        <DialogBody className="flex flex-col gap-4">
          {!connection && <UrlImport />}
          <FieldGroup className="shrink-0">
            <KindPicker />
            <TextField name="name" label={f.name} required />
            <EnvironmentPicker />
            <ColorPicker />
            {kind === "sqlite" ? (
              <FileField name="path" label={f.file} required />
            ) : (
              <ServerFields secrets={secrets} />
            )}
            <SwitchField name="readOnly" label={t.common.readOnly} />
            <Timeout />
            {status && (
              <output
                className={cn("block text-sm", status.type === "error" && "text-destructive")}
              >
                {status.message}
              </output>
            )}
          </FieldGroup>
        </DialogBody>
        <DialogFooter>
          {testing ? (
            <Button type="button" variant="outline" onClick={() => void cancelOperation(testing)}>
              <Spinner data-icon="inline-start" />
              {f.cancelTest}
            </Button>
          ) : (
            <Button type="button" variant="outline" onClick={() => void test()}>
              {f.test}
            </Button>
          )}
          <Button type="submit" disabled={form.formState.isSubmitting}>
            {t.common.save}
          </Button>
        </DialogFooter>
      </form>
    </FormProvider>
  );
}

function KindPicker() {
  const { field } = useController<FormValues, "kind">({ name: "kind" });
  const { setValue } = useFormContext<FormValues>();
  const t = useMessages().connections.form;

  return (
    <ToggleGroup
      aria-label={t.kind}
      variant="outline"
      value={[field.value]}
      onValueChange={([value]) => {
        const kind = kinds.find((candidate) => candidate === value);
        if (!kind) return;
        field.onChange(kind);
        if (kind !== "sqlite") setValue("port", defaultPorts[kind]);
        setValue("database", "");
        setValue("rootCertificate", "");
      }}
    >
      {kinds.map((kind) => (
        <ToggleGroupItem key={kind} value={kind}>
          <DatabaseIcon kind={kind} className="size-4" />
          {databaseNames[kind]}
        </ToggleGroupItem>
      ))}
    </ToggleGroup>
  );
}

function EnvironmentPicker() {
  const { field } = useController<FormValues, "environment">({ name: "environment" });
  const { setValue } = useFormContext<FormValues>();
  const environments = Object.keys(environmentColors) as Environment[];
  const t = useMessages();

  return (
    <Field>
      <FieldLabel>{t.connections.form.environment}</FieldLabel>
      <ToggleGroup
        aria-label={t.connections.form.environment}
        variant="outline"
        value={field.value ? [field.value] : []}
        // Pressing the chosen one again removes it.
        onValueChange={([value]) => {
          const environment = environments.find((candidate) => candidate === value) ?? null;
          field.onChange(environment);
          if (environment) setValue("color", environmentColors[environment]);
        }}
      >
        {environments.map((environment) => (
          <ToggleGroupItem key={environment} value={environment}>
            {t.common.environments[environment]}
          </ToggleGroupItem>
        ))}
      </ToggleGroup>
    </Field>
  );
}

function ColorPicker() {
  const { field } = useController<FormValues, "color">({ name: "color" });
  const colors = Object.keys(colorClasses) as EnvironmentColor[];
  const t = useMessages().connections.form;

  return (
    <Field>
      <FieldLabel>{t.color}</FieldLabel>
      <div className="flex gap-2">
        {colors.map((color) => (
          <button
            key={color}
            type="button"
            aria-label={t.colors[color]}
            aria-pressed={field.value === color}
            // Pressing the chosen color again removes it.
            onClick={() => field.onChange(field.value === color ? null : color)}
            className={cn(
              "size-5 rounded-full ring-offset-2 ring-offset-popover outline-none focus-visible:ring-3 focus-visible:ring-ring/50 aria-pressed:ring-2 aria-pressed:ring-foreground",
              colorClasses[color],
            )}
          />
        ))}
      </div>
    </Field>
  );
}

function ServerFields({ secrets }: { secrets: SavedSecrets }) {
  const [kind, host, tls, redisTls, useSsh] = useWatch<
    FormValues,
    ["kind", "host", "tls", "redisTls", "useSsh"]
  >({ name: ["kind", "host", "tls", "redisTls", "useSsh"] });
  const sql = kind === "postgres" || kind === "mysql";
  const t = useMessages().connections.form;

  return (
    <>
      <div className="grid grid-cols-[1fr_7rem] gap-3">
        <TextField name="host" label={t.host} required />
        <NumberField name="port" label={t.port} min={1} max={65535} />
      </div>
      {kind === "postgres" && host.includes("-pooler") && (
        <p role="alert" className="rounded-lg bg-primary/15 p-2 text-sm">
          {t.pooler}
        </p>
      )}
      <div className="grid grid-cols-2 gap-3">
        <TextField name="user" label={t.user} />
        <SecretField
          name="password"
          remove="removePassword"
          label={t.password}
          saved={secrets.password}
        />
      </div>
      <TextField name="database" label={sql ? t.database : t.databaseNumber} />
      {sql ? <TlsPicker /> : <SwitchField name="redisTls" label={t.useTls} />}
      {(sql ? tls === "verify-full" : redisTls) && (
        <FileField name="rootCertificate" label={t.rootCertificate} />
      )}
      <SwitchField name="useSsh" label={t.useSsh} />
      {useSsh && (
        <>
          <div className="grid grid-cols-[1fr_7rem] gap-3">
            <TextField name="sshHost" label={t.sshHost} required />
            <NumberField name="sshPort" label={t.sshPort} min={1} max={65535} />
          </div>
          <TextField name="sshUser" label={t.sshUser} required />
          <FileField name="sshKey" label={t.sshKey} />
          <SecretField
            name="sshSecret"
            remove="removeSshSecret"
            label={t.sshSecret}
            saved={secrets.ssh}
          />
        </>
      )}
    </>
  );
}

function TlsPicker() {
  const { field } = useController<FormValues, "tls">({ name: "tls" });
  const t = useMessages().connections.form;
  const items = tlsModes.map((value) => ({ value, label: t.tlsModes[value] }));
  return (
    <Field>
      <FieldLabel htmlFor="tls">{t.tls}</FieldLabel>
      <Select items={items} value={field.value} onValueChange={field.onChange}>
        <SelectTrigger id="tls">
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
    </Field>
  );
}

function Timeout() {
  const noTimeout = useWatch<FormValues, "noTimeout">({ name: "noTimeout" });
  const t = useMessages().connections.form;
  return (
    <div className="grid grid-cols-2 items-end gap-3">
      {!noTimeout && <NumberField name="timeout" label={t.timeout} min={1} max={86400} />}
      <SwitchField name="noTimeout" label={t.noTimeout} />
    </div>
  );
}
