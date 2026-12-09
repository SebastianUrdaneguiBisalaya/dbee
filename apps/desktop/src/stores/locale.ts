import { create } from "zustand";
import { persist } from "zustand/middleware";

import { defaultLocale, getMessages, locales, type Locale } from "@dbee/i18n";

/** The language of the interface, kept between launches like the theme. */
export const useLocale = create<{ locale: Locale; toggle: () => void }>()(
  persist(
    (set, get) => ({
      locale: defaultLocale,
      toggle: () => {
        const next = (locales.indexOf(get().locale) + 1) % locales.length;
        set({ locale: locales[next] ?? defaultLocale });
      },
    }),
    // Only the choice is saved; a value no longer supported falls back in `getMessages`.
    { name: "dbee-locale", partialize: ({ locale }) => ({ locale }) },
  ),
);

/** Desktop messages of the current locale, for components. */
export const useMessages = () => getMessages(useLocale((state) => state.locale)).desktop;

/** Desktop messages of the current locale, for code outside components (stores, toasts). */
export const messages = () => getMessages(useLocale.getState().locale).desktop;

// Screen readers and spell checking follow the language of the interface.
const apply = () => {
  document.documentElement.lang = useLocale.getState().locale;
};

useLocale.subscribe(apply);
apply();
