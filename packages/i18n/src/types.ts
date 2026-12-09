import type { en } from "./locales/en";

/**
 * Replaces every string literal of `T` with `string`, keeping the key structure.
 * Messages with values are functions, so each locale can order and pluralize them.
 */
type Widen<T> = T extends string
  ? string
  : T extends (...args: infer A) => string
    ? (...args: A) => string
    : { [K in keyof T]: Widen<T[K]> };

/** The shape every locale must follow, derived from English. */
export type Messages = Widen<typeof en>;

/** Locales the apps can show. */
export const locales = ["en", "es"] as const;

/** One of the supported locales. */
export type Locale = (typeof locales)[number];

/** Locale used when none is chosen. */
export const defaultLocale: Locale = "en";
