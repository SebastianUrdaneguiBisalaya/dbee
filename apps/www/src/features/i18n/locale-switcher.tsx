"use client";

import { useQueryState } from "nuqs";
import { useEffect } from "react";

import { locales } from "@dbee/i18n";
import { Button } from "@dbee/ui/components/button";

import { langParser } from "./search-params";

/** Switches the page between languages through `?lang=`, and keeps `<html lang>` in step. */
export function LocaleSwitcher({ label }: { label: string }) {
  // The server renders the copy, so a change must reach it.
  const [lang, setLang] = useQueryState("lang", langParser.withOptions({ shallow: false }));

  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);

  return (
    <fieldset className="flex gap-1">
      <legend className="sr-only">{label}</legend>
      {locales.map((locale) => (
        <Button
          key={locale}
          variant={locale === lang ? "secondary" : "ghost"}
          size="sm"
          aria-pressed={locale === lang}
          onClick={() => void setLang(locale)}
          className="font-mono uppercase"
        >
          {locale}
        </Button>
      ))}
    </fieldset>
  );
}
