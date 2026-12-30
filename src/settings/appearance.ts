import { stored } from "./stored";

export const APPEARANCES = ["system", "light", "dark"] as const;
export type Appearance = (typeof APPEARANCES)[number];

export function toAppearance(found: string | null): Appearance {
  return APPEARANCES.find((one) => one === found) ?? "system";
}

export const appearance = stored("read-aloud.appearance", toAppearance);

/** Puts the choice on the page. Without one the stylesheet goes by the system's setting. */
export function showAppearance(): void {
  const chosen = appearance.read();
  if (chosen === "system") delete document.documentElement.dataset["theme"];
  else document.documentElement.dataset["theme"] = chosen;
}

export function chooseAppearance(chosen: Appearance): void {
  appearance.write(chosen);
  showAppearance();
}
