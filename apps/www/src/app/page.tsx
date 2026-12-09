import { Download } from "@/features/download/download";
import { SiteHeader } from "@/features/header/site-header";
import { Hero } from "@/features/hero/hero";
import { loadSearchParams } from "@/features/i18n/search-params";
import { Support } from "@/features/support/support";
import { Timeline } from "@/features/timeline/timeline";
import { DiagramWindow, Window } from "@/features/window/window";
import type { Metadata } from "next";

import { getMessages } from "@dbee/i18n";

type Props = { searchParams: Promise<Record<string, string | string[] | undefined>> };

export async function generateMetadata({ searchParams }: Props): Promise<Metadata> {
  const { lang } = await loadSearchParams(searchParams);
  const { meta } = getMessages(lang).landing;
  return { title: meta.title, description: meta.description };
}

/** The landing page, in the language of `?lang=`. */
export default async function Page({ searchParams }: Props) {
  const { lang } = await loadSearchParams(searchParams);
  const t = getMessages(lang).landing;

  return (
    <>
      <SiteHeader nav={t.nav} />
      <main id="top">
        <Hero hero={t.hero} />
        <Window window={t.window} locale={lang} />
        <Support support={t.support} />
        <section id="features" className="mx-auto max-w-6xl scroll-mt-20 px-6 pt-32">
          <div className="mb-20 max-w-2xl">
            <h2 className="font-heading text-4xl font-bold tracking-tight">{t.timeline.title}</h2>
            <p className="mt-3 text-muted-foreground">{t.timeline.lead}</p>
          </div>
          <Timeline items={t.timeline.items} locale={lang} />
        </section>
        <DiagramWindow diagram={t.diagram} locale={lang} />
        <Download download={t.download} footer={t.footer} />
      </main>
    </>
  );
}
