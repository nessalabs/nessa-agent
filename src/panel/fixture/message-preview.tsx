import type { AgentView } from "../../conversation"
import { ChatPreview } from "./chat-preview"

const written: AgentView = {
  viewId: "0123456789abcdef0123456789abcdef",
  version: "1.0",
  state: "open",
  kind: "message",
  message: {
    to: "Priya",
    text: "Running about 10 minutes late, sorry! Start without me and I’ll catch up.",
  },
  actions: [
    { id: "send", label: "Send", answer: "Send it." },
    { id: "shorter", label: "Shorter", answer: "Make it shorter." },
    { id: "drop", label: "Don’t send", answer: "Don’t send it." },
  ],
  fallback: "A message to Priya is ready.",
}
const mine = "Ten minutes late, sorry!\nStart without me."
const views: Record<string, AgentView> = {
  written,
  answered: { ...written, state: "answered", pressed: "send", words: mine },
}

export function MessagePreview({ name }: { name: string }) {
  const view = (Object.hasOwn(views, name) && views[name]) || written
  return (
    <ChatPreview
      asked="tell Priya I’m running late"
      answered="Here is a message you can send."
      running={false}
      shows={{ views: [view] }}
    />
  )
}
