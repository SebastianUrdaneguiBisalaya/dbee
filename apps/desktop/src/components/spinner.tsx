import { Spinner as Icon } from "@dbee/ui/components/spinner";

import { useMessages } from "../stores/locale";

/** The spinner, announced in the language of the app. */
export function Spinner(props: Omit<React.ComponentProps<typeof Icon>, "aria-label">) {
  const label = useMessages().common.loading;
  return <Icon aria-label={label} {...props} />;
}
