import * as React from "react"

import { ConversationList } from "../../conversation"
import { MESSAGES_TAB_ID } from "../application/messages-tab"

export function MessagesTab(props: React.ComponentProps<typeof ConversationList>) {
  return (
    <div
      className="nessa-messages-tab"
      role="tabpanel"
      id={`chat-tab-panel-${MESSAGES_TAB_ID}`}
      aria-label="Messages"
    >
      <div className="nessa-messages-pane">
        <ConversationList {...props} />
      </div>
    </div>
  )
}
