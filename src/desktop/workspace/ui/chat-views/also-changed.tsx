import type { OtherChanges } from "../../model/changes"
import { ChatPill } from "../transcript/chat-pill"
import "./also-changed.css"

export function AlsoChanged({ others }: { others: OtherChanges }) {
  const rest = others.files - others.items.length
  return (
    <section className="also-changed" aria-labelledby="also-changed-title">
      <h3 id="also-changed-title">Also changed during this turn</h3>
      <ul>
        {others.items.map(({ path, sessionId }) => (
          <li key={path}>
            <code title={path}>{path}</code>
            {sessionId ? <ChatPill sessionId={sessionId} /> : <span>Not sure who</span>}
          </li>
        ))}
        {rest > 0 ? <li>{rest} more</li> : null}
      </ul>
    </section>
  )
}
