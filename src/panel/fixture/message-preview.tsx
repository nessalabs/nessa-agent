import { useState } from "react"
import {
  createPeople,
  createSendings,
  TextMessagesProvider,
  type AgentView,
  type KnownPerson,
  type SendingEnded,
} from "../../conversation"
import { ChatPreview } from "./chat-preview"

const words = {
  to: "Priya",
  text: "Running about 10 minutes late, sorry! Start without me and I’ll catch up.",
}
const written: AgentView = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: "open",
  kind: "message",
  message: words,
  actions: [
    { id: "send", label: "Send", answer: "Send it." },
    { id: "shorter", label: "Shorter", answer: "Make it shorter." },
    { id: "drop", label: "Don’t send", answer: "Don’t send it." },
  ],
  fallback: "A message to Priya is ready.",
}
const mine = "Ten minutes late, sorry!\nStart without me."
const PORTRAIT = `data:image/svg+xml,${encodeURIComponent(
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40"><rect width="40" height="40" fill="#d9b38c"/><circle cx="20" cy="16" r="8" fill="#6b4a35"/><rect x="6" y="27" width="28" height="20" rx="10" fill="#35556b"/></svg>',
)}`
const contacts: Record<string, KnownPerson> = {
  "+16045550142": { complete: true, names: ["Priya Raman"], picture: PORTRAIT },
  "+16045550177": { complete: true, names: ["Priya Raman", "Studio on Main Street"] },
}
const people = createPeople((address) =>
  Promise.resolve(contacts[address] ?? { complete: true, names: [] }),
)
const endings: Record<string, SendingEnded> = {
  refused: { kind: "notSent", why: "refused" },
  unknown: { kind: "unknown" },
}
const sending: AgentView = {
  ...written,
  message: { ...words, address: "+16045550142" },
  actions: written.actions?.map((action) =>
    action.id === "send" ? { ...action, sends: true } : action,
  ),
}
const goingTo = (address: string): AgentView => ({
  ...sending,
  message: { ...words, address },
})
const views: Record<string, AgentView> = {
  written,
  known: goingTo("+16045550142"),
  stranger: goingTo("+16045550199"),
  shared: goingTo("+16045550177"),
  refused: sending,
  unknown: sending,
  sent: { ...sending, state: "answered", pressed: "send" },
  answered: { ...written, state: "answered", pressed: "send", words: mine },
}

export function MessagePreview({ name }: { name: string }) {
  const view = (Object.hasOwn(views, name) && views[name]) || written
  const ends = (Object.hasOwn(endings, name) && endings[name]) || {
    kind: "sent",
    text: written.message?.text ?? "",
  }
  const [sendings] = useState(() => createSendings(() => Promise.resolve(ends)))
  return (
    <TextMessagesProvider value={{ people, sendings }}>
      <ChatPreview
        asked="tell Priya I’m running late"
        answered="Here is a message you can send."
        running={false}
        shows={{ views: [view] }}
      />
    </TextMessagesProvider>
  )
}
