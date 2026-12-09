/**
 * The real setup window over a readiness answer where agents are not ready,
 * for the visual coherence screens. Claude needs signing in, so its row says
 * why inline; Codex is not installed and has a download, so its place is the
 * download card; Antigravity is ready, so choosing it fills its radio. The
 * screen's `open` step walks from the welcome to the picker and chooses it.
 */
import type { AgentsDescribeResult } from "@nessa/client"
import { createRoot } from "react-dom/client"
import described from "../../../protocol/defaults/agents-described.json"
import type { AgentInstallations } from "../application/agent-installations"
import type { AgentReadinessSource } from "../application/ports"
import { learnAgents } from "../model/onboarding"
import { SetupGate } from "../ui/setup-gate"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"

learnAgents(described as AgentsDescribeResult)

const agents: AgentReadinessSource = {
  read: () =>
    Promise.resolve({
      ok: true,
      agents: {
        claude: "needs-authentication",
        codex: "not-installed",
        antigravity: "ready",
      },
    }),
}

const installations: AgentInstallations = {
  subscribe: () => () => {},
  offers: () =>
    Promise.resolve([{ agent: "codex", archiveBytes: 48_000_000, installed: false }]),
  // Never settles: the screen is the picker before anything is downloaded.
  install: () => new Promise(() => {}),
}

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(<SetupGate agents={agents} installations={installations} />)
