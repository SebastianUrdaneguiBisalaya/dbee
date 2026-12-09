import { LocaleSwitcher } from "@/features/i18n/locale-switcher";
import { releases, repository } from "@/lib/links";

import type { Messages } from "@dbee/i18n";
import { buttonVariants } from "@dbee/ui/components/button";

/** Brand, section links, language switch and the download button. */
export function SiteHeader({ nav }: { nav: Messages["landing"]["nav"] }) {
  return (
    <header className="border-b">
      <div className="mx-auto flex max-w-7xl flex-wrap items-center justify-between gap-4 px-8 py-4">
        <a href="#top" className="flex items-center gap-2 font-heading text-xl font-bold">
          <img src="/dbee-logo.png" alt="" className="size-6" />
          dbee
        </a>
        <nav className="flex flex-wrap items-center gap-6 font-mono text-sm text-muted-foreground">
          <a href="#anatomy" className="hover:text-foreground">
            {nav.anatomy}
          </a>
          <a href="#window" className="hover:text-foreground">
            {nav.window}
          </a>
          <a href="#limits" className="hover:text-foreground">
            {nav.limits}
          </a>
          <a href={repository} className="hover:text-foreground">
            {nav.github}
          </a>
          <LocaleSwitcher label={nav.language} />
          <a href={releases} className={buttonVariants()}>
            {nav.download}
          </a>
        </nav>
      </div>
    </header>
  );
}
