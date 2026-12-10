import type { AgentsDescribeResult } from "@nessa/client"
import { createRoot } from "react-dom/client"
import described from "../../../protocol/defaults/agents-described.json"
import type { AgentReadinessSource } from "../application/ports"
import { learnAgents } from "../model/onboarding"
import { AgentSetupProvider, SelectedAgentSetup } from "../ui/selected-agent-setup"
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

const card = new URLSearchParams(window.location.search).get("card")

const cardAgents: AgentReadinessSource = {
  read: () =>
    Promise.resolve({
      ok: true,
      agents: {
        claude: "needs-authentication",
        codex: "not-installed",
        kiro: "needs-authentication",
      },
    }),
}

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  card === null ? (
    <SetupGate agents={agents} />
  ) : (
    <AgentSetupProvider
      source={{
        readiness: cardAgents,
        signIn: () => new Promise(() => {}),
        loginAvailable: () => Promise.resolve(true),
      }}
    >
      <main className="bg-background text-foreground flex min-h-screen items-center justify-center p-8">
        <div className="w-full max-w-[640px]" data-setup-card-preview>
          <SelectedAgentSetup agent={card} recovery />
        </div>
      </main>
    </AgentSetupProvider>
  ),
)
