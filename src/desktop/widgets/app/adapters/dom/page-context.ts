import type { PageContext } from "../../model/host-context"

const tokenFor: Readonly<Record<string, string>> = {
  "--color-background-primary": "--background",
  "--color-background-secondary": "--muted",
  "--color-background-tertiary": "--accent",
  "--color-background-inverse": "--foreground",
  "--color-background-danger": "--destructive",
  "--color-text-primary": "--foreground",
  "--color-text-secondary": "--muted-foreground",
  "--color-text-inverse": "--background",
  "--color-text-danger": "--destructive",
  "--color-border-primary": "--border",
  "--color-border-secondary": "--input",
  "--color-ring-primary": "--ring",
  "--font-sans": "--font-sans",
  "--font-mono": "--font-mono",
  "--border-radius-xs": "--radius-xs",
  "--border-radius-sm": "--radius-sm",
  "--border-radius-md": "--radius-md",
  "--border-radius-lg": "--radius-lg",
  "--border-radius-xl": "--radius-xl",
}

export function readPageContext(
  document: Document,
  platform: PageContext["platform"],
): PageContext {
  const view = document.defaultView
  const computed = view ? view.getComputedStyle(document.documentElement) : undefined
  const styles: Record<string, string> = {}
  for (const [variable, token] of Object.entries(tokenFor)) {
    const value = computed?.getPropertyValue(token).trim()
    if (value) styles[variable] = value
  }
  return {
    styles,
    timeZone: Intl.DateTimeFormat().resolvedOptions().timeZone,
    platform,
  }
}
