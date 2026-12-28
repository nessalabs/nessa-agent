import * as React from "react"

import { messagesAfter, type MessagesTabState } from "../application/messages-tab"

export function useMessagesTab(onLeave: () => void) {
  const [messages, setMessages] = React.useState<MessagesTabState>("closed")
  const leave = React.useEffectEvent(onLeave)
  const shown = React.useRef(messages)
  React.useEffect(() => {
    if (shown.current === "viewing" && messages !== "viewing") leave()
    shown.current = messages
  }, [messages])
  const move = React.useCallback(
    (event: Parameters<typeof messagesAfter>[1]) =>
      setMessages((state) => messagesAfter(state, event)),
    [],
  )
  return { messages, move }
}
