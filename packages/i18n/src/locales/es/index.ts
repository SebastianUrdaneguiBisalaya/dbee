import type { Messages } from "../../types";
import { desktop } from "./desktop";
import { landing } from "./landing";

/** Every Spanish message. A missing or extra key fails the type check. */
export const es: Messages = { landing, desktop };
