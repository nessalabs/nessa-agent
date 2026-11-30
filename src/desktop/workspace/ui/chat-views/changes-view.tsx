import type { ChatView } from "../../model/chat-details"
import type { ViewFrame } from "./view-frame"

export function ChangesView(_: {
  view: Extract<ChatView, { kind: "changes" }>
  frame: ViewFrame
}) {
  return null
}
