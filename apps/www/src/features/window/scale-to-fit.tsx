"use client";

import { useLayoutEffect, useRef, useState, type ReactNode } from "react";

/**
 * Draws `children` at a fixed design size and scales them down to the width of the container,
 * so a mockup keeps its layout on any screen instead of scrolling. It never scales up.
 */
export function ScaleToFit({
  width,
  height,
  children,
}: {
  width: number;
  height: number;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);
  // Unknown until measured: the server cannot know the width, so the first paint waits for it.
  const [scale, setScale] = useState<number | null>(null);

  useLayoutEffect(() => {
    const element = ref.current;
    if (!element) return;
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setScale(Math.min(1, entry.contentRect.width / width));
    });
    observer.observe(element);
    return () => observer.disconnect();
  }, [width]);

  return (
    <div
      ref={ref}
      className="relative w-full overflow-hidden"
      style={{
        height: scale === null ? undefined : height * scale,
        aspectRatio: `${width} / ${height}`,
      }}
    >
      <div
        className="absolute top-0 left-0 origin-top-left"
        style={{
          width,
          height,
          transform: `scale(${scale ?? 1})`,
          visibility: scale === null ? "hidden" : undefined,
        }}
      >
        {children}
      </div>
    </div>
  );
}
