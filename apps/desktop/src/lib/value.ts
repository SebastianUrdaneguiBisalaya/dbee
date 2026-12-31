import type { Value } from "../ipc";

// Longer values are cut, so a huge one cannot freeze the layout.
const MAX_TEXT = 1000;

/** A value as a cell shows it. */
export const display = (value: Value) => {
  if (value.type === "null") return "NULL";
  if (value.type === "bytes") {
    const hex = value.value.slice(0, 32).map((byte) => byte.toString(16).padStart(2, "0"));
    return `\\x${hex.join("")}${value.value.length > 32 ? "…" : ""}`;
  }
  return String(value.value).slice(0, MAX_TEXT);
};
