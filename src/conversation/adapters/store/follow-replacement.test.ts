import { expect, it, vi } from "vitest"
import {
  following,
  type ConversationView,
  type ConversationViewFollowed,
  type FollowOptions,
} from "@nessa/client/internal"
import {
  FakeFollowGateway,
  FakeFollowTiming,
} from "../../../../packages/nessa-client/src/ports/follow-link-fake"
import { makeStore } from "../../../store"
import { createDependencies } from "../../../composition/dependencies"
import { scenarioEffects } from "../scenario/effects"
import { gatewayEffects, type ChatConnection } from "../gateway/effects"
import { bindConversation, controlConversation, followConversation } from "./slice"

function gatewayView(): ConversationView {
  return {
    questions: [],
    artifacts: [],
    artifactsTotal: 0,
    notes: [],
    unreadable: [],
    unreadableTruncated: false,
    handoffs: [],
    conversationId: "server",
    title: null,
    revision: "capabilities",
    serverNowMs: 1_700_000_000_000,
    approvalMode: "ask",
    model: "claude-sonnet-5",
    approvalModes: [
      {
        id: "ask",
        name: "Provider asks",
        description: "The provider asks where required.",
      },
    ],
    messages: [],
    pending: [],
    permissions: [],
    tools: [],
    capabilities: {
      queue: true,
      steer: true,
      resume: true,
      permissions: true,
      imageInput: false,
      agentFeatures: {
        permissionDenial: "supported_for_offered_permission_reviews",
        nativeHookSuppression: "unknown",
        nativeHooks: "off",
        compactionReporting: "unsupported_not_implemented",
        modelSwitchReporting: "unsupported_not_implemented",
        permissionDeferral: "unsupported_not_implemented",
        elicitationForwarding: "unknown",
        preToolPolicy: "unsupported_not_implemented",
        policyEndTurn: "unsupported",
        policyCloseSession: "unsupported",
        incomingElicitation: "unsupported",
      },
    },
    lifecycle: { phase: "attached" },
    truncated: false,
    earlier: false,
    queueComplete: true,
    transcriptState: "complete",
  }
}

it("P8: a tab followed while its after-command single read is opening still settles the control", async () => {
  type ViewLink = FakeFollowGateway<ConversationViewFollowed, unknown>
  const links: ViewLink[] = []
  const timing = new FakeFollowTiming()
  const client = {
    connectionState: { status: "connected" },
    conversationView: {
      follow(_id: string, options?: FollowOptions) {
        const link: ViewLink = new FakeFollowGateway()
        links.push(link)
        return following(link, timing, options)
      },
    },
  } as unknown as ChatConnection
  const effects = scenarioEffects("echo")
  const gateway = gatewayEffects(
    () => client,
    () => new Promise(() => {}),
    () => 0,
  )
  const store = makeStore(
    createDependencies({
      conversation: {
        ...effects,
        follow: gateway.follow,
        reorder: vi.fn(async () => "applied" as const),
      },
    }),
  )
  store.dispatch(bindConversation({ id: "c0", serverId: "server" }))
  let settled = false
  void store
    .dispatch(
      controlConversation({ id: "c0", control: { kind: "reorder", executionIds: [] } }),
    )
    .finally(() => (settled = true))
  // The control is answered and its result read once: the tab is not on screen.
  await vi.waitFor(() => expect(links).toHaveLength(1))
  // Switched to before that read's first view.
  void store.dispatch(followConversation("c0"))
  await vi.waitFor(() => expect(links).toHaveLength(2))
  expect(links.map((link) => link.listeners)).toEqual([0, 1])
  links[1]!.tell({
    whole: true,
    change: { cursor: { incarnation: "i", position: "1" }, view: gatewayView() },
  })
  await vi.waitFor(() => expect(settled).toBe(true))
  expect(store.getState().conversation.conversations[0]!.controlPending).toBe(false)
})
