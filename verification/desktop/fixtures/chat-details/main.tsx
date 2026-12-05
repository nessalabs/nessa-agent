import {
  ProductMethod,
  type AgentsApi,
  type AuthApi,
  type ConversationView,
  type CredentialApi,
  type GithubApi,
  type McpAppsApi,
  type McpServersApi,
  type OwnerDecision,
  type PairingApi,
  type VoiceApi,
} from "@nessa/client"
import * as React from "react"
import { createRoot } from "react-dom/client"
import { Provider } from "react-redux"
import { CodeBlockProvider } from "@nessa-ui/react/code-block"
import { createAttachmentApi } from "../../../../packages/nessa-client/src/presentation/attachment-api"
import { conversationView } from "../../../../packages/nessa-client/src/protocol/conversation-validate"
import { HeldFilesProvider } from "../../../../src/conversation"
import { ClockProvider, monotonicElapsed } from "../../../../src/clock"
import { createDesktopDependencies } from "../../../../src/desktop/dependencies"
import { makeDesktopStore } from "../../../../src/desktop/store"
import { InstalledAppsProvider } from "../../../../src/desktop/installed-apps/ui/installed-apps-context"
import { DesktopIconFamilyProvider } from "../../../../src/desktop/ui/icons"
import { DesktopWindow } from "../../../../src/desktop/ui/desktop-window"
import { WidgetRegistryProvider } from "../../../../src/desktop/widgets"
import {
  DecisionsProvider,
  followWorkspace,
  loadWorkspace,
} from "../../../../src/desktop/workspace"
import {
  fakeGateway,
  row,
  view,
} from "../../../../src/desktop/workspace/adapters/gateway/fake-gateway"
import { saveFile } from "../../../../src/host"

import "@fontsource-variable/geist"
import "@fontsource-variable/geist-mono"
import "../../../../src/desktop/styles.css"

type Artifact = ConversationView["artifacts"][number]

const chats = {
  full: "1a2b3c4d-0000-4000-8000-000000000001",
  waiting: "1a2b3c4d-0000-4000-8000-000000000002",
  empty: "1a2b3c4d-0000-4000-8000-000000000003",
  long: "1a2b3c4d-0000-4000-8000-000000000004",
} as const

const encode = (text: string) => new TextEncoder().encode(text)

async function picture(width: number, height: number, hue: number) {
  const canvas = document.createElement("canvas")
  canvas.width = width
  canvas.height = height
  const context = canvas.getContext("2d")
  if (!context) throw new Error("no 2d canvas")
  context.fillStyle = `hsl(${hue} 30% 18%)`
  context.fillRect(0, 0, width, height)
  context.fillStyle = `hsl(${hue} 60% 62%)`
  context.fillRect(width * 0.08, height * 0.1, width * 0.4, height * 0.8)
  context.fillStyle = `hsl(${hue + 40} 50% 50%)`
  context.fillRect(width * 0.52, height * 0.1, width * 0.4, height * 0.8)
  const blob = await new Promise<Blob | null>((resolve) =>
    canvas.toBlob(resolve, "image/png"),
  )
  if (!blob) throw new Error("the canvas made no picture")
  return new Uint8Array(await blob.arrayBuffer())
}

const plan = `# Pane layout plan

The chat area holds up to four conversations side by side.

## Decisions

- Panes keep fractions, so resizing the window keeps each pane's share.
- A dropped chat opens beside the pane under the pointer.
- Past four panes, the drop replaces that pane instead.

## Next

1. Measure the drag at 120 Hz.
2. Keep focus on the pane that was dropped.
`

type File = { name: string; mimeType: string; bytes: Uint8Array }

const files: File[] = [
  { name: "pane-layout-plan.md", mimeType: "text/markdown", bytes: encode(plan) },
  { name: "drop-target.png", mimeType: "image/png", bytes: await picture(640, 400, 210) },
  {
    name: "release-notes.md",
    mimeType: "text/markdown",
    bytes: encode(
      "# Release notes\n\n- Split panes keep their share.\n- Drag a chat to a pane's edge to open it beside.\n",
    ),
  },
  {
    name: "pane-sizes.csv",
    mimeType: "text/csv",
    bytes: encode("pane,width,share\n1,720,0.5\n2,360,0.25\n3,360,0.25\n"),
  },
  { name: "split-demo.mov", mimeType: "video/quicktime", bytes: encode("demo") },
  { name: "focus-ring.png", mimeType: "image/png", bytes: await picture(320, 200, 30) },
  {
    name: "drag-trace.json",
    mimeType: "application/json",
    bytes: encode(JSON.stringify({ frames: 240, over50ms: 0, medianMs: 6.2 }, null, 2)),
  },
  {
    name: "benchmarks.html",
    mimeType: "text/html",
    bytes: encode(
      "<!doctype html><title>Benchmarks</title><h1>Benchmarks</h1><p>Drag: 6.2 ms median.</p>",
    ),
  },
  {
    name: "pane-tests.log",
    mimeType: "text/plain",
    bytes: encode("ok 1 split\nok 2 drop\nok 3 focus\n"),
  },
  { name: "layout-v2.fig", mimeType: "application/octet-stream", bytes: encode("fig") },
  {
    name: "checklist.md",
    mimeType: "text/markdown",
    bytes: encode("# Checklist\n\n- [x] Split\n- [x] Drop\n- [ ] Focus\n"),
  },
  {
    name: "frame-budget.svg",
    mimeType: "image/svg+xml",
    bytes: encode(
      '<svg xmlns="http://www.w3.org/2000/svg" width="120" height="40"><rect width="120" height="40" fill="#3b82f6"/></svg>',
    ),
  },
]

async function digestOf(bytes: Uint8Array) {
  const hash = new Uint8Array(
    await crypto.subtle.digest("SHA-256", bytes as Uint8Array<ArrayBuffer>),
  )
  return `sha256:${[...hash].map((byte) => byte.toString(16).padStart(2, "0")).join("")}`
}

const held = new Map<string, Uint8Array>()
const artifacts: Artifact[] = await Promise.all(
  [...files].reverse().map(async (file) => {
    const digest = await digestOf(file.bytes)
    held.set(digest, file.bytes)
    return {
      lease: "lease",
      name: file.name,
      digest,
      mimeType: file.mimeType,
      size: file.bytes.byteLength,
      executionId: "run",
    }
  }),
)

function base64(bytes: Uint8Array) {
  let text = ""
  for (const byte of bytes) text += String.fromCharCode(byte)
  return btoa(text)
}

const attachments = createAttachmentApi(
  {
    async request(method: string, params: unknown) {
      if (method !== ProductMethod.ArtifactRead) throw new Error(`unexpected ${method}`)
      const range = params as {
        digest: string
        offset: number
        maxBytes: number
        size: number
      }
      const bytes = held.get(range.digest)
      if (!bytes) throw new Error("not held")
      const end = Math.min(range.offset + range.maxBytes, range.size)
      return { offset: range.offset, data: base64(bytes.subarray(range.offset, end)) }
    },
  } as never,
  { put: () => Promise.reject(new Error("this fixture uploads nothing")) },
  () => crypto.randomUUID(),
  (ms, elapsed) => {
    const id = window.setTimeout(elapsed, ms)
    return () => window.clearTimeout(id)
  },
)

const now = Date.now()
const minutes = (count: number) => now - count * 60_000

const asks = [
  {
    question: "Should a dropped chat replace the pane past four?",
    choices: [
      {
        label: "Replace it",
        consequence: "The pane under the pointer shows the dropped chat.",
      },
      { label: "Refuse the drop", consequence: "Nothing changes; the drop is ignored." },
    ],
    reason: "Four panes already fill a laptop screen.",
    answer: 0,
  },
  {
    question: "Keep pane widths as fractions?",
    choices: [
      { label: "Fractions", consequence: "Resizing the window keeps each pane's share." },
      {
        label: "Pixels",
        consequence: "Panes keep their width; the last one absorbs the change.",
      },
    ],
    reason: "Fractions survive a window resize.",
    answer: 0,
  },
  {
    question: "Open a dropped chat beside the pane under the pointer?",
    choices: [
      {
        label: "Beside it",
        consequence: "A new pane opens next to the one under the pointer.",
      },
      { label: "At the end", consequence: "A new pane always opens on the right." },
    ],
    reason: "It lands where the person is looking.",
    answer: 0,
  },
  {
    question: "Animate the split when a pane opens?",
    choices: [
      { label: "Yes, 160 ms", consequence: "Panes slide to their new widths." },
      { label: "No", consequence: "Panes jump to their new widths." },
    ],
    reason: "Short motion shows where the new pane came from.",
    answer: 0,
  },
  {
    question: "Show a drop placeholder while dragging?",
    choices: [
      { label: "Show it", consequence: "A dashed box marks where the chat will land." },
      { label: "Hide it", consequence: "Only the pointer shows the drop." },
    ],
    reason: "The placeholder makes the drop predictable.",
    answer: 1,
  },
  {
    question: "Ship split panes behind a setting first?",
    choices: [
      {
        label: "Ship to everyone",
        consequence: "Everyone gets split panes in the next build.",
      },
      {
        label: "Behind a setting",
        consequence: "Only people who turn it on see split panes.",
      },
    ],
    reason: "The drag has passed every check at 120 Hz.",
    answer: null,
  },
] as const

function decision(index: number, waiting: boolean): OwnerDecision {
  const each = asks[index]
  if (!each) throw new Error(`no ask ${index}`)
  const askedAtMs = minutes(10 + (asks.length - index) * 7)
  const ask = {
    askId: `ask-${index}`,
    question: each.question,
    choices: each.choices.map((choice) => ({ ...choice, undo: "easy" as const })),
    recommended: 0,
    reason: each.reason,
    askedAtMs,
  }
  if (waiting || each.answer === null) return { ask }
  const label = each.choices[each.answer]?.label ?? ""
  return {
    ask,
    outcome: {
      state: "decided",
      text: label,
      choice: each.answer,
      atMs: askedAtMs + 120_000,
    },
  }
}

const decided = [0, 1, 2, 3, 4].map((index) => decision(index, false)).reverse()
const decisions: Record<string, OwnerDecision[]> = {
  [chats.full]: decided,
  [chats.waiting]: [decision(5, true), ...decided],
  [chats.empty]: [],
  [chats.long]: decided,
}

const turn = (executionId: string, userText: string, reply: string) => ({
  turn: 0,
  executionId,
  userText,
  attachments: [],
  files: [],
  status: "completed" as const,
  parts: [{ offset: 0, kind: "text" as const, text: reply, toolId: "", noticeId: "" }],
})

const gateway = fakeGateway()
const titles: Record<string, string> = {
  [chats.full]: "Split panes",
  [chats.waiting]: "Split panes rollout",
  [chats.empty]: "New chat",
  [chats.long]: "Pane drag benchmarks",
}
const shared: Record<string, Artifact[]> = {
  [chats.full]: artifacts.slice(-2),
  [chats.waiting]: artifacts.slice(-2),
  [chats.empty]: [],
  [chats.long]: artifacts,
}
let order = 0
for (const id of Object.values(chats)) {
  order += 1
  const title = titles[id] ?? id
  const empty = id === chats.empty
  const waiting = decisions[id]?.find((each) => !each.outcome)
  gateway.rows.set(
    id,
    row(id, {
      title,
      preview: empty ? null : "Here is the plan and a picture of the drop target.",
      updatedAtMs: minutes(order),
      ...(waiting ? { ask: waiting.ask } : {}),
    }),
  )
  gateway.views.set(
    id,
    conversationView(
      view(id, {
        revision: "1",
        title,
        model: "claude-sonnet-4-5",
        messages: empty
          ? []
          : [
              turn(
                "run",
                "Plan how split panes should handle a dropped chat, and draw the drop target.",
                "Here is the plan and a picture of the drop target. Panes keep fractions, a dropped chat opens beside the pane under the pointer, and past four panes the drop replaces that pane.",
              ),
            ],
        artifacts: shared[id] ?? [],
        ...(empty
          ? {}
          : {
              lease: {
                state: "live" as const,
                revision: 1,
                environment: "here" as const,
                sandbox: "harness_default" as const,
                droppedEvents: 0,
              },
              runtime: {
                model: "claude-opus-5",
                provider: "anthropic",
                workspace: "/Users/sam/code/nessa-agent",
                agent: "claude",
                modelName: "Claude Opus 5",
                contextWindowTokens: 1_000_000,
                reasoning: true,
              },
            }),
      }),
      id,
    ),
  )
}

const client = Object.assign(gateway.client, {
  mcpApps: {} as McpAppsApi,
  mcpServers: {} as McpServersApi,
  pairing: {} as PairingApi,
  credentials: {} as CredentialApi,
  auth: {} as AuthApi,
  github: {} as GithubApi,
  voice: {} as VoiceApi,
  vault: {} as import("@nessa/client").VaultApi,
  devices: {} as import("@nessa/client").DevicesApi,
  // Settings › Teams is not opened here.
  groups: {} as import("@nessa/client").GroupApi,
  people: {} as import("@nessa/client").PeopleApi,
  shares: {} as import("@nessa/client").ShareApi,
  org: {} as import("@nessa/client").OrgApi,
  issues: {} as import("@nessa/client").IssueApi,
  attachments,
  agents: {} as AgentsApi,
})
Object.assign(client.conversation, {
  decisions: (conversationId: string) =>
    Promise.resolve({
      decisions:
        Object.entries(decisions).find(([id]) => conversationId.endsWith(id))?.[1] ?? [],
    }),
})

const dependencies = createDesktopDependencies({
  gateway: () => Promise.resolve(client),
  apps: { sandbox: undefined, platform: "web" },
})
const store = makeDesktopStore(dependencies)
store.dispatch(followWorkspace())
void store.dispatch(loadWorkspace())

const rootElement = document.getElementById("root")
if (!rootElement) throw new Error("missing #root")
createRoot(rootElement).render(
  <React.StrictMode>
    <Provider store={store}>
      <HeldFilesProvider read={dependencies.heldFiles} save={saveFile}>
        <InstalledAppsProvider gateway={dependencies.installedApps} installable>
          <DecisionsProvider source={dependencies.decisions}>
            <WidgetRegistryProvider registry={dependencies.widgets}>
              <ClockProvider now={dependencies.now} elapsed={monotonicElapsed()}>
                <DesktopIconFamilyProvider>
                  <CodeBlockProvider mode="dark">
                    <DesktopWindow
                      hostKind="browser"
                      browserSurface
                      inspectable={false}
                    />
                  </CodeBlockProvider>
                </DesktopIconFamilyProvider>
              </ClockProvider>
            </WidgetRegistryProvider>
          </DecisionsProvider>
        </InstalledAppsProvider>
      </HeldFilesProvider>
    </Provider>
  </React.StrictMode>,
)

Object.assign(window, { __chatDetails: { chats, titles } })
