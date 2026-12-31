import { LocaleSwitcher } from "@/features/i18n/locale-switcher";
import { repository } from "@/lib/links";

import type { Messages } from "@dbee/i18n";
import { buttonVariants } from "@dbee/ui/components/button";

/** Brand, section links, language switch and the download button. */
export function SiteHeader({ nav }: { nav: Messages["landing"]["nav"] }) {
  return (
    <header className="sticky top-0 z-20 border-b bg-background/90 backdrop-blur">
      <div className="mx-auto flex h-14 max-w-6xl items-center justify-between gap-6 px-6">
        <a href="#top" className="flex items-center gap-2.5 font-heading text-lg font-bold">
          <img src="/dbee-logo.png" alt="" className="size-8" />
          dbee
        </a>
        <nav className="hidden items-center gap-6 text-sm text-muted-foreground md:flex">
          <a href="#support" className="hover:text-foreground">
            {nav.support}
          </a>
          <a href="#ai" className="hover:text-foreground">
            {nav.ai}
          </a>
          <a href="#features" className="hover:text-foreground">
            {nav.features}
          </a>
          <a href="#download" className="hover:text-foreground">
            {nav.download}
          </a>
          <a
            href={repository}
            target="_blank"
            rel="noopener noreferrer"
            className="hover:text-foreground"
          >
            {nav.github}
          </a>
        </nav>
        <div className="flex items-center gap-3">
          <LocaleSwitcher label={nav.language} />
          <a href="#download" className={buttonVariants()}>
            {nav.download}
          </a>
        </div>
      </div>
    </header>
  );
}
