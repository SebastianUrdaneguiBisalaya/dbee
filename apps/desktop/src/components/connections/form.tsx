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
import { colorClasses } from "#lib/colors";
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
  type EnvironmentColor,
  type SavedSecrets,
  type TlsMode,
} from "../../ipc";
import { useConnections } from "../../stores/connections";
import { withHostKey } from "../../stores/host-key";
import { useTabs } from "../../stores/tabs";

const kinds = ["postgres", "sqlite", "redis"] as const;

const tlsModes: { value: TlsMode; label: string }[] = [
  { value: "disable", label: "Disable" },
  { value: "prefer", label: "Prefer" },
  { value: "require", label: "Require" },
  { value: "verify-full", label: "Verify full" },
];

const closeDialog = () => useConnections.setState({ editing: null });

/** Dialog to create or edit a connection, open while the store says so. */
export function ConnectionDialog() {
  const editing = useConnections((state) => state.editing);
  if (!editing) return null;
  const connection = editing === "new" ? null : editing;

  return (
    // An accidental click outside must not discard what was typed.
    <Dialog open disablePointerDismissal onOpenChange={(open) => !open && closeDialog()}>
      <DialogContent className="flex max-h-[90vh] flex-col sm:max-w-xl">
        <DialogHeader>
          <DialogTitle>{connection ? "Edit connection" : "New connection"}</DialogTitle>
        </DialogHeader>
        <ConnectionForm key={connection?.id ?? "new"} connection={connection} close={closeDialog} />
      </DialogContent>
    </Dialog>
  );
}

// The URL is saved at once, so its password never comes back to the interface.
function UrlImport() {
  const [url, setUrl] = useState("");
  const [error, setError] = useState<string | null>(null);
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
      <FieldLabel htmlFor="url">Import from URL</FieldLabel>
      <div className="flex gap-2">
        <Input
          id="url"
          // It may hold a password.
          type="password"
          autoComplete="off"
          placeholder="postgres://… or redis://…"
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
          Import
        </Button>
      </div>
      {error && <p className="text-sm text-destructive">{error}</p>}
    </Field>
  );
}

type Status = { type: "success" | "error"; message: string } | null;

function ConnectionForm({
  connection,
  close,
}: {
  connection: Connection | null;
  close: () => void;
}) {
  const form = useForm<FormValues>({
    defaultValues: connection ? toValues(connection) : emptyValues,
  });
  const [secrets, setSecrets] = useState<SavedSecrets>({ password: false, ssh: false });
  const [status, setStatus] = useState<Status>(null);
  const [testing, setTesting] = useState<string | null>(null);
  const id = connection?.id ?? null;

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
      setStatus({ type: "success", message: "The connection works." });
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
            <TextField name="name" label="Name" required />
            <ColorPicker />
            {kind === "sqlite" ? (
              <FileField name="path" label="Database file" required />
            ) : (
              <ServerFields secrets={secrets} />
            )}
            <SwitchField name="readOnly" label="Read-only" />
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
              Cancel test
            </Button>
          ) : (
            <Button type="button" variant="outline" onClick={() => void test()}>
              Test
            </Button>
          )}
          <Button type="submit" disabled={form.formState.isSubmitting}>
            Save
          </Button>
        </DialogFooter>
      </form>
    </FormProvider>
  );
}

function KindPicker() {
  const { field } = useController<FormValues, "kind">({ name: "kind" });
  const { setValue } = useFormContext<FormValues>();

  return (
    <ToggleGroup
      aria-label="Database"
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

function ColorPicker() {
  const { field } = useController<FormValues, "color">({ name: "color" });
  const colors = Object.keys(colorClasses) as EnvironmentColor[];

  return (
    <Field>
      <FieldLabel>Environment color</FieldLabel>
      <div className="flex gap-2">
        {colors.map((color) => (
          <button
            key={color}
            type="button"
            aria-label={color}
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
  const postgres = kind === "postgres";

  return (
    <>
      <div className="grid grid-cols-[1fr_7rem] gap-3">
        <TextField name="host" label="Host" required />
        <NumberField name="port" label="Port" min={1} max={65535} />
      </div>
      {postgres && host.includes("-pooler") && (
        <p role="alert" className="rounded-lg bg-primary/15 p-2 text-sm">
          This looks like a connection pooler. It can lose session state between queries; use the
          direct host instead.
        </p>
      )}
      <div className="grid grid-cols-2 gap-3">
        <TextField name="user" label="User" />
        <SecretField
          name="password"
          remove="removePassword"
          label="Password"
          saved={secrets.password}
        />
      </div>
      <TextField name="database" label={postgres ? "Database" : "Database number (0–255)"} />
      {postgres ? <TlsPicker /> : <SwitchField name="redisTls" label="Use TLS" />}
      {(postgres ? tls === "verify-full" : redisTls) && (
        <FileField name="rootCertificate" label="Root certificate (optional)" />
      )}
      <SwitchField name="useSsh" label="Connect through SSH" />
      {useSsh && (
        <>
          <div className="grid grid-cols-[1fr_7rem] gap-3">
            <TextField name="sshHost" label="SSH host" required />
            <NumberField name="sshPort" label="SSH port" min={1} max={65535} />
          </div>
          <TextField name="sshUser" label="SSH user" required />
          <FileField name="sshKey" label="Private key (empty to use a password)" />
          <SecretField
            name="sshSecret"
            remove="removeSshSecret"
            label="SSH password or key passphrase"
            saved={secrets.ssh}
          />
        </>
      )}
    </>
  );
}

function TlsPicker() {
  const { field } = useController<FormValues, "tls">({ name: "tls" });
  return (
    <Field>
      <FieldLabel htmlFor="tls">TLS</FieldLabel>
      <Select items={tlsModes} value={field.value} onValueChange={field.onChange}>
        <SelectTrigger id="tls">
          <SelectValue />
        </SelectTrigger>
        <SelectContent>
          {tlsModes.map(({ value, label }) => (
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
  return (
    <div className="grid grid-cols-2 items-end gap-3">
      {!noTimeout && (
        <NumberField name="timeout" label="Query timeout (seconds)" min={1} max={86400} />
      )}
      <SwitchField name="noTimeout" label="No query time limit" />
    </div>
  );
}
