import type { Setup } from "@nessalabs/lightbox"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "./styles.css"
import { inventory } from "./lightbox/inventory"

const theme = (name: string, dark: boolean) => ({
  name,
  apply: (document: Document) => document.documentElement.classList.toggle("dark", dark),
})

const regions: readonly (readonly [string, string])[] = [
  [".workspace-sidebar", "Sidebar"],
  [".workspace-list", "Session list"],
  [".workspace-pane", "Chat pane"],
  [".workspace-panel", "Right panel"],
  [".workspace-overview-layer", "Agents overview"],
  [".workspace-dock", "Composer dock"],
  [".workspace-switcher", "Quick switcher"],
  [".settings", "Settings"],
]

export default {
  themes: [theme("dark", true), theme("light", false)],
  widths: [320, 480, 720],
  inventory,
  layers: {
    selector: regions.map(([selector]) => selector).join(", "),
    name: (element) => regions.find(([selector]) => element.matches(selector))?.[1],
  },
  wrap: (state) => (
    <div
      data-surface="window"
      style={{ background: "var(--background)", color: "var(--foreground)", padding: 16 }}
    >
      {state}
    </div>
  ),
} satisfies Setup
