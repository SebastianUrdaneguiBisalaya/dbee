import type { Locale, Messages } from "@dbee/i18n";

import { WindowMockup } from "./window-mockup";

/** The whole app window, as it looks, scaled to the page. */
export function Window({
  window,
  locale,
}: {
  window: Messages["landing"]["window"];
  locale: Locale;
}) {
  return (
    <section aria-label={window.label} className="mx-auto max-w-6xl px-6">
      <WindowMockup locale={locale} />
    </section>
  );
}
