import type { AgentsDescribeResult } from "@nessa/client"
import { createRoot } from "react-dom/client"
import described from "../../../protocol/defaults/agents-described.json"
import { ClockProvider } from "../../clock"
import type {
  AgentApiKeySink,
  AgentReadinessSource,
} from "../../onboarding/application/ports"
import { learnAgents } from "../../onboarding/model/onboarding"
import { AgentSetupProvider } from "../../onboarding/ui/selected-agent-setup"
import { Home } from "../ui/home"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import "../styles.css"
import "../workspace/ui/panes/panes.css"
import "../workspace/ui/panes/conversation.css"

learnAgents(described as AgentsDescribeResult)

const readiness: AgentReadinessSource = {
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

const apiKeys: AgentApiKeySink = {
  save: () => new Promise(() => {}),
}

const providers: Record<string, string> = {
  claude: "anthropic",
  codex: "openai",
  kiro: "kiro",
}

const agent = new URLSearchParams(window.location.search).get("agent") ?? "codex"
const provider = Object.hasOwn(providers, agent) ? providers[agent] : "openai"
const now = 1_700_000_000_000

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  <ClockProvider now={() => now} elapsed={() => 0}>
    <AgentSetupProvider
      source={{
        apiKeys,
        readiness,
        signIn: () => new Promise(() => {}),
        loginAvailable: () => Promise.resolve(true),
      }}
    >
      <article className="workspace-pane h-screen" aria-label="New session">
        <div className="workspace-pane-body">
          <div className="workspace-pane-home">
            <Home
              model={{ provider, modelId: "preview" }}
              models={[]}
              text=""
              onTextChange={() => {}}
            />
          </div>
        </div>
      </article>
    </AgentSetupProvider>
  </ClockProvider>,
)
