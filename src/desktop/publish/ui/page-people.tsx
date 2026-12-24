import { useEffect, useState, type Dispatch, type SetStateAction } from "react"
import { ChevronLeft } from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { useNow } from "../../../clock"
import { useHeld } from "../../cloud"
import { dayAndTime } from "../../model/day-label"
import { everyRow } from "../application/every-row"
import type { PublishSource } from "../application/ports"
import type { AnyoneRole, ContentCopy, PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import { openChange, pageAsPressed, peopleAsPressed } from "../model/share"
import { accessNames, SettingRow } from "./access-rows"
import { SharingNote, isBusy } from "./change-note"
import { PersonRow, roleNames } from "./person-row"
import { Pick } from "./pick"
import { ReadShown } from "./read-shown"
import { dropRefusal, type Sharing } from "./use-sharing"
import "./publish.css"

interface PeopleProps {
  readonly sharing: Sharing
  readonly page: PublishedPage
  readonly people: readonly PagePerson[] | null
  readonly email: TypedEmail
}

export type TypedEmail = readonly [string, Dispatch<SetStateAction<string>>]

export function AddByEmail({
  label,
  disabled,
  refused,
  typed: [email, setEmail],
  onAdd,
}: {
  label: string
  typed: TypedEmail
  refused?: string | undefined
  disabled: boolean
  onAdd: (email: string) => boolean
}) {
  useEffect(() => {
    if (refused !== undefined) setEmail((typed) => typed || refused)
  }, [refused, setEmail])
  const asked = email.trim()
  const good = /^\S+@\S+\.\S+$/.test(asked)
  return (
    <form
      className="publish-field"
      onSubmit={(event) => {
        event.preventDefault()
        if (good && !disabled && onAdd(asked)) setEmail("")
      }}
    >
      <input
        type="email"
        aria-label={label}
        placeholder={label}
        value={email}
        autoComplete="off"
        onChange={(event) => setEmail(event.target.value)}
      />
      <Button type="submit" variant="inverse" size="28" disabled={!good || disabled}>
        Add
      </Button>
    </form>
  )
}

export function PeopleList({ people, ...props }: PeopleProps) {
  return people === null ? (
    <p className="publish-lead">Adding people isn’t available yet.</p>
  ) : (
    <ReadPeople {...props} people={people} />
  )
}

function ReadPeople({
  sharing,
  page,
  people,
  email,
}: PeopleProps & { people: readonly PagePerson[] }) {
  const { change } = sharing
  const busy = isBusy(sharing)
  const { pageId } = page
  const { on, change: overTogether } = page.together
  const pressed = openChange(change)
  const { anyone } = pageAsPressed(page, pressed).together
  return (
    <>
      <AddByEmail
        label="Add someone by email"
        typed={email}
        disabled={busy}
        refused={
          change.kind === "refused" && change.change.kind === "invite"
            ? change.change.email
            : undefined
        }
        onAdd={(email) => sharing.send({ kind: "invite", pageId, email, role: "edit" })}
      />
      <ul className="publish-rows">
        {page.kind === "app" && anyone ? (
          <li>
            <SettingRow name={accessNames[page.access]}>
              <Pick<AnyoneRole>
                value={anyone}
                names={roleNames}
                label={`What ${accessNames[page.access].toLowerCase()} can do`}
                disabled={busy}
                onPick={(next) =>
                  sharing.send({
                    kind: "set_together",
                    pageId,
                    on,
                    anyone: next,
                    overTogether,
                  })
                }
              />
            </SettingRow>
          </li>
        ) : null}
        {peopleAsPressed(people, pressed).map((person) => {
          const over = { pageId, personId: person.personId, overPerson: person.revision }
          return (
            <PersonRow
              key={person.personId}
              person={person}
              disabled={busy}
              onRole={(role) => sharing.send({ kind: "set_role", ...over, role })}
              {...(person.role === "build"
                ? {}
                : { onRemove: () => sharing.send({ kind: "remove_person", ...over }) })}
            />
          )
        })}
      </ul>
      <SharingNote sharing={sharing} />
    </>
  )
}

export function AppPeople({ source, ...props }: PeopleProps & { source: PublishSource }) {
  const [copies, setCopies] = useState(false)
  const show = (next: boolean) => {
    dropRefusal(props.sharing)
    setCopies(next)
  }
  if (copies)
    return (
      <>
        <div className="publish-crumb">
          <Button
            variant="ghost"
            size="icon-sm"
            label="Back to people"
            onClick={() => show(false)}
          >
            <ChevronLeft />
          </Button>
          <span>Earlier copies</span>
        </div>
        <EarlierCopies source={source} sharing={props.sharing} page={props.page} />
      </>
    )
  return (
    <>
      <PeopleList {...props} />
      <div className="publish-foot">
        <span />
        <button type="button" className="publish-text" onClick={() => show(true)}>
          Earlier copies
        </button>
      </div>
    </>
  )
}

function EarlierCopies({
  source,
  sharing,
  page,
}: Omit<PeopleProps, "people" | "email"> & { source: PublishSource }) {
  const { pageId } = page
  const now = useNow(60_000)
  const { read } = useHeld<{
    readonly copies: readonly ContentCopy[]
    readonly over: number
  }>(`copies:${pageId}`, {
    read: async () => {
      const { together } = await source.page(pageId)
      const copies = await everyRow(async (after) => {
        const { copies: rows, next } = await source.contentCopies(pageId, after)
        return { rows, next }
      })
      return { copies, over: together.change }
    },
    follow: (changed) => source.follow(changed),
  })
  return (
    <ReadShown read={read}>
      {({ copies, over }) => (
        <>
          {copies.length === 0 ? (
            <p className="publish-lead">
              Nessa keeps copies of what people add as they use it. There are none yet.
            </p>
          ) : null}
          <ul className="publish-rows">
            {copies.map(({ copyId, atMs: at, by }) => (
              <li key={copyId} className="publish-row">
                <span className="publish-row-text">
                  <span className="publish-row-name">{dayAndTime(at, now)}</span>
                  {by === undefined ? null : <small>Kept before {by} went back</small>}
                </span>
                <Button
                  variant="tinted"
                  size="28"
                  disabled={isBusy(sharing)}
                  onClick={() =>
                    sharing.send({
                      kind: "go_back_to_content",
                      pageId,
                      copyId,
                      overTogether: over,
                    })
                  }
                >
                  Go back to this
                </Button>
              </li>
            ))}
          </ul>
          <SharingNote
            sharing={sharing}
            staleShown={read.kind === "read" && read.stale !== undefined}
          />
        </>
      )}
    </ReadShown>
  )
}
