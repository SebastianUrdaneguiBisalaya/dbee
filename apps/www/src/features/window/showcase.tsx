"use client";

import { Pause, Play } from "lucide-react";
import { useEffect, useRef, useState } from "react";

import { getMessages, type Locale } from "@dbee/i18n";
import { Button } from "@dbee/ui/components/button";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@dbee/ui/components/tabs";
import { cn } from "@dbee/ui/lib/utils";

import { ScaleToFit } from "./scale-to-fit";
import { WINDOW_HEIGHT, WINDOW_WIDTH, WindowMockup, type View } from "./window-mockup";

const views: View[] = ["table", "chat", "editor", "diagram"];

/**
 * The app window with a tab for each of its faces, or one under the other on
 * small screens. The tabs go to the next one by themselves, except while the visitor looks at them closely, uses the keyboard in
 * them, pauses them, or prefers less motion.
 */
export function Showcase({ locale }: { locale: Locale }) {
  // Resolved here: the copy has functions, which cannot be passed from the server.
  const t = getMessages(locale).landing.showcase;
  const [view, setView] = useState<View>("table");
  const [paused, setPaused] = useState(false);
  const [hovered, setHovered] = useState(false);
  const [focused, setFocused] = useState(false);
  const [seen, setSeen] = useState(false);
  const section = useRef<HTMLElement>(null);
  const running = seen && !paused && !hovered && !focused;

  // Nobody has to find it in another tab after reading the rest of the page.
  useEffect(() => {
    if (!section.current) return;
    const observer = new IntersectionObserver(
      ([entry]) => setSeen(entry?.isIntersecting ?? false),
      { threshold: 0.2 },
    );
    observer.observe(section.current);
    return () => observer.disconnect();
  }, []);

  const next = () =>
    setView((current) => views[(views.indexOf(current) + 1) % views.length] ?? "table");

  return (
    <section ref={section} aria-label={t.label} className="mx-auto max-w-6xl px-6">
      <ul className="flex flex-col gap-12 md:hidden">
        {views.map((name) => (
          <li key={name}>
            <h2 className="font-heading text-2xl font-bold tracking-tight">{t.tabs[name].name}</h2>
            <p className="mt-1 mb-4 text-muted-foreground">{t.tabs[name].hint}</p>
            <p className="sr-only">{t.tabs[name].label}</p>
            <ScaleToFit width={WINDOW_WIDTH} height={WINDOW_HEIGHT}>
              <WindowMockup locale={locale} view={name} />
            </ScaleToFit>
          </li>
        ))}
      </ul>
      {/* Hidden, its clock does not run either. */}
      <Tabs
        value={view}
        onValueChange={(value: View) => setView(value)}
        className="hidden gap-3 md:flex"
        // A finger does not leave, so it would pause for good.
        onPointerEnter={(event) => setHovered(event.pointerType === "mouse")}
        onPointerLeave={() => setHovered(false)}
        // A click also focuses, but only the keyboard shows it.
        onFocus={(event) => setFocused(event.target.matches(":focus-visible"))}
        onBlur={() => setFocused(false)}
      >
        <TabsList className="grid w-full grid-cols-4 gap-1 rounded-xl border bg-muted/40 p-1 group-data-horizontal/tabs:h-auto">
          {views.map((name) => (
            <TabsTrigger
              key={name}
              value={name}
              className="h-full flex-col items-start justify-start gap-0.5 overflow-hidden rounded-lg px-3 py-2.5 text-left whitespace-normal"
            >
              <span>{t.tabs[name].name}</span>
              <span className="text-xs font-normal text-muted-foreground">{t.tabs[name].hint}</span>
              {/* Its animation is the clock, so the browser stops both at once. */}
              {name === view && (
                <span
                  aria-hidden
                  className={cn(
                    "showcase-progress absolute inset-x-0 bottom-0 h-0.5 origin-left bg-primary",
                    !running && "[animation-play-state:paused]",
                  )}
                  onAnimationEnd={next}
                />
              )}
            </TabsTrigger>
          ))}
        </TabsList>
        <ScaleToFit width={WINDOW_WIDTH} height={WINDOW_HEIGHT}>
          {views.map((name) => (
            <TabsContent
              key={name}
              value={name}
              className="size-full animate-in duration-500 fade-in-0 motion-reduce:animate-none"
            >
              {/* The mockup is hidden from assistive technology, so it is described here. */}
              <p className="sr-only">{t.tabs[name].label}</p>
              <WindowMockup locale={locale} view={name} />
            </TabsContent>
          ))}
        </ScaleToFit>
        <Button
          variant="ghost"
          size="xs"
          className="mx-auto text-muted-foreground motion-reduce:hidden"
          onClick={() => setPaused(!paused)}
        >
          {paused ? <Play data-icon="inline-start" /> : <Pause data-icon="inline-start" />}
          {paused ? t.play : t.pause}
        </Button>
      </Tabs>
    </section>
  );
}
