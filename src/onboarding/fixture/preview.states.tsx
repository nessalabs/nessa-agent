import { flow, matrix, page, type Feature } from "@nessalabs/lightbox"
import type { SetupHandoff } from "../../host"
import { setupRecovery } from "../application/setup-recovery"
import { HandoffFailed } from "../ui/setup-gate"
import "../../styles.css"

export default {
  title: "Onboarding/Setup gate",
  about: "First run: which agents are ready, need a sign-in or are not installed.",
  widths: [1100],
} satisfies Feature

const setup = page("/setup-preview.html", {
  height: 760,
  ready: ".nessa-setup-sheet, .nessa-setup-alert",
})

export const AgentsMixed = { render: setup }

export const FirstRun = flow(setup, {
  "Choose an agent": ({ press }) => press("Get started"),
  "Ready agent picked": ({ press }) => press("Antigravity"),
  "Try the shortcut": ({ press }) => press("Continue"),
})

const endings = {
  "Panel did not open": { outcome: "panel-unavailable", cause: new Error("no panel") },
  "Setup not saved": { outcome: "setup-not-recorded", cause: new Error("refused") },
  "Window would not close": {
    outcome: "setup-close-failed",
    panelShown: true,
    cause: new Error("stuck"),
  },
} satisfies Record<string, SetupHandoff>

export const HandoffFailedScreens = matrix(
  {
    ending: Object.keys(endings) as (keyof typeof endings)[],
    closeFailed: [false, true],
  },
  ({ ending, closeFailed }) => {
    const recovery = setupRecovery(endings[ending])
    return recovery ? (
      <div style={{ blockSize: 520, display: "grid" }}>
        <HandoffFailed
          recovery={recovery}
          onRetry={() => {}}
          onSaveAgain={() => {}}
          onClose={() => {}}
          closeFailed={closeFailed}
        />
      </div>
    ) : null
  },
  { name: "Handoff failed", tags: ["error"] },
)
