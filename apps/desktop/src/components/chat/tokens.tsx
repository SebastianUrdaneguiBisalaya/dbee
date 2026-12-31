import type { Usage } from "../../ipc";
import { useLocale, useMessages } from "../../stores/locale";

const useTokens = () => {
  const locale = useLocale((state) => state.locale);
  const c = useMessages().chat.tokens;
  const format = new Intl.NumberFormat(locale).format;
  return ({ input, cached, output, complete }: Usage) => {
    if (input === 0 && output === 0) return { text: c.unknown, hint: c.unknownHint };
    const counted = c.counted(format(input), format(output));
    // The ones from the cache are part of those that were read.
    const text = cached ? `${counted} · ${c.cached(format(cached))}` : counted;
    return complete ? { text, hint: c.hint } : { text: c.atLeast(text), hint: c.partialHint };
  };
};

/** The tokens that an answer used. */
export function AnswerTokens({ usage }: { usage: Usage }) {
  const { text, hint } = useTokens()(usage);
  return (
    <span className="ml-1.5 text-xs text-muted-foreground tabular-nums select-text" title={hint}>
      {text}
    </span>
  );
}

/** The tokens of a whole conversation, once there are any. */
export function ConversationTokens({ usage }: { usage: Usage }) {
  const { text, hint } = useTokens()(usage);
  const c = useMessages().chat.tokens;
  if (usage.input === 0 && usage.output === 0) return null;
  return (
    <p
      className="text-center text-xs text-balance text-muted-foreground tabular-nums select-text"
      title={`${hint} ${c.replaced}`}
    >
      {c.total(text)}
    </p>
  );
}
