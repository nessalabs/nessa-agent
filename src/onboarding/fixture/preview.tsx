import type { AgentsListDetailsResult } from "@nessa/client/internal"
import { createRoot } from "react-dom/client"
import described from "../../../protocol/defaults/agents-described.json"
import type { AgentReadinessSource } from "../application/ports"
import { learnAgents } from "../model/onboarding"
import { SetupGate } from "../ui/setup-gate"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"

learnAgents(described as AgentsListDetailsResult)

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

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(<SetupGate agents={agents} />)
