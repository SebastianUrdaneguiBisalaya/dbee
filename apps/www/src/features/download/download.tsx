import { license, releases, repository } from "@/lib/links";

import type { Messages } from "@dbee/i18n";
import { buttonVariants } from "@dbee/ui/components/button";

/** The closing call to action and the footer. */
export function Download({
  cta,
  footer,
}: {
  cta: Messages["landing"]["cta"];
  footer: Messages["landing"]["footer"];
}) {
  return (
    <section id="download" className="mx-auto max-w-7xl px-8 pt-40 pb-16 text-center">
      <p className="font-heading text-[clamp(3rem,9vw,8rem)] leading-[0.92] font-bold tracking-tighter">
        {cta.title}
        <br />
        <span className="text-primary">{cta.accent}</span>
      </p>
      <div className="mt-10 flex flex-col items-center gap-4">
        <a href={releases} className={buttonVariants({ size: "lg" })}>
          {cta.download}
        </a>
        <p className="font-mono text-sm text-muted-foreground">{cta.platforms}</p>
      </div>
      <footer className="mt-24 flex flex-wrap justify-between gap-4 border-t pt-6 text-left font-mono text-xs text-muted-foreground">
        <span>dbee</span>
        <nav className="flex gap-6">
          <a href={repository} className="hover:text-foreground">
            {footer.github}
          </a>
          <a href={releases} className="hover:text-foreground">
            {footer.releases}
          </a>
          <a href={license} className="hover:text-foreground">
            {footer.license}
          </a>
        </nav>
      </footer>
    </section>
  );
}
