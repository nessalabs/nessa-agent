import type { ReactNode } from "react"
import { Card } from "@nessa-ui/react/card"
import { ChatBubble, ChatMessage } from "@nessa-ui/react/chat-bubbles"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { StatusLabel, type StatusLabelTone } from "@nessa-ui/react/status-label"
import { noteAuthorLabel, noteStateLabel, personName, type Note } from "../model"

/** How a note's state reads at a glance; the words say what it is. */
const stateTones: Record<Note["deliveryState"], StatusLabelTone> = {
  recorded: "neutral",
  pending: "active",
  assigned: "good",
  retired: "bad",
}

/**
 * A note somebody left in the conversation, as its own row: who left it and
 * from where, where it stands, and what it says. It is not a turn, so a note
 * from another party is no chat bubble — a quiet card between the turns. The
 * owner's own note is their words, so it reads like their message: a bubble
 * with what they said and where it stands, and no ids.
 * What it says is shown as it was left, as plain text and not as markdown
 * (`transcript-note.test.tsx`), and a long word wraps rather than widening the
 * transcript (`transcript-notes.mjs`). The surface it was
 * left from is a name the window did not choose, so it is isolated from the
 * words around it.
 *
 * The one row for every transcript that shows notes: the panel's and the
 * desktop window's.
 */
export function TranscriptNote({
  note,
  bubble = kitBubble,
}: {
  note: Note
  /** The host's bubble for the person's own words; the kit's where not said. */
  bubble?: OwnWordsBubble
}) {
  const state = noteStateLabel(note)
  if (note.author.person !== undefined)
    return <CommentRow note={note} person={note.author.person} state={state} />
  if (note.author.kind === "owner")
    return <OwnerNote note={note} state={state} bubble={bubble} />
  return (
    <Card
      role="note"
      data-note={note.id}
      data-note-state={note.deliveryState}
      data-note-author={note.author.kind}
      className="min-w-0 gap-1 rounded-lg px-3 py-2 shadow-none"
    >
      <div className="flex min-w-0 flex-wrap items-center justify-between gap-x-3 gap-y-0.5">
        <p
          data-note-label
          className="m-0 min-w-0 font-sans nessa-text-1 text-muted-foreground [overflow-wrap:anywhere]"
        >
          {noteAuthorLabel(note.author).map((piece, index) =>
            typeof piece === "string" ? piece : <bdi key={index}>{piece.name}</bdi>,
          )}
        </p>
        {state === null ? null : (
          <StatusLabel data-note-status tone={stateTones[note.deliveryState]}>
            {state}
          </StatusLabel>
        )}
      </div>
      <p
        data-note-text
        dir="auto"
        className="m-0 min-w-0 font-sans nessa-text-2 whitespace-pre-wrap [overflow-wrap:anywhere]"
      >
        {note.text}
      </p>
    </Card>
  )
}

/**
 * How a host draws the person's own words: the bubble its transcript gives
 * their messages. The panel's is the kit's sent bubble.
 */
export type OwnWordsBubble = (words: ReactNode) => ReactNode

const kitBubble: OwnWordsBubble = (words) => (
  <ChatMessage tone="sent">
    <ChatBubble>{words}</ChatBubble>
  </ChatMessage>
)

/** The owner's own note: their words in the host's message bubble. */
function OwnerNote({
  note,
  state,
  bubble,
}: {
  note: Note
  state: string | null
  bubble: OwnWordsBubble
}) {
  return (
    <div
      role="note"
      data-note={note.id}
      data-note-state={note.deliveryState}
      data-note-author={note.author.kind}
      className="flex min-w-0 flex-col items-end gap-1"
    >
      <div className="flex items-center gap-2 font-sans nessa-text-1 text-muted-foreground">
        <span data-note-label>Note</span>
        {state === null ? null : (
          <StatusLabel data-note-status tone={stateTones[note.deliveryState]}>
            {state}
          </StatusLabel>
        )}
      </div>
      {bubble(
        <span data-note-text dir="auto" className="whitespace-pre-wrap">
          {note.text}
        </span>,
      )}
    </div>
  )
}

/**
 * A comment someone the chat is shared with left: one quiet line under the
 * turn it follows, their mark and name, then what they said.
 */
function CommentRow({
  note,
  person,
  state,
}: {
  note: Note
  person: string
  state: string | null
}) {
  return (
    <div
      role="note"
      data-note={note.id}
      data-note-state={note.deliveryState}
      data-note-author={note.author.kind}
      data-note-comment
      className="flex min-w-0 items-start gap-2 py-0.5"
    >
      <RandomAvatar
        className="size-4 flex-none translate-y-0.5"
        seed={person}
        name={personName({ you: note.author.you, displayName: note.author.personName })}
      />
      <p className="m-0 min-w-0 flex-1 font-sans nessa-text-1 text-muted-foreground [overflow-wrap:anywhere]">
        <bdi data-note-label className="font-medium text-foreground">
          {personName({ you: note.author.you, displayName: note.author.personName })}
        </bdi>{" "}
        commented:{" "}
        <span data-note-text dir="auto" className="whitespace-pre-wrap">
          {note.text}
        </span>
      </p>
      {state === null ? null : (
        <StatusLabel data-note-status tone={stateTones[note.deliveryState]}>
          {state}
        </StatusLabel>
      )}
    </div>
  )
}

/** The notes placed at one point of a transcript, in the order they were left; nothing for none. */
export function TranscriptNotes({ notes }: { notes: readonly Note[] }) {
  return notes.map((note) => <TranscriptNote key={note.id} note={note} />)
}
