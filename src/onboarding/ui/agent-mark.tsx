import { MARKS, type Mark } from "../../agents/vendors/marks"
import { agentChoice, type AgentId } from "../model/onboarding"

/** The mark the gateway's description names for `id`, if it names one. */
export function agentMarkId(id: AgentId): string | undefined {
  return agentChoice(id)?.description.mark
}

/** The published mark the gateway's description names for `id`, if one ships. */
function markOf(id: AgentId): Mark | undefined {
  const mark = agentMarkId(id)
  return mark !== undefined && Object.hasOwn(MARKS, mark) ? MARKS[mark] : undefined
}

/**
 * The drawing of an agent's mark and the colour its provider draws it in —
 * `currentColor` where the provider's own file says so — for a host that
 * draws the mark itself, in a colour of its choosing. None where no mark ships.
 */
export function agentMarkDrawing(
  id: AgentId,
): { readonly path: string; readonly fill: string } | undefined {
  return markOf(id)
}

/** The provider's mark for an agent, sized by its container's font size.
 *
 * Hidden from the accessibility tree either way: the agent's name is rendered
 * beside it, so announcing the mark would say the same word twice. */
export function AgentMark({ id, name }: { id: AgentId; name: string }) {
  const mark = markOf(id)
  if (!mark) {
    return (
      <span aria-hidden="true" className="nessa-text-3 font-medium">
        {name.slice(0, 1)}
      </span>
    )
  }
  return (
    <svg
      aria-hidden="true"
      viewBox="0 0 24 24"
      width="1em"
      height="1em"
      fillRule="evenodd"
      className="size-5 shrink-0"
    >
      {mark.colour ? (
        mark.colour.map((part) => <path key={part.d} d={part.d} fill={part.fill} />)
      ) : (
        <path d={mark.path} fill={mark.fill} />
      )}
    </svg>
  )
}
