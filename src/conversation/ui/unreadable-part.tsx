export const UNREADABLE_SENTENCE = "Couldn't read this part of the conversation"

export const UNREADABLE_MORE_SENTENCE = "More parts of this conversation couldn't be read"

export function UnreadablePartLine({ part }: { part: { id: string } }) {
  return (
    <p
      data-unreadable={part.id}
      data-unreadable-report=""
      className="m-0 min-w-0 font-sans nessa-text-1 text-muted-foreground [overflow-wrap:anywhere]"
    >
      {UNREADABLE_SENTENCE}
    </p>
  )
}

export function UnreadableParts({ parts }: { parts: readonly { id: string }[] }) {
  return parts.map((part) => <UnreadablePartLine key={part.id} part={part} />)
}

export function UnreadableOverflowLine() {
  return (
    <p
      data-unreadable-overflow=""
      className="m-0 min-w-0 font-sans nessa-text-1 text-muted-foreground [overflow-wrap:anywhere]"
    >
      {UNREADABLE_MORE_SENTENCE}
    </p>
  )
}
