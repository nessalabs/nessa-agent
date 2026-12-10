import type { Setup } from "@nessalabs/lightbox"
import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "./styles.css"

const theme = (name: string, dark: boolean) => ({
  name,
  apply: (document: Document) => document.documentElement.classList.toggle("dark", dark),
})

export default {
  themes: [theme("dark", true), theme("light", false)],
  widths: [320, 480, 720],
  wrap: (state) => (
    <div
      data-surface="window"
      style={{ background: "var(--background)", color: "var(--foreground)", padding: 16 }}
    >
      {state}
    </div>
  ),
} satisfies Setup
