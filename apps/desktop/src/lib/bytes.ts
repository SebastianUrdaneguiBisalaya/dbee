/** Larger values are loaded from a file instead of typed. */
export const MAX_TYPED_BYTES = 64 * 1024;

export const toHex = (bytes: number[]) =>
  `\\x${bytes.map((byte) => byte.toString(16).padStart(2, "0")).join("")}`;

/** Null unless the text is whole bytes in hexadecimal, with an optional `\x`. */
export const fromHex = (text: string) => {
  const digits = text.replace(/^\s*\\x/, "").replace(/\s/g, "");
  if (digits.length % 2 !== 0 || /[^0-9a-f]/i.test(digits)) return null;
  return Array.from({ length: digits.length / 2 }, (_, index) =>
    Number.parseInt(digits.slice(index * 2, index * 2 + 2), 16),
  );
};
