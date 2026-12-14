import { useState } from "react";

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
import { Field, FieldGroup, FieldLabel } from "@dbee/ui/components/field";
import { Input } from "@dbee/ui/components/input";

import { useMessages } from "../../stores/locale";

/**
 * Asks a value for each named parameter, such as `:email`, before a statement
 * runs. The values travel apart from the SQL, so none can change what it does.
 */
export function ParametersDialog({
  names,
  initial,
  onRun,
  onCancel,
}: {
  names: string[];
  /** The values last typed in the tab, by name. */
  initial: Record<string, string>;
  onRun: (values: Record<string, string>) => void;
  onCancel: () => void;
}) {
  const [values, setValues] = useState(() =>
    Object.fromEntries(names.map((name) => [name, initial[name] ?? ""])),
  );
  const t = useMessages();
  const p = t.query.parameters;

  return (
    <Dialog open onOpenChange={(open) => !open && onCancel()}>
      <DialogContent closeLabel={t.common.close} className="sm:max-w-md">
        <form
          className="contents"
          onSubmit={(event) => {
            event.preventDefault();
            onRun(values);
          }}
        >
          <DialogHeader>
            <DialogTitle>{p.title}</DialogTitle>
            <DialogDescription>{p.description}</DialogDescription>
          </DialogHeader>
          <DialogBody>
            <FieldGroup>
              {names.map((name, index) => (
                <Field key={name}>
                  <FieldLabel htmlFor={`parameter-${name}`} className="font-mono">
                    :{name}
                  </FieldLabel>
                  <Input
                    id={`parameter-${name}`}
                    // The first one is what the user came to type.
                    // oxlint-disable-next-line jsx-a11y/no-autofocus
                    autoFocus={index === 0}
                    value={values[name] ?? ""}
                    onChange={(event) =>
                      setValues((current) => ({ ...current, [name]: event.target.value }))
                    }
                  />
                </Field>
              ))}
            </FieldGroup>
          </DialogBody>
          <DialogFooter>
            <Button type="button" variant="outline" onClick={onCancel}>
              {t.common.cancel}
            </Button>
            <Button type="submit">{t.query.run}</Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
