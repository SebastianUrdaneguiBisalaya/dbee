import { MySQL, PostgreSQL, SQLite } from "@codemirror/lang-sql";
import { defaultHighlightStyle, HighlightStyle } from "@codemirror/language";

export const dialects = { postgres: PostgreSQL, sqlite: SQLite, mysql: MySQL };

/** The default colors are made for white, so dark mode lightens them. */
export const highlight = HighlightStyle.define(
  defaultHighlightStyle.specs.map((spec) =>
    typeof spec.color === "string"
      ? Object.assign({}, spec, {
          color: `light-dark(${spec.color}, color-mix(in oklab, ${spec.color}, white 55%))`,
        })
      : spec,
  ),
);
