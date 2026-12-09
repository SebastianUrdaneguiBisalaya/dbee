import type { Messages } from "@dbee/i18n";

/** What the app refuses to do, and what it always does. */
export function Limits({ limits }: { limits: Messages["landing"]["limits"] }) {
  return (
    <section id="limits" className="mx-auto max-w-7xl px-8 pt-40">
      <p className="font-mono text-sm text-primary">{limits.label}</p>
      <h2 className="mt-4 mb-14 font-heading text-[clamp(2.25rem,5vw,4.25rem)] leading-none font-bold tracking-tighter">
        {limits.title}
      </h2>
      <div className="flex flex-wrap rounded-xl border">
        <div className="min-w-80 flex-1 border-r p-8">
          <p className="mb-5 font-mono text-sm text-muted-foreground">{limits.neverLabel}</p>
          <ul className="font-heading text-2xl leading-[1.7] tracking-tight">
            {limits.never.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </div>
        <div className="min-w-80 flex-1 p-8">
          <p className="mb-5 font-mono text-sm text-primary">{limits.alwaysLabel}</p>
          <ul className="font-heading text-2xl leading-[1.7] tracking-tight">
            {limits.always.map((item) => (
              <li key={item}>{item}</li>
            ))}
          </ul>
        </div>
      </div>
    </section>
  );
}
