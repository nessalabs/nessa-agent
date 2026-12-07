/**
 * The window over a fake gateway (`fake-gateway.ts`) holding one
 * conversation whose turn has ended, with an MCP App's call in it (#436).
 * `app-review.mjs` drives it.
 *
 * What is the window's own: its composition beside a gateway and its apps
 * (`createDesktopDependencies`), the store and its startup, and
 * `DesktopWindow` with the providers `src/desktop/main.tsx` puts around it,
 * retyped here. What differs from the desktop app: a browser host, no app
 * sandbox (the app itself is not drawn, and its card says so), and nothing
 * inspectable.
 *
 * Nothing is waiting until the app calls a tool (`__appReview.call`): the
 * call goes through that composition (`dependencies.ts`) and the source's
 * `appCall` to the fake's `mcp.callTool`. Like the gateway, which opens a
 * review only once the call is admitted and on record (`app_calls.rs`), the
 * fake opens it later, and sends it as a frame of the conversation's
 * subscription: a window that does not follow the conversation never sees
 * it. Nothing in the list row moves. The person's answer is held to the
 * review: Allow on it answers the call with the server's result, Deny
 * refuses the call, and an answer to anything else leaves the review open
 * and the call waiting. The fake models one call at a time and refuses a
 * second while one waits. Every view passes the client's own validation
 * (`conversationView`) before the fake serves it.
 *
 * The app may send a message too (`__appReview.message`, #390): it goes
 * through the conversation port composition gives the app
 * (`app-messages.ts`) and the source's `appCall`, and the gateway opens its
 * review — what it asks is a message (`ask: "message"`), its command the
 * app's own tool and the message's words — the same moment later. Allowed,
 * the message is in the answer's own view as the person's turn written by
 * the app (`app` set), and the app's request is answered with its turn;
 * denied, it is refused as the gateway refuses it (`mcp_approval_denied`). A
 * context (`__appReview.context`) is taken at once and asks nobody.
 *
 * The sample workspace has no app reviews: its source scripts the agent's
 * turns, and an app's review is not one.
 */
import {
  permissionTargets,
  NessaMcpAppError,
  NessaRpcError,
  type AgentsApi,
  type AttachmentApi,
  type AuthApi,
  type GithubApi,
  type VoiceApi,
  type ConversationMessage,
  type ConversationPermission,
  type ConversationView,
  type CredentialApi,
  type McpAppsApi,
  type McpServersApi,
  type PairingApi,
} from "@nessa/client"
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { bounds } from "../../../../packages/nessa-client/src/generated/product"
import { conversationView } from "../../../../packages/nessa-client/src/protocol/conversation-validate"
import { createDesktopDependencies } from "../../../../src/desktop/dependencies"
import { makeDesktopStore } from "../../../../src/desktop/store"
import { DesktopIconFamilyProvider } from "../../../../src/desktop/ui/icons"
import { DesktopWindow } from "../../../../src/desktop/ui/desktop-window"
import { appPluginId, WidgetRegistryProvider } from "../../../../src/desktop/widgets"
import { ClockProvider, monotonicElapsed } from "../../../../src/clock"
import { followWorkspace, loadWorkspace } from "../../../../src/desktop/workspace"
import {
  fakeGateway,
  row,
  type Unkeyed,
  shownReview,
  view,
} from "../../../../src/desktop/workspace/adapters/gateway/fake-gateway"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../src/desktop/styles.css"

const conversation = "0b9a3c1e-5d2f-4a7b-8c6d-1e2f3a4b5c6d"
const server = "mcptest"
// The tool whose UI the app is: what its own message's review names.
const appTool = "show_rows"
// The app's own call, which drew it.
const app = { executionId: "run", toolId: "call-1", instanceId: "mount" }

const ended: ConversationMessage = {
  executionId: app.executionId,
  turn: 0,
  userText: "Show me the stale rows.",
  attachments: [],
  files: [],
  status: "completed",
  // The app's call, then what the agent said of it.
  parts: [
    {
      offset: 0,
      kind: "tool",
      text: "",
      toolId: app.toolId,
      noticeId: "",
    },
    {
      offset: 1,
      kind: "text",
      text: "Here they are.",
      toolId: "",
      noticeId: "",
    },
  ],
}

// The conversation's turns: the one that drew the app, then each message the
// app sent that the person allowed.
const turns: ConversationMessage[] = [ended]

// The names an allowed message's turn is labelled with: the app's own, or
// what a check asks for (`labelAs`) — the longest a gateway allows, say.
let labelled = { server, tool: appTool }
// The names a message's review says ask it: the app's own, or what a check
// asks for (`nameAs`) — names carrying bidi controls, say.
let asking = { server, tool: appTool }

/** The conversation's view at `revision`, with the app's review when one is open. */
function viewWith(
  revision: number,
  review?: Unkeyed<ConversationPermission>,
): ConversationView {
  const value = view(conversation, {
    revision: String(revision),
    messages: [...turns],
    tools: [
      {
        executionId: app.executionId,
        toolId: app.toolId,
        title: appTool,
        kind: "other",
        status: "completed",
        details: "",
        input: "{}",
        nativeHooks: "off",
        mcp: { server, tool: appTool, resourceUri: "ui://mcptest/rows.html" },
      },
    ],
    permissions: review ? [review] : [],
    approvalModes: [
      { id: "ask", name: "Ask", description: "Asks before each tool it runs." },
    ],
  })
  // Held to the client's own validation: a view a gateway may send.
  return conversationView(value, conversation)
}

/** The review the gateway opens for a destructive tool an app calls (`app_reviews.rs`). */
function reviewOf(permissionId: string, tool: string): Unkeyed<ConversationPermission> {
  return {
    executionId: app.executionId,
    permissionId,
    toolId: app.toolId,
    title: `An app asks to run ${tool} on ${server}`,
    toolName: tool,
    argumentsJson: "{}",
    origin: { kind: "app", server, tool },
    ask: "tool",
    options: [
      { id: "allow", label: "Allow", effect: "allow" },
      { id: "deny", label: "Deny", effect: "deny" },
    ],
  }
}

/**
 * The review the gateway opens for every message an app sends
 * (`app_reviews.rs`, `ReviewAsk::SendMessage`): its own tool, and the
 * message exactly as it would be sent.
 */
function messageReviewOf(
  permissionId: string,
  text: string,
): Unkeyed<ConversationPermission> {
  return {
    executionId: app.executionId,
    permissionId,
    toolId: app.toolId,
    title: `The ${asking.tool} app on ${asking.server} asks to send a message as you`,
    toolName: asking.tool,
    argumentsJson: JSON.stringify({ text }),
    origin: { kind: "app", ...asking },
    ask: "message",
    options: [
      { id: "allow", label: "Allow", effect: "allow" },
      { id: "deny", label: "Deny", effect: "deny" },
    ],
  }
}

const gateway = fakeGateway()
gateway.rows.set(
  conversation,
  row(conversation, { title: "Clean up the stale rows", preview: "Here they are." }),
)
gateway.views.set(conversation, viewWith(1))

// What became of the app's call: null before the app calls, "waiting", or
// the outcome the app was given.
let settled: string | null = null
let revision = 1
let reviews = 0
let waiting = false
let contexts = 0
// How long after a call the fake opens its review: admitted and on record.
const openingMs = 300

/**
 * Answers the app's call once the person answers its review, as the gateway
 * does; `landing` changes the conversation the answer's own view shows.
 */
function onAnswer(
  review: Unkeyed<ConversationPermission>,
  done: (allowed: boolean) => void,
  landing: (allowed: boolean) => void = () => {},
) {
  gateway.onceAnswer(async (normal, [target, option]) => {
    const ours =
      target.conversationId === conversation &&
      target.executionId === review.executionId &&
      target.permissionId === review.permissionId
    const chosen = review.options.find((each) => each.id === option)
    if (!ours || !chosen) {
      // Not this review's answer: it stays open, and the call waits.
      onAnswer(review, done, landing)
      return normal()
    }
    landing(chosen.effect === "allow")
    gateway.views.set(conversation, viewWith(++revision))
    const answered = await normal()
    gateway.publish(conversation)
    done(chosen.effect === "allow")
    return answered
  })
}

function denied(review: Unkeyed<ConversationPermission>) {
  return new NessaMcpAppError(
    conversation,
    review.permissionId,
    app,
    new NessaRpcError("mcp_approval_denied", "The person denied it"),
  )
}

const mcpApps = {
  callTool: (_conversation: string, _app: unknown, _server: string, tool: string) => {
    if (waiting)
      return Promise.reject(new Error("the fixture models one app call at a time"))
    waiting = true
    return new Promise((resolve, reject) => {
      const review = reviewOf(`app-review-${++reviews}`, tool)
      window.setTimeout(() => {
        gateway.views.set(conversation, viewWith(++revision, review))
        gateway.publish(conversation)
        onAnswer(review, (allowed) => {
          waiting = false
          if (allowed) resolve({ resultJson: '{"content":[]}' })
          else reject(denied(review))
        })
      }, openingMs)
    })
  },
  sendMessage: (_conversation: string, _app: unknown, _server: string, text: string) => {
    if (waiting)
      return Promise.reject(new Error("the fixture models one app call at a time"))
    waiting = true
    return new Promise((resolve, reject) => {
      const review = messageReviewOf(`app-review-${++reviews}`, text)
      const turn = `app-turn-${reviews}`
      window.setTimeout(() => {
        gateway.views.set(conversation, viewWith(++revision, review))
        gateway.publish(conversation)
        onAnswer(
          review,
          (allowed) => {
            waiting = false
            if (allowed) resolve({ executionId: turn })
            else reject(denied(review))
          },
          // Allowed, the message is the person's turn, written by the app.
          (allowed) => {
            if (!allowed) return
            turns.push({
              executionId: turn,
              turn: turns.length,
              userText: text,
              attachments: [],
              files: [],
              status: "completed",
              parts: [],
              app: {
                executionId: app.executionId,
                toolId: app.toolId,
                ...labelled,
              },
            })
          },
        )
      }, openingMs)
    })
  },
  updateModelContext: () => {
    contexts++
    return Promise.resolve({ requestId: `context-${contexts}`, applied: true })
  },
  releaseApp: () => Promise.resolve(),
} as unknown as McpAppsApi

// Settings' servers: this fixture never opens Settings, so nothing asks them.
const unused = () => Promise.reject(new Error("this fixture does not open Settings"))
const settingsParts = {
  mcpServers: {} as McpServersApi,
  pairing: {} as PairingApi,
  credentials: {} as CredentialApi,
  auth: {} as AuthApi,
  github: {} as GithubApi,
  voice: {} as VoiceApi,
  vault: {} as import("@nessa/client").VaultApi,
  // The Devices page is not opened here.
  devices: {} as import("@nessa/client").DevicesApi,
  // Settings › Teams is not opened here.
  groups: {} as import("@nessa/client").GroupApi,
  people: {} as import("@nessa/client").PeopleApi,
  shares: {} as import("@nessa/client").ShareApi,
  org: {} as import("@nessa/client").OrgApi,
  issues: {} as import("@nessa/client").IssueApi,
  // Read back only for a file a view names; none here does.
  attachments: {} as AttachmentApi,
  agents: {
    describe: unused,
    list: unused,
    installOptions: unused,
    install: unused,
    setNativeHooks: unused,
    setLaunchSource: unused,
    applyLaunchSources: unused,
  } as AgentsApi,
}

const dependencies = createDesktopDependencies({
  gateway: () =>
    Promise.resolve(Object.assign(gateway.client, { mcpApps }, settingsParts)),
  // No sandbox: the app itself is not drawn, and its card says so.
  apps: { sandbox: undefined, platform: "web" },
})
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
void store.dispatch(loadWorkspace())

Object.assign(window, {
  __appReview: {
    /** Probe correlation with an SDK-issued target that names another review. */
    answerOther(field: "conversationId" | "executionId" | "permissionId") {
      const listed = gateway.views.get(conversation)?.permissions[0]
      const open = listed && shownReview(listed.review)
      if (!open) throw new Error("no review is open")
      const other = {
        conversationId:
          field === "conversationId"
            ? "00000000-0000-4000-8000-000000000002"
            : conversation,
        permissions: [
          {
            ...open,
            executionId: field === "executionId" ? "other-turn" : open.executionId,
            permissionId: field === "permissionId" ? "other-review" : open.permissionId,
          },
        ],
      }
      return gateway.client.conversation.answer(permissionTargets(other)[0]!, "allow")
    },
    /** The app calls `tool`, as its bridge would: through the window's own plugin. */
    call(tool: string) {
      const plugin = dependencies.widgets.plugin(appPluginId(server))
      if (plugin?.kind !== "app") throw new Error("the app's plugin is not registered")
      settled = "waiting"
      void plugin.ports.server
        .callTool({ sessionId: conversation, server, app }, tool, {})
        .then((outcome) => {
          settled = outcome.kind
        })
    },
    /** The app sends `text` as the person (`ui/message`), as its bridge would. */
    message(text: string) {
      const port = conversationPort()
      settled = "waiting"
      void port
        .sendMessage({ sessionId: conversation, server, app }, [{ type: "text", text }])
        .then((outcome) => {
          settled = outcome.kind
        })
    },
    /** The app gives the model context (`ui/update-model-context`): taken at once. */
    context(text: string) {
      const port = conversationPort()
      settled = "waiting"
      void port
        .updateModelContext(
          { sessionId: conversation, server, app },
          { content: [{ type: "text", text }] },
          new AbortController().signal,
        )
        .then((outcome) => {
          settled = outcome.kind
        })
    },
    snapshot: () => {
      const listed = gateway.views.get(conversation)?.permissions[0]
      const open = listed && shownReview(listed.review)
      return {
        settled,
        // Every subscription the window opened: none at rest.
        asks: gateway.count("subscribe") + gateway.count("subscribeList"),
        // Every answer the gateway was sent, whichever review it named.
        answers: gateway.calls
          .filter((call) => call.method === "answer")
          .map(({ args: [target, optionId] }) => ({
            conversationId: target.conversationId,
            executionId: target.executionId,
            permissionId: target.permissionId,
            optionId,
          })),
        openReview: open?.permissionId ?? null,
        // The open review's own options, which the card's buttons must be.
        openOptions:
          open?.options.map((option) => ({
            id: option.id,
            label: option.label,
            effect: option.effect,
          })) ?? [],
        contexts,
      }
    },
    /** The server and tool the next allowed message's turn is labelled with. */
    labelAs(names: { server: string; tool: string }) {
      labelled = { ...names }
    },
    /** The server and tool the next message's review, and its turn, name. */
    nameAs(names: { server: string; tool: string }) {
      labelled = { ...names }
      asking = { ...names }
    },
    /** A tool's name with no break in it, as long as the gateway allows. */
    longestTool: "x".repeat(bounds.maxMcpNameBytes),
    /** The most bytes a tool's name may have (`maxMcpNameBytes`). */
    toolBound: bounds.maxMcpNameBytes,
    /** A message of words as long as the gateway takes (`maxMcpMessageBytes`). */
    longestMessage: longest(
      "Plot May next to April, then June ",
      bounds.maxMcpMessageBytes,
    ),
    /** A message of one word, with no break in it, as long as the gateway takes. */
    longestWord: "x".repeat(bounds.maxMcpMessageBytes),
    /** The most bytes a message may have (`maxMcpMessageBytes`). */
    messageBound: bounds.maxMcpMessageBytes,
  },
})

/** The app's conversation port, as composition gives it the app. */
function conversationPort() {
  const plugin = dependencies.widgets.plugin(appPluginId(server))
  if (plugin?.kind !== "app") throw new Error("the app's plugin is not registered")
  if (!plugin.ports.conversation) throw new Error("the app has no conversation port")
  return plugin.ports.conversation
}

/** `words` repeated to exactly `bytes` ASCII bytes, ending on a letter. */
function longest(words: string, bytes: number): string {
  return words.repeat(Math.ceil(bytes / words.length)).slice(0, bytes - 1) + "."
}

const container = document.getElementById("root")
if (!container) throw new Error("missing #root")
createRoot(container).render(
  <React.StrictMode>
    <Provider store={store}>
      <WidgetRegistryProvider registry={dependencies.widgets}>
        <ClockProvider now={dependencies.now} elapsed={monotonicElapsed()}>
          <DesktopIconFamilyProvider>
            <DesktopWindow hostKind="browser" browserSurface inspectable={false} />
          </DesktopIconFamilyProvider>
        </ClockProvider>
      </WidgetRegistryProvider>
    </Provider>
  </React.StrictMode>,
)
