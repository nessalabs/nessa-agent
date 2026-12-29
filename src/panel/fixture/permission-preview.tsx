import { configureStore } from "@reduxjs/toolkit"
import { Provider } from "react-redux"
import {
  AccessQuestion,
  PermissionQuestion,
  usePermissionAsks,
  type PermissionAsk,
} from "../../conversation"
import { permissionSamples } from "./permission-samples"

const store = configureStore({ reducer: () => ({}) })

const waiting = (failed: boolean) => [
  { reviewId: "f".repeat(32), toolName: "WebFetch", failed },
]

function Asked({ name }: { name: string }) {
  const permissions: readonly PermissionAsk[] = Object.hasOwn(permissionSamples, name)
    ? permissionSamples[name as keyof typeof permissionSamples]
    : []
  const ending = name === "ending"
  const asks = usePermissionAsks(
    {
      id: "preview",
      controlPending: false,
      serverConversationId: "preview",
      remote: {
        permissions: ending
          ? permissionSamples.page.map((ask) => ({
              ...ask,
              deadline: {
                waitMs: 300_000,
                dueAtMs: 40_000,
                effect: "deny" as const,
                reason: "",
                stopsTurn: false,
              },
            }))
          : [...permissions],
        reviewsWaiting:
          name === "loading" || name === "failed" ? waiting(name === "failed") : [],
        capabilities: { permissions: true },
      },
    },
    { gatewayAvailable: true, drawn: true },
  )
  return <PermissionQuestion asks={asks} agent="Claude" gatewayAvailable />
}

export function PermissionPreview({ name }: { name: string }) {
  if (name === "auto" || name === "full")
    return (
      <AccessQuestion
        agent="Claude"
        drawn
        onEnd={() => {}}
        ask={{
          askId: "preview",
          question: "Allow this chat to act without asking?",
          reason: "Many of these commands change files outside this chat’s folder.",
          choices: [{ label: "Approve" }, { label: "Not now" }],
          access: { mode: name, grants: ["Agents in this chat can run any command"] },
        }}
        state="asking"
        held={null}
        failure={null}
        onApprove={() => {}}
        onDecline={() => {}}
      />
    )
  return (
    <Provider store={store}>
      <Asked name={name} />
    </Provider>
  )
}
