import type { Feature, State } from "@nessalabs/lightbox"
import { AgentActionButton } from "./agent-action-card"
import { AgentMarkCard } from "./agent-mark-card"

export default {
  title: "Agents/Setup and recovery cards",
} satisfies Feature

const card = (
  agent: string,
  name: string,
  title: string,
  line: string | null,
  actions: readonly { label: string; primary?: boolean }[],
  closable = false,
): State => ({
  render: () => (
    <div style={{ maxWidth: 680 }}>
      <AgentMarkCard
        agent={agent}
        name={name}
        title={title}
        line={line ? <p>{line}</p> : undefined}
        onClose={closable ? () => {} : undefined}
        actions={actions.map((action) => (
          <AgentActionButton
            key={action.label}
            quiet={!action.primary}
            className={action.primary ? "is-primary" : undefined}
          >
            {action.label}
          </AgentActionButton>
        ))}
      />
    </div>
  ),
})

export const NotInstalled = card(
  "claude",
  "Claude",
  "Claude isn’t installed",
  null,
  [{ label: "Retry", primary: true }],
  true,
)

export const NotSignedIn = card(
  "codex",
  "Codex",
  "Codex isn’t signed in",
  null,
  [{ label: "Sign in", primary: true }, { label: "Retry" }],
  true,
)

export const LoginExpired = card(
  "claude",
  "Claude",
  "Your Claude login expired",
  "Sign in again, then try your message once more.",
  [{ label: "Sign in", primary: true }, { label: "Try again" }],
)

export const OpeningRefused = card(
  "codex",
  "Codex",
  "Error opening chat",
  "Retry continues this chat with a new agent.",
  [{ label: "Retry", primary: true }],
)
