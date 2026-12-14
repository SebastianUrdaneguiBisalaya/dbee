import { cn } from "cn";
import { Loader2Icon } from "lucide-react";

// The label is required: this package has no text of its own to name it.
function Spinner({ className, ...props }: React.ComponentProps<"svg"> & { "aria-label": string }) {
  return (
    <Loader2Icon
      data-slot="spinner"
      role="status"
      className={cn("size-4 animate-spin", className)}
      {...props}
    />
  );
}

export { Spinner };
