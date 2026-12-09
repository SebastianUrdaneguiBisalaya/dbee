import { license, repository } from "@/lib/links";

import type { Messages } from "@dbee/i18n";
import { buttonVariants } from "@dbee/ui/components/button";

/** What dbee is, in one sentence, and the way to get it. */
export function Hero({ hero }: { hero: Messages["landing"]["hero"] }) {
  return (
    <section className="mx-auto flex max-w-4xl flex-col items-center px-6 pt-24 pb-16 text-center">
      <p className="font-mono text-xs text-muted-foreground">
        {hero.status}{" "}
        <a
          href={license}
          target="_blank"
          rel="noopener noreferrer"
          className="underline-offset-4 hover:underline"
        >
          {hero.license}
        </a>
      </p>
      <h1 className="mt-5 font-heading text-5xl leading-[1.05] font-bold tracking-tight text-balance md:text-6xl">
        {hero.title}
      </h1>
      <p className="mt-6 max-w-2xl text-lg text-pretty text-muted-foreground">{hero.lead}</p>
      <div className="mt-8 flex flex-wrap justify-center gap-3">
        <a href="#download" className={buttonVariants({ size: "lg" })}>
          {hero.download}
        </a>
        <a
          href={repository}
          target="_blank"
          rel="noopener noreferrer"
          className={buttonVariants({ size: "lg", variant: "outline" })}
        >
          {hero.source}
        </a>
      </div>
      <p className="mt-4 font-mono text-xs text-muted-foreground">macOS · Windows · Linux</p>
    </section>
  );
}
