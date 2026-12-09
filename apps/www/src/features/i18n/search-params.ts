import { createLoader, parseAsStringLiteral } from "nuqs/server";

import { defaultLocale, locales } from "@dbee/i18n";

/** The `?lang=` parameter. English is the default, so it needs no parameter. */
export const langParser = parseAsStringLiteral(locales).withDefault(defaultLocale);

/** Reads the language on the server. */
export const loadSearchParams = createLoader({ lang: langParser });
