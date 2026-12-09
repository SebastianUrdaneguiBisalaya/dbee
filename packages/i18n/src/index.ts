import { en } from "./locales/en";
import { es } from "./locales/es";
import { defaultLocale, type Locale, type Messages } from "./types";

export { defaultLocale, locales } from "./types";
export type { Locale, Messages } from "./types";

const catalogs: Record<Locale, Messages> = { en, es };

/** Messages of a locale. Falls back to the default locale for an unknown value. */
export const getMessages = (locale: string | null | undefined): Messages =>
  catalogs[locale as Locale] ?? catalogs[defaultLocale];
