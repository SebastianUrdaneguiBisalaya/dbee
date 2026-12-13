import type { Environment, EnvironmentColor } from "../ipc";

export const colorClasses: Record<EnvironmentColor, string> = {
  red: "bg-red-500",
  orange: "bg-orange-500",
  yellow: "bg-yellow-400",
  green: "bg-green-500",
  blue: "bg-blue-500",
  purple: "bg-purple-500",
};

// The color each environment starts with; the user can still choose another.
export const environmentColors: Record<Environment, EnvironmentColor> = {
  production: "red",
  staging: "yellow",
  development: "green",
};

// Washes of the same colors, light enough to keep the text readable in both themes.
export const tintClasses: Record<EnvironmentColor, string> = {
  red: "bg-red-500/20",
  orange: "bg-orange-500/20",
  yellow: "bg-yellow-400/25",
  green: "bg-green-500/20",
  blue: "bg-blue-500/20",
  purple: "bg-purple-500/20",
};
