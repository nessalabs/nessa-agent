import type { Feature, PlayContext, State } from "@nessalabs/lightbox"
import { useContext, useState } from "react"
import type { AgentView } from "../../../conversation"
import { sampleSecretsGateway } from "../adapters/sample-secrets"
import { keysOfChat } from "../model/chat-keys"
import type { SavedSecret, SecretsGateway } from "../model/named-secrets"
import { ChatKeysView } from "./chat-keys-view"
import { KeyAskView } from "./key-ask-view"
import { SecretsContext, SecretsProvider, useChatKeys } from "./secrets-context"

export default {
  title: "Shared/Keys of a chat",
  about:
    "The keys an agent asks for, the ones its chat may use and the others, and giving one in the chat.",
  widths: [1280, 700, 420],
} satisfies Feature

const never = () => new Promise<never>(() => {})
const asks = (name: string, service: string, why: string): AgentView => ({
  viewId: name,
  version: "1.0",
  state: "open",
  kind: "key",
  key: { name, service, why },
  actions: [
    { id: "ready", label: "It is ready", answer: "Ready." },
    { id: "not_now", label: "Not now", answer: "Not now." },
  ],
  fallback: `This chat needs ${name}.`,
})
const stripe = asks("STRIPE_SECRET_KEY", "Stripe", "to take test payments")
const long = asks(
  "NORTHWIND_STOREFRONT_PREVIEW_ENVIRONMENT_SERVICE_ACCOUNT_KEY_01",
  "Northwind Storefront Preview Environment",
  "to read the winter campaign’s stock levels from the second warehouse and compare them",
)
const has: readonly SavedSecret[] = [
  {
    name: "OPENAI_API_KEY",
    service: "OpenAI",
    lastFour: "9f2K",
    keptIn: "vault",
    inSession: true,
  },
  { name: "DATABASE_URL", lastFour: "prod", keptIn: "memory", inSession: true },
]
const others: readonly SavedSecret[] = [
  { name: "RESEND_API_KEY", service: "Resend", lastFour: "a81c", keptIn: "vault" },
  {
    name: "NORTHWIND_STOREFRONT_PREVIEW_ENVIRONMENT_SERVICE_ACCOUNT_KEY_02",
    service: "Northwind Storefront Preview Environment",
    lastFour: "0000",
    keptIn: "vault",
  },
]

function Page({ views }: { views: readonly AgentView[] }) {
  const gateway = useContext(SecretsContext)
  const known = useChatKeys("chat")
  const keys = keysOfChat(known.saved, views)
  const [adding, setAdding] = useState(false)
  return gateway ? (
    <ChatKeysView
      gateway={gateway}
      sessionId="chat"
      known={known}
      keys={keys}
      adding={adding}
      onAdding={setAdding}
    >
      {keys.asked.map((view) => (
        <Card key={view.viewId} view={view} />
      ))}
    </ChatKeysView>
  ) : null
}

function Card({ view, isHere = true }: { view: AgentView; isHere?: boolean }) {
  return view.key ? (
    <KeyAskView
      view={{ ...view, key: view.key }}
      sessionId="chat"
      isHere={isHere}
      disabled={false}
      onAnswer={() => {}}
    />
  ) : null
}

const showing = (
  items: readonly SavedSecret[],
  views: readonly AgentView[] = [],
  changed: Partial<SecretsGateway> = {},
): State => ({
  render: () => (
    <SecretsProvider value={{ ...sampleSecretsGateway(items), ...changed }}>
      <div style={{ height: 720, display: "flex", flexDirection: "column" }}>
        <div className="artifact-toolbar" style={{ height: 56, flex: "none" }}>
          <span className="artifact-toolbar-title">Keys</span>
        </div>
        <Page views={views} />
      </div>
    </SecretsProvider>
  ),
})

const inChat = (
  view: AgentView,
  items: readonly SavedSecret[] = [],
  isHere = true,
  changed: Partial<SecretsGateway> = {},
): State => ({
  render: () => (
    <SecretsProvider value={{ ...sampleSecretsGateway(items), ...changed }}>
      <div className="workspace-agent-views" style={{ padding: 24 }}>
        <Card view={view} isHere={isHere} />
      </div>
    </SecretsProvider>
  ),
})

const locked = async () =>
  ({ ok: true, value: { items: has.slice(1), vaultLocked: true } }) as const

const pressing = (state: State, ...selectors: readonly string[]): State => ({
  ...state,
  play: async ({ find }: PlayContext) => {
    for (const selector of selectors) ((await find(selector)) as HTMLElement).click()
  },
})

export const AskedHadAndOther = showing([...has, ...others], [stripe])
export const HadOnly = showing(has)
export const LongestAsk = showing(others, [long])
export const None = showing([])
export const Adding = pressing(showing([]), ".chat-keys button")
export const VaultLocked = showing([], [stripe], { list: locked })
export const Looking = showing([], [], { list: never })
export const NotRead = showing([], [], {
  list: async () => ({ ok: false, why: "unanswered" }),
})
export const Refused = pressing(
  showing(others, [], { lend: async () => ({ ok: false, why: "audit_unavailable" }) }),
  ".chat-key-row button",
)
export const AskInChat = inChat(stripe)
export const AskWithNothingPasted = pressing(
  inChat(stripe),
  ".give-key button[type=submit]",
)
export const AskAlreadySaved = inChat(stripe, [
  { name: "STRIPE_SECRET_KEY", service: "Stripe", lastFour: "4242", keptIn: "vault" },
])
export const AskNotTold = inChat(stripe, [
  { name: "STRIPE_SECRET_KEY", lastFour: "4242", keptIn: "vault", inSession: true },
])
export const AskVaultLocked = inChat(stripe, [], true, { list: locked })
export const AskElsewhere = inChat(stripe, [], false)
export const AskAnswered = inChat({ ...stripe, state: "answered", pressed: "not_now" })
export const AskGiven = inChat({ ...stripe, version: "1.1" }, [
  { name: "STRIPE_SECRET_KEY", lastFour: "4242", keptIn: "vault", inSession: true },
])
