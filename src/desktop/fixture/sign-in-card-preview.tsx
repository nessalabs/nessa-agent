import type { AgentsListDetailsResult } from "@nessa/client/internal"
import { createRoot } from "react-dom/client"
import described from "../../../protocol/defaults/agents-described.json"
import { learnAgents } from "../../onboarding/model/onboarding"
import { ProviderSignInCard } from "../../provider-authentication/ui/provider-sign-in"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../styles.css"
import "../styles.css"

learnAgents(described as AgentsListDetailsResult)

const agent = new URLSearchParams(window.location.search).get("agent") ?? "claude"

const element = document.getElementById("root")
if (!element) throw new Error("The fixture root is absent")
createRoot(element).render(
  <main className="mx-auto max-w-[640px] p-10" aria-label="Expired sign-in">
    <ProviderSignInCard
      provider={agent}
      onSignIn={() => new Promise(() => {})}
      canSignIn={() => Promise.resolve(true)}
      onRetry={() => new Promise(() => {})}
    />
  </main>,
)
