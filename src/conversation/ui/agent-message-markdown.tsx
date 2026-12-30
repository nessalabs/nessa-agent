import * as React from "react"
import {
  MessageMarkdown,
  type MessageMarkdownProps,
} from "@nessa-ui/react/message-markdown"
import { agentMarkdownElements } from "./agent-markdown"

export function AgentMessageMarkdown({ components, ...props }: MessageMarkdownProps) {
  const drawn = React.useMemo(
    () => ({ ...agentMarkdownElements, ...components }),
    [components],
  )
  return <MessageMarkdown {...props} components={drawn} />
}
