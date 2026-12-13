import { tintClasses } from "#lib/colors";
import { Badge } from "@dbee/ui/components/badge";
import { cn } from "@dbee/ui/lib/utils";

import type { Environment, EnvironmentColor } from "../../ipc";
import { useMessages } from "../../stores/locale";

/** The environment of a connection in words, so it does not depend on knowing its color. */
export function EnvironmentBadge({
  environment,
  color,
}: {
  environment: Environment;
  color: EnvironmentColor | null;
}) {
  const t = useMessages().common;

  return (
    <Badge variant="outline" className={cn("font-semibold uppercase", color && tintClasses[color])}>
      {t.environments[environment]}
    </Badge>
  );
}
