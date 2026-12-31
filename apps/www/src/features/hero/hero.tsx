import { license, repository, version } from "@/lib/links";

import type { Messages } from "@dbee/i18n";
import { buttonVariants } from "@dbee/ui/components/button";
import { MysqlIconDark } from "@dbee/ui/components/svgs/mysqlIconDark";
import { Postgresql } from "@dbee/ui/components/svgs/postgresql";
import { Redis } from "@dbee/ui/components/svgs/redis";
import { Sqlite } from "@dbee/ui/components/svgs/sqlite";
import { cn } from "@dbee/ui/lib/utils";

/** The databases dbee opens: a row on small screens, two at each side of the title on large ones. */
const engines = [
  {
    name: "PostgreSQL",
    icon: <Postgresql className="size-8" />,
    place: "lg:top-0 lg:left-10 lg:-rotate-6",
  },
  {
    name: "MySQL",
    // The page is always dark.
    icon: <MysqlIconDark className="size-8" />,
    place: "lg:top-28 lg:left-32 lg:rotate-6 [animation-delay:-2s]",
  },
  {
    name: "SQLite",
    // Only its drawing: the name beside it is too dark for this page.
    icon: (
      <Sqlite
        viewBox="0 0 200 205"
        className="size-8 [clip-path:polygon(0_0,100%_0,100%_50%,84%_54%,84%_100%,0_100%)]"
      />
    ),
    place: "lg:top-0 lg:right-10 lg:rotate-6 [animation-delay:-3.5s]",
  },
  {
    name: "Redis",
    icon: <Redis className="size-8" />,
    place: "lg:top-28 lg:right-32 lg:-rotate-6 [animation-delay:-1s]",
  },
];

/** What dbee is, in one sentence, and the way to get it. */
export function Hero({ hero }: { hero: Messages["landing"]["hero"] }) {
  return (
    <section className="mx-auto flex max-w-6xl flex-col items-center px-6 pt-24 pb-14 text-center">
      <p className="text-xs text-muted-foreground">
        {hero.status(version)}{" "}
        <a
          href={license}
          target="_blank"
          rel="noopener noreferrer"
          className="underline-offset-4 hover:underline"
        >
          {hero.license}
        </a>
      </p>
      <div className="relative mt-5 w-full">
        <ul className="mb-6 flex justify-center gap-3 lg:mb-0">
          {engines.map(({ name, icon, place }) => (
            <li
              key={name}
              className={cn(
                "hero-float flex size-14 items-center justify-center rounded-2xl border bg-card shadow-lg lg:absolute lg:size-16",
                place,
              )}
            >
              <span className="sr-only">{name}</span>
              <span aria-hidden>{icon}</span>
            </li>
          ))}
        </ul>
        <h1 className="mx-auto max-w-2xl font-heading text-5xl leading-[1.05] font-bold tracking-tight text-balance md:text-6xl">
          {hero.title}
        </h1>
      </div>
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
      <p className="mt-4 text-xs text-muted-foreground">macOS · Windows · Linux</p>
    </section>
  );
}
