import type { Locale, Messages } from "@dbee/i18n";

import { WindowMockup } from "./window-mockup";

/** The whole app window, as it looks. */
export function Window({
  window,
  locale,
}: {
  window: Messages["landing"]["window"];
  locale: Locale;
}) {
  return (
    <section id="window" className="mx-auto max-w-7xl px-8 pt-40">
      <p className="font-mono text-sm text-primary">{window.label}</p>
      <h2 className="mt-4 mb-10 font-heading text-[clamp(2.25rem,5vw,4.25rem)] leading-none font-bold tracking-tighter">
        {window.title}
      </h2>
      <WindowMockup locale={locale} />
    </section>
  );
}
