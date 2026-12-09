import { type ComponentProps } from "react";
import { useController, useFormContext, useWatch, type FieldPathByValue } from "react-hook-form";

import type { FormValues } from "#lib/connection-form";
import { Button } from "@dbee/ui/components/button";
import { Field, FieldError, FieldLabel } from "@dbee/ui/components/field";
import { Input } from "@dbee/ui/components/input";
import { Switch } from "@dbee/ui/components/switch";
import { cn } from "@dbee/ui/lib/utils";

import { pickFile } from "../../ipc";
import { useMessages } from "../../stores/locale";

type TextName = FieldPathByValue<FormValues, string>;
type NumberName = FieldPathByValue<FormValues, number>;
type BooleanName = FieldPathByValue<FormValues, boolean>;

type InputProps = Omit<ComponentProps<typeof Input>, "name"> & {
  label: string;
  required?: boolean;
};

export function TextField({
  name,
  label,
  required,
  className,
  ...props
}: InputProps & { name: TextName }) {
  const { register, getFieldState, formState } = useFormContext<FormValues>();
  const { error } = getFieldState(name, formState);
  const t = useMessages().connections.form;
  return (
    <Field className={className} data-invalid={!!error}>
      <FieldLabel htmlFor={name}>{label}</FieldLabel>
      <Input
        id={name}
        autoComplete="off"
        autoCapitalize="off"
        spellCheck={false}
        aria-invalid={!!error}
        {...props}
        {...register(name, { required: required ? t.required(label) : false })}
      />
      <FieldError errors={[error]} />
    </Field>
  );
}

export function NumberField({
  name,
  label,
  min,
  max,
  className,
  ...props
}: InputProps & { name: NumberName; min: number; max: number }) {
  const { register, getFieldState, formState } = useFormContext<FormValues>();
  const { error } = getFieldState(name, formState);
  const range = useMessages().connections.form.range(min, max);
  return (
    <Field className={className} data-invalid={!!error}>
      <FieldLabel htmlFor={name}>{label}</FieldLabel>
      <Input
        id={name}
        type="number"
        aria-invalid={!!error}
        {...props}
        {...register(name, {
          valueAsNumber: true,
          validate: (value) => (value >= min && value <= max) || range,
        })}
      />
      <FieldError errors={[error]} />
    </Field>
  );
}

export function SwitchField({ name, label }: { name: BooleanName; label: string }) {
  const { field } = useController<FormValues, BooleanName>({ name });
  return (
    <Field orientation="horizontal">
      <Switch id={name} checked={field.value} onCheckedChange={field.onChange} />
      <FieldLabel htmlFor={name}>{label}</FieldLabel>
    </Field>
  );
}

/** A path typed by hand or chosen with the native picker. */
export function FileField({
  name,
  label,
  required,
  className,
}: {
  name: TextName;
  label: string;
  required?: boolean;
  className?: string;
}) {
  const { register, setValue, getFieldState, formState } = useFormContext<FormValues>();
  const { error } = getFieldState(name, formState);
  const t = useMessages().connections.form;
  const browse = async () => {
    const path = await pickFile(label);
    if (path) setValue(name, path, { shouldValidate: true });
  };
  return (
    <Field className={cn(className)} data-invalid={!!error}>
      <FieldLabel htmlFor={name}>{label}</FieldLabel>
      <div className="flex gap-2">
        <Input
          id={name}
          autoComplete="off"
          spellCheck={false}
          aria-invalid={!!error}
          {...register(name, { required: required ? t.required(label) : false })}
        />
        <Button type="button" variant="outline" onClick={() => void browse()}>
          {t.browse}
        </Button>
      </div>
      <FieldError errors={[error]} />
    </Field>
  );
}

/** A secret is never read back: when one is saved it can only be replaced or removed. */
export function SecretField({
  name,
  remove,
  label,
  saved,
}: {
  name: "password" | "sshSecret";
  remove: "removePassword" | "removeSshSecret";
  label: string;
  saved: boolean;
}) {
  const { register, setValue } = useFormContext<FormValues>();
  const removing = useWatch<FormValues, typeof remove>({ name: remove });
  const t = useMessages().connections.form;
  return (
    <Field>
      <FieldLabel htmlFor={name}>{label}</FieldLabel>
      <div className="flex gap-2">
        <Input
          id={name}
          type="password"
          autoComplete="new-password"
          placeholder={saved && !removing ? t.savedSecret : ""}
          {...register(name)}
        />
        {saved && (
          <Button
            type="button"
            variant="outline"
            onClick={() => {
              setValue(remove, !removing);
              setValue(name, "");
            }}
          >
            {removing ? t.keep : t.remove}
          </Button>
        )}
      </div>
    </Field>
  );
}
