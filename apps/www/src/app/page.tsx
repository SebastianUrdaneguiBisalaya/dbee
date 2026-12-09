import { Anatomy } from "@/features/anatomy/anatomy";
import { Download } from "@/features/download/download";
import { Engines } from "@/features/engines/engines";
import { SiteHeader } from "@/features/header/site-header";
import { Hero } from "@/features/hero/hero";
import { loadSearchParams } from "@/features/i18n/search-params";
import { Limits } from "@/features/limits/limits";
import { Window } from "@/features/window/window";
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
      <main>
        <Hero hero={t.hero} />
        <Anatomy anatomy={t.anatomy} />
        <Window window={t.window} locale={lang} />
        <Engines />
        <Limits limits={t.limits} />
        <Download cta={t.cta} footer={t.footer} />
      </main>
    </>
  );
}
