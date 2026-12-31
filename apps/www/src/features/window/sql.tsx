const KEYWORDS = /\b(SELECT|FROM|JOIN|ON|WHERE|AND|AS|GROUP BY|ORDER BY|DESC|LIMIT|UPDATE|SET)\b/;

/** SQL lines, with keywords tinted like the editor's highlighting. */
export function Sql({ lines }: { lines: string[] }) {
  return lines.map((line) => (
    <div key={line} className="whitespace-pre">
      {line.split(KEYWORDS).map((piece, index) => (
        // The pieces of a line never move.
        // oxlint-disable-next-line react/no-array-index-key
        <span key={index} className={KEYWORDS.test(piece) ? "text-primary" : undefined}>
          {piece}
        </span>
      ))}
    </div>
  ));
}
