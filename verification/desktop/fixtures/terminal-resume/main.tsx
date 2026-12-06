import { productBounds, type TerminalResumeState } from "@nessa/client"
import { createRoot } from "react-dom/client"
import { ClockProvider } from "../../../../src/clock"
import type { TerminalResumeGateway } from "../../../../src/desktop/settings/adapters/terminal-resume-gateway"
import SettingsSurface from "../../../../src/desktop/settings/ui/settings-surface"
import { TerminalResumeProvider } from "../../../../src/desktop/settings/ui/settings-wiring"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../src/desktop/styles.css"

// An equally full page can be the whole list or have older programs behind it.
const state: TerminalResumeState = {
  settings: { enabled: true, rules: [{ program: "nvim", action: "allow" }] },
  more: new URLSearchParams(location.search).has("older"),
  saved: Array.from({ length: productBounds.maxSavedTerminalPrograms }, (_, index) => ({
    terminalId: `t_${index.toString(16).padStart(32, "0")}`,
    title: `Project ${index + 1}`,
    command: "nvim",
    savedAtMs: index,
    comesBack: true,
    open: true,
  })),
}
const gateway: TerminalResumeGateway = {
  read: async () => state,
  set: async () => {
    throw new Error("This fixture only reads terminal settings")
  },
  forget: async () => {
    throw new Error("This fixture only reads terminal settings")
  },
}

createRoot(document.getElementById("root") as HTMLElement).render(
  <ClockProvider now={() => 0} elapsed={() => 0}>
    <TerminalResumeProvider gateway={gateway}>
      <SettingsSurface
        hostKind="browser"
        browserSurface
        tab="terminal-resume"
        onClose={() => {}}
      />
    </TerminalResumeProvider>
  </ClockProvider>,
)
