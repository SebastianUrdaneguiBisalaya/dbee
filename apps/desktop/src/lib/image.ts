// Images to save or copy. They are written as SVG with their fonts inside, so
// they look the same wherever they are opened, and drawn on a canvas for PNG.

import type { Page } from "../stores/tabs";
import { display } from "./value";

/** An image as the elements of an SVG document. */
export type Picture = { width: number; height: number; body: string };

/** Rows and columns that the image of a table can have. */
export const MAX_IMAGE_ROWS = 100;
export const MAX_IMAGE_COLUMNS = 40;

const ENTITIES: Record<string, string> = {
  "&": "&amp;",
  "<": "&lt;",
  ">": "&gt;",
  '"': "&quot;",
  "'": "&#39;",
};

export const escapeXml = (text: string) =>
  text.replace(/[&<>"']/g, (char) => ENTITIES[char] ?? char);

// Large images are scaled down so the canvas stays within what browsers draw.
const MAX_CANVAS_SIDE = 16_384;
const MAX_CANVAS_AREA = 120_000_000;

/** A canvas for an image, at up to twice its size for sharp text. */
export const canvasFor = (width: number, height: number) => {
  const scale = Math.min(
    2,
    MAX_CANVAS_SIDE / width,
    MAX_CANVAS_SIDE / height,
    Math.sqrt(MAX_CANVAS_AREA / (width * height)),
  );
  const canvas = document.createElement("canvas");
  canvas.width = Math.max(1, Math.floor(width * scale));
  canvas.height = Math.max(1, Math.floor(height * scale));
  const context = canvas.getContext("2d");
  if (!context) throw new Error("the image could not be drawn");
  return { canvas, context, scale };
};

export const encodePng = async (canvas: HTMLCanvasElement) => {
  const blob = await new Promise<Blob | null>((resolve) => canvas.toBlob(resolve, "image/png"));
  if (!blob) throw new Error("the image could not be encoded");
  return blob;
};

const toDataUrl = async (url: string) => {
  const blob = await (await fetch(url)).blob();
  return new Promise<string>((resolve, reject) => {
    const reader = new FileReader();
    reader.addEventListener("load", () => resolve(String(reader.result)));
    reader.addEventListener("error", () => reject(new Error("a font could not be read")));
    reader.readAsDataURL(blob);
  });
};

/** The fonts of the app that `body` names, as rules that hold their files. */
const fontRules = (body: string) => {
  const rules: Promise<string>[] = [];
  for (const sheet of document.styleSheets) {
    for (const rule of sheet.cssRules) {
      if (!(rule instanceof CSSFontFaceRule)) continue;
      const property = (name: string) => rule.style.getPropertyValue(name);
      const family = property("font-family").replaceAll(/["']/g, "");
      const file = /url\(["']?([^"')]+)/.exec(property("src"))?.[1];
      if (!file || !body.includes(family)) continue;
      const range = property("unicode-range");
      rules.push(
        toDataUrl(new URL(file, sheet.href ?? document.baseURI).href).then(
          (data) =>
            `@font-face{font-family:"${family}";font-weight:${property("font-weight") || "normal"};src:url(${data}) format("woff2");${range ? `unicode-range:${range}` : ""}}`,
        ),
      );
    }
  }
  return Promise.all(rules);
};

/** The image as a standalone SVG document. */
export const toSvg = async ({ width, height, body }: Picture, scale = 1) => {
  const fonts = (await fontRules(body)).join("");
  return `<svg xmlns="http://www.w3.org/2000/svg" width="${width * scale}" height="${height * scale}" viewBox="0 0 ${width} ${height}">${fonts && `<style>${fonts}</style>`}${body}</svg>`;
};

export const toPng = async (picture: Picture) => {
  const { canvas, context, scale } = canvasFor(picture.width, picture.height);
  const svg = await toSvg(picture, scale);
  const url = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
  try {
    const image = new Image();
    image.src = url;
    await image.decode();
    context.drawImage(image, 0, 0, canvas.width, canvas.height);
    return await encodePng(canvas);
  } finally {
    URL.revokeObjectURL(url);
  }
};

const MARGIN = 16;

const background = (width: number, height: number, color: string) =>
  `<rect width="${width}" height="${height}" fill="${escapeXml(color)}"/>`;

// The first color behind an element, up to `last`.
const paperOf = (element: Element, last: Element) => {
  for (let behind: Element | null = element; behind; behind = behind.parentElement) {
    const color = getComputedStyle(behind).backgroundColor;
    if (color !== "transparent" && color !== "rgba(0, 0, 0, 0)") return color;
    if (behind === last) break;
  }
  return "#ffffff";
};

/** The chart drawn inside of `figure`, with the size it has on screen. */
export const chartPicture = (figure: Element): Picture => {
  const drawn = figure.querySelector("svg.marks");
  const box = drawn
    ?.getAttribute("viewBox")
    ?.split(/[\s,]+/)
    .map(Number);
  const [, , width, height] = box ?? [];
  if (!drawn || !width || !height) throw new Error("the chart is not drawn yet");
  // Flint keeps the textures and the decoration of a theme in a layer over it.
  // Its other layers are for what the pointer does.
  const layers = [drawn, drawn.parentElement?.querySelector(":scope > .flint-canvas-furniture")];
  const body = layers.flatMap((layer) => {
    if (!layer) return [];
    const copy = layer.cloneNode(true) as Element;
    copy.removeAttribute("style");
    copy.setAttribute("x", String(MARGIN));
    copy.setAttribute("y", String(MARGIN));
    copy.setAttribute("width", String(width));
    copy.setAttribute("height", String(height));
    copy.setAttribute("overflow", "visible");
    return [new XMLSerializer().serializeToString(copy)];
  });
  const size = { width: Math.ceil(width) + MARGIN * 2, height: Math.ceil(height) + MARGIN * 2 };
  const paper = background(size.width, size.height, paperOf(drawn, figure));
  return { ...size, body: paper + body.join("") };
};

// The colors of the app, as not every program understands how they are written there.
const LIGHT = {
  paper: "#ffffff",
  header: "#f5f5f5",
  line: "#e5e5e5",
  text: "#0a0a0a",
  muted: "#737373",
};
const DARK = {
  paper: "#0a0a0a",
  header: "#262626",
  line: "#222222",
  text: "#fafafa",
  muted: "#a1a1a1",
};

const ROW = 28;
const PADDING = 8;
const MIN_COLUMN = 48;
const MAX_COLUMN = 320;
const MAX_TITLE = 640;

type Font = { family: string; size: number; weight: number };
const HEADING: Font = { family: "'DM Sans Variable', sans-serif", size: 14, weight: 500 };
const NOTE: Font = { family: "'Figtree Variable', sans-serif", size: 12, weight: 400 };
const CELL: Font = {
  family: "ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, 'Liberation Mono', monospace",
  size: 12,
  weight: 400,
};
const HEADER: Font = { ...CELL, weight: 500 };

// XML cannot hold control characters or half of a pair, not even escaped.
const clean = (text: string) =>
  text.replaceAll(/\s+/g, " ").replaceAll(/[\p{Cc}\p{Cs}\uFFFE\uFFFF]/gu, "");

const write = (
  text: string,
  x: number,
  middle: number,
  { family, size, weight }: Font,
  color: string,
  italic = false,
) =>
  `<text x="${x}" y="${middle + size * 0.35}" font-family="${escapeXml(family)}" font-size="${size}" font-weight="${weight}"${italic ? ' font-style="italic"' : ""} fill="${color}">${escapeXml(text)}</text>`;

/**
 * The first rows of a table, which are those of a page. `note` goes below it,
 * to say that there are more.
 */
export const tablePicture = (
  page: Page,
  { title, note, dark }: { title: string | null; note: string | null; dark: boolean },
): Picture => {
  const colors = dark ? DARK : LIGHT;
  const { context } = canvasFor(1, 1);
  const measure = (text: string, { family, size, weight }: Font) => {
    context.font = `${weight} ${size}px ${family}`;
    return context.measureText(text).width;
  };
  // Text in an image does not clip by itself.
  const fit = (text: string, font: Font, room: number) => {
    if (measure(text, font) <= room) return text;
    const letters = Array.from(text);
    let kept = 0;
    let over = letters.length;
    while (over - kept > 1) {
      const middle = Math.floor((kept + over) / 2);
      if (measure(`${letters.slice(0, middle).join("")}…`, font) <= room) kept = middle;
      else over = middle;
    }
    return `${letters.slice(0, kept).join("")}…`;
  };

  const columns = page.columns.slice(0, MAX_IMAGE_COLUMNS).map(({ name }) => clean(name));
  const rows = page.rows.slice(0, MAX_IMAGE_ROWS).map((row) =>
    columns.map((_, index) => {
      const value = row[index] ?? { type: "null" };
      return { text: clean(display(value)), empty: value.type === "null" };
    }),
  );
  const widths = columns.map((name, index) => {
    const widest = Math.max(
      measure(name, HEADER),
      ...rows.map((row) => measure(row[index]?.text ?? "", CELL)),
    );
    return Math.ceil(Math.min(MAX_COLUMN, Math.max(MIN_COLUMN, widest + PADDING * 2)));
  });
  const heading = title && fit(clean(title), HEADING, MAX_TITLE);
  const sum = widths.reduce((total, width) => total + width, 0);
  const inner = Math.ceil(
    Math.max(sum, heading ? measure(heading, HEADING) : 0, note ? measure(note, NOTE) : 0),
  );
  widths.push((widths.pop() ?? 0) + inner - sum);

  const line = (path: string) => `<path d="${path}" fill="none" stroke="${colors.line}"/>`;

  const top = MARGIN + (heading ? ROW : 0);
  const tableHeight = (rows.length + 1) * ROW;
  const right = MARGIN + inner;
  const bottom = top + tableHeight;
  const width = inner + MARGIN * 2;
  const height = bottom + (note ? ROW : 0) + MARGIN;
  const parts = [
    background(width, height, colors.paper),
    `<rect x="${MARGIN}" y="${top}" width="${inner}" height="${ROW}" fill="${colors.header}"/>`,
  ];
  if (heading) parts.push(write(heading, MARGIN, MARGIN + 8, HEADING, colors.text));
  let x = MARGIN;
  for (const [index, name] of columns.entries()) {
    const own = widths[index] ?? 0;
    const room = own - PADDING * 2;
    parts.push(
      write(fit(name, HEADER, room), x + PADDING, top + ROW / 2, HEADER, colors.text),
      line(`M${x + 0.5},${top} V${bottom}`),
    );
    for (const [position, row] of rows.entries()) {
      const cell = row[index];
      if (!cell?.text) continue;
      const middle = top + (position + 1.5) * ROW;
      const color = cell.empty ? colors.muted : colors.text;
      parts.push(write(fit(cell.text, CELL, room), x + PADDING, middle, CELL, color, cell.empty));
    }
    x += own;
  }
  parts.push(line(`M${right - 0.5},${top} V${bottom}`));
  for (let row = 0; row <= rows.length + 1; row += 1) {
    parts.push(line(`M${MARGIN},${top + row * ROW + 0.5} H${right}`));
  }
  if (note) parts.push(write(note, MARGIN, bottom + ROW / 2 + 4, NOTE, colors.muted));
  return { width, height, body: parts.join("") };
};

/** A title as the name of a file, or null if nothing of it can be in one. */
export const fileName = (title: string | null) =>
  (title ?? "")
    .normalize("NFD")
    .replaceAll(/\p{M}/gu, "")
    .toLowerCase()
    .replaceAll(/[^a-z0-9]+/g, "-")
    .slice(0, 60)
    .replaceAll(/^-|-$/g, "") || null;
