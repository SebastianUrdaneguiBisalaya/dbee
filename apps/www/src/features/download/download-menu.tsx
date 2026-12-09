"use client";

import { releases } from "@/lib/links";
import { ChevronDown, Download } from "lucide-react";
import type { ComponentType, SVGProps } from "react";

import type { Messages } from "@dbee/i18n";
import { Button } from "@dbee/ui/components/button";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "@dbee/ui/components/dropdown-menu";
import { Apple } from "@dbee/ui/components/svgs/apple";
import { Linux } from "@dbee/ui/components/svgs/linux";
import { Windows } from "@dbee/ui/components/svgs/windows";

type Files = Messages["landing"]["download"]["files"];

type Platform = {
  name: string;
  icon: ComponentType<SVGProps<SVGSVGElement>>;
  /** The installers the release workflow publishes for the platform. */
  files: { label: keyof Files; ext: string }[];
};

// File names carry the version, so every file points at the latest release page.
const platforms: Platform[] = [
  {
    name: "macOS",
    icon: Apple,
    files: [
      { label: "appleSilicon", ext: ".dmg" },
      { label: "intel", ext: ".dmg" },
    ],
  },
  {
    name: "Windows",
    icon: Windows,
    files: [{ label: "installer", ext: ".exe" }],
  },
  {
    name: "Linux",
    icon: Linux,
    files: [
      { label: "appImage", ext: ".AppImage" },
      { label: "deb", ext: ".deb" },
    ],
  },
];

/** One button per platform; each opens the installers built for it. */
export function DownloadMenu({ files }: { files: Files }) {
  return (
    <div className="flex flex-wrap justify-center gap-3">
      {platforms.map(({ name, icon: Icon, files: installers }) => (
        <DropdownMenu key={name}>
          <DropdownMenuTrigger
            render={<Button variant="outline" size="lg" className="h-11 min-w-40 gap-2.5 px-4" />}
          >
            <Icon className="size-4" aria-hidden />
            {name}
            <ChevronDown data-icon="inline-end" className="ml-auto text-muted-foreground" />
          </DropdownMenuTrigger>
          <DropdownMenuContent align="center" className="w-56">
            {installers.map((file) => (
              <DropdownMenuItem
                key={file.label}
                render={({ children, ...props }) => (
                  <a {...props} href={releases} target="_blank" rel="noopener noreferrer">
                    {children}
                  </a>
                )}
              >
                <Download className="text-muted-foreground" />
                {files[file.label]}
                <span className="ml-auto text-xs text-muted-foreground">{file.ext}</span>
              </DropdownMenuItem>
            ))}
          </DropdownMenuContent>
        </DropdownMenu>
      ))}
    </div>
  );
}
