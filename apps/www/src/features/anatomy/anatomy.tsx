import type { Messages } from "@dbee/i18n";

import { stepVisuals } from "./step-visuals";

/** The life of a query as five numbered steps, each with a small piece of the real UI. */
export function Anatomy({ anatomy }: { anatomy: Messages["landing"]["anatomy"] }) {
  return (
    <section id="anatomy" className="mx-auto max-w-7xl px-8 pt-40">
      <p className="font-mono text-sm text-primary">{anatomy.label}</p>
      <h2 className="mt-4 mb-16 max-w-4xl font-heading text-[clamp(2.5rem,6vw,5.25rem)] leading-none font-bold tracking-tighter">
        {anatomy.title}
      </h2>
      <ol className="border-b">
        {anatomy.steps.map((step, index) => (
          <li
            key={step.title}
            className="flex flex-wrap items-center gap-x-14 gap-y-8 border-t py-12"
          >
            <div className="min-w-80 flex-1">
              <div
                aria-hidden
                className="font-heading text-[7.5rem] leading-[0.9] font-bold tracking-tighter text-transparent [-webkit-text-stroke:1.5px_var(--primary)]"
              >
                {String(index + 1).padStart(2, "0")}
              </div>
              <h3 className="mt-4 mb-2 font-heading text-3xl font-semibold tracking-tight">
                {step.title}
              </h3>
              <p className="text-lg text-muted-foreground">{step.body}</p>
            </div>
            <div
              aria-hidden
              inert
              className="min-w-80 flex-1 rounded-xl border bg-card p-5 text-card-foreground"
            >
              {stepVisuals[index]}
            </div>
          </li>
        ))}
      </ol>
    </section>
  );
}
