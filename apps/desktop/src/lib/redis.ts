import type { HashEntry, Reply, Value } from "../ipc";
import { fromHex, toHex } from "./bytes";

/** Redis holds text or bytes, and bytes are shown in hexadecimal. */
export const showValue = (value: Value) => {
  if (value.type === "bytes") return toHex(value.value);
  return value.type === "null" ? "(nil)" : String(value.value);
};

/** Null if `binary` and the text is not hexadecimal. */
export const parseValue = (text: string, binary: boolean): Value | null => {
  if (!binary) return { type: "text", value: text };
  const bytes = fromHex(text);
  return bytes && { type: "bytes", value: bytes };
};

/** Fields written one per line as `name=value`, or null if a line is not. */
export const parseFields = (text: string): HashEntry[] | null => {
  const fields: HashEntry[] = [];
  for (const line of text.split("\n").filter((each) => each.trim() !== "")) {
    const at = line.indexOf("=");
    if (at < 1) return null;
    fields.push({
      field: { type: "text", value: line.slice(0, at) },
      value: { type: "text", value: line.slice(at + 1) },
    });
  }
  return fields.length > 0 ? fields : null;
};

/** Null if the text is not a number. */
export const parseScore = (text: string): Value | null => {
  const number = Number(text);
  return text.trim() === "" || Number.isNaN(number) ? null : { type: "float", value: number };
};

/** Joins the pieces of a string, which may have split a character in two. */
export const joinPieces = (pieces: Value[]): Value => {
  const encoder = new TextEncoder();
  const bytes = pieces.flatMap((piece) => {
    if (piece.type === "bytes") return [new Uint8Array(piece.value)];
    return piece.type === "text" ? [encoder.encode(piece.value)] : [];
  });
  const joined = new Uint8Array(bytes.reduce((size, piece) => size + piece.length, 0));
  let offset = 0;
  for (const piece of bytes) {
    joined.set(piece, offset);
    offset += piece.length;
  }
  try {
    const text = new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(joined);
    return { type: "text", value: text };
  } catch {
    return { type: "bytes", value: Array.from(joined) };
  }
};

/** A reply the way `redis-cli` prints it. */
export const showReply = (reply: Reply, indent = ""): string => {
  switch (reply.type) {
    case "value":
      return showValue(reply.value);
    case "status":
      return reply.value;
    case "error":
      return `(error) ${reply.value}`;
    case "list":
    case "map": {
      const items =
        reply.type === "list"
          ? reply.value.map((item) => showReply(item, `${indent}   `))
          : reply.value.map(
              ([key, value]) =>
                `${showReply(key, `${indent}   `)} => ${showReply(value, `${indent}   `)}`,
            );
      if (items.length === 0) return "(empty)";
      return items.map((item, index) => `${index + 1}) ${item}`).join(`\n${indent}`);
    }
  }
};
