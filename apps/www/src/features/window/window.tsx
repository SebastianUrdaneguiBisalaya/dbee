import type { Locale, Messages } from "@dbee/i18n";

import { WindowMockup } from "./window-mockup";

/** The diagram tab of the app across the width of the page, after the features. */
export function DiagramWindow({
  diagram,
  locale,
}: {
  diagram: Messages["landing"]["diagram"];
  locale: Locale;
}) {
  return (
    <section aria-labelledby="diagram-title" className="pt-32">
      <div className="mx-auto mb-12 max-w-6xl px-6">
        <div className="max-w-2xl">
          <h2 id="diagram-title" className="font-heading text-4xl font-bold tracking-tight">
            {diagram.title}
          </h2>
          <p className="mt-3 text-muted-foreground">{diagram.lead}</p>
        </div>
      </div>
      {/* The same width as the hero window, so both are drawn at the same scale. */}
      <div className="mx-auto max-w-6xl px-6">
        {/* The mockup is hidden from assistive technology, so it is described here. */}
        <p className="sr-only">{diagram.label}</p>
        <WindowMockup locale={locale} view="diagram" />
      </div>
    </section>
  );
}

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
