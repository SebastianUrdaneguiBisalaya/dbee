import { create } from "zustand";

import { defaultLocale, getMessages, type Locale } from "@dbee/i18n";

/** The language of the interface. */
export const useLocale = create<{ locale: Locale }>()(() => ({ locale: defaultLocale }));

/** Desktop messages of the current locale, for components. */
export const useMessages = () => getMessages(useLocale((state) => state.locale)).desktop;

/** Desktop messages of the current locale, for code outside components (stores, toasts). */
export const messages = () => getMessages(useLocale.getState().locale).desktop;
