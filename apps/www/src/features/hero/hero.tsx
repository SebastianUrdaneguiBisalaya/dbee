import { releases, repository } from "@/lib/links";

import type { Messages } from "@dbee/i18n";
import { buttonVariants } from "@dbee/ui/components/button";

/** The promise of the product, over a quiet dotted field. */
export function Hero({ hero }: { hero: Messages["landing"]["hero"] }) {
  return (
    <section
      id="top"
      className="border-b bg-[radial-gradient(var(--border)_1px,transparent_1px)] bg-[size:28px_28px]"
    >
      <div className="mx-auto max-w-7xl px-8 pt-28 pb-32 text-center">
        <h1 className="font-heading text-[clamp(3.5rem,11vw,10rem)] leading-[0.88] font-bold tracking-tighter">
          {hero.title}
        </h1>
        <p className="mt-6 font-heading text-[clamp(2rem,5vw,4.5rem)] leading-none font-medium tracking-tighter text-muted-foreground">
          {hero.subtitle}
        </p>
        <p className="mx-auto mt-10 max-w-xl text-xl text-muted-foreground">{hero.lead}</p>
        <div className="mt-10 flex flex-wrap justify-center gap-3">
          <a href={releases} className={buttonVariants({ size: "lg" })}>
            {hero.download}
          </a>
          <a href={repository} className={buttonVariants({ size: "lg", variant: "outline" })}>
            {hero.source}
          </a>
        </div>
      </div>
    </section>
  );
}
