import { license, releases, repository } from "@/lib/links";

import type { Messages } from "@dbee/i18n";

import { DownloadMenu } from "./download-menu";

/** The closing call to action, with the installers of each platform, and the footer. */
export function Download({
  download,
  footer,
}: {
  download: Messages["landing"]["download"];
  footer: Messages["landing"]["footer"];
}) {
  return (
    <section id="download" className="mx-auto max-w-6xl scroll-mt-20 px-6 pt-40 pb-10">
      <div className="flex flex-col items-center text-center">
        <img src="/dbee-logo.png" alt="" className="size-28" />
        <h2 className="mt-6 font-heading text-4xl font-bold tracking-tight text-balance">
          {download.title}
        </h2>
        <p className="mt-3 max-w-lg text-muted-foreground">{download.lead}</p>
        <div className="mt-8">
          <DownloadMenu files={download.files} />
        </div>
        <p className="mt-4 font-mono text-xs text-muted-foreground">
          {download.status}{" "}
          <a href={releases} className="underline-offset-4 hover:underline">
            {download.releases}
          </a>
        </p>
      </div>
      <footer className="mt-32 flex justify-between border-t pt-6 font-mono text-xs text-muted-foreground">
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
