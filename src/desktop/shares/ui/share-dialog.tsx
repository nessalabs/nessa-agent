import { useCallback, useEffect, useMemo, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "../../ui/menu"
import { useClock } from "../../../clock"
import { composing } from "../../ui/composing"
import { DesktopIcon } from "../../ui/icons"
import { OwnerMark, ReadFailure, type Shown } from "../../teams"
import type { SharesGateway } from "../adapters/shares-gateway"
import {
  accessLabels,
  candidateSubject,
  endChoices,
  endLabel,
  sameSubject,
  shareAccesses,
  subjectKey,
  subjectName,
  type CandidateOrganization,
  type Candidates,
  type SharedWork,
  type ShareAccess,
  type SharesRead,
  type ShareSubject,
} from "../model/shares"
import { shareChanged, shareRefusalText } from "../model/share-refusal"
import { PickDateDialog, ShareRow, type RowChange } from "./share-row"
import { useFreshShareCandidates, useWorkShares } from "./shares-context"
import "./shares.css"

/** One person or team the picker offers. */
interface Offer {
  readonly subject: ShareSubject
  readonly name: string
  readonly detail?: string
}

function offers(candidates: Candidates | undefined): readonly Offer[] {
  if (!candidates) return []
  const where = (organization: CandidateOrganization | undefined) =>
    organization ? `In ${organization.name}` : undefined
  return byTurns([
    ...candidates.people
      .filter((person) => !person.you)
      .map((person) => ({
        subject: candidateSubject("person", person),
        name: person.name,
        detail: where(person.organization),
      })),
    ...candidates.teams.map((team) => {
      const people =
        team.people === undefined
          ? undefined
          : team.people === 1
            ? "1 person"
            : `${team.people} people`
      return {
        subject: candidateSubject("group", team),
        name: team.name,
        detail:
          [people, where(team.organization)].filter(Boolean).join(" · ") || undefined,
      }
    }),
  ])
}

function byTurns(all: readonly Offer[]): readonly Offer[] {
  const organizations = new Map<string | undefined, Offer[]>([[undefined, []]])
  for (const offer of all) {
    const { organizationId } = offer.subject
    organizations.set(organizationId, [
      ...(organizations.get(organizationId) ?? []),
      offer,
    ])
  }
  const lists = [...organizations.values()]
  const longest = Math.max(...lists.map((list) => list.length))
  return Array.from({ length: longest }, (_, at) =>
    lists.flatMap((list) => list[at] ?? []),
  ).flat()
}

function matches(offer: Offer, needle: string): boolean {
  return (
    needle === "" ||
    offer.name.toLocaleLowerCase().includes(needle) ||
    offer.subject.id.toLocaleLowerCase().includes(needle)
  )
}

const SEARCH_AFTER_MS = 200

/**
 * The gateway's own matches for `needle`, for an organization too big for
 * one read of its people and teams; undefined while there is nothing to ask
 * or the answer for this needle has not come. An answer for an older needle
 * is dropped.
 */
function useSearch(
  needle: string,
  search: (query: string) => Promise<Candidates>,
): Candidates | undefined {
  const [found, setFound] = useState<{ needle: string; value: Candidates }>()
  useEffect(() => {
    if (needle === "") return
    let current = true
    const timer = window.setTimeout(() => {
      search(needle).then(
        (value) => {
          if (current) setFound({ needle, value })
        },
        () => {},
      )
    }, SEARCH_AFTER_MS)
    return () => {
      current = false
      window.clearTimeout(timer)
    }
  }, [needle, search])
  return found && found.needle === needle ? found.value : undefined
}

/**
 * Share… for a project, a chat or an issue: pick people or teams of the
 * organization, how much they may do and until when, then Share. A chat's or
 * an issue's dialog also lists who it is shared with now, each changeable in
 * place; a project's are on its Access page. The gateway decides whether
 * each share lands; a refusal is shown and the shares are read again.
 */
export function ShareDialog({
  gateway,
  work,
  workName,
  listShares,
  onDone,
}: {
  gateway: SharesGateway
  work: SharedWork
  workName: string
  /** Whether the dialog lists the work's current shares (a chat's or an issue's). */
  listShares: boolean
  onDone: (shared: boolean) => void
}) {
  const search = useCallback((query: string) => gateway.candidates(query), [gateway])
  const candidates = useFreshShareCandidates()
  const now = useClock()
  const [current, reread] = useWorkShares(gateway, work.kind, work.id)
  const known = candidates.kind === "read" ? candidates.value : undefined
  const held = current.kind === "read" ? current.value.shares : []
  const [picked, setPicked] = useState<readonly ShareSubject[]>([])
  const [access, setAccess] = useState<ShareAccess>("read")
  const [endsAtMs, setEndsAtMs] = useState<number | undefined>()
  const [picking, setPicking] = useState(false)
  const [sending, setSending] = useState(false)
  const [changing, setChanging] = useState<string | null>(null)
  const [why, setWhy] = useState<string | null>(null)
  const share = async () => {
    setSending(true)
    setWhy(null)
    try {
      for (const subject of picked)
        await gateway.change({
          work,
          subject,
          access,
          ...(endsAtMs === undefined ? {} : { endsAtMs }),
        })
      onDone(true)
    } catch (error) {
      setWhy(shareRefusalText(error))
      setSending(false)
      reread()
    }
  }
  const changeRow = (subject: ShareSubject, revision: number, change: RowChange) => {
    setChanging(subjectKey(subject))
    setWhy(null)
    gateway
      .change({
        work,
        subject,
        access: change.access,
        ...(change.access !== null && change.endsAtMs !== undefined
          ? { endsAtMs: change.endsAtMs }
          : {}),
        expectedRevision: revision,
      })
      .catch((error: unknown) => {
        setWhy(shareChanged(error) ? null : shareRefusalText(error))
      })
      .finally(() => {
        setChanging(null)
        reread()
      })
  }
  return (
    <Dialog
      open
      size="sm"
      title={`Share ${workName}`}
      className="teams-dialog shares-dialog"
      onOpenChange={(open) => {
        if (!open && !sending) onDone(false)
      }}
      footer={
        <>
          <Button
            variant="tinted"
            size="30"
            disabled={sending}
            onClick={() => onDone(false)}
          >
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={picked.length === 0 || sending}
            onClick={() => void share()}
          >
            Share
          </Button>
        </>
      }
    >
      <Picker
        candidates={candidates}
        held={held.filter((each) => !each.ended).map((each) => each.subject)}
        picked={picked}
        onPick={(subject) => setPicked((now) => [...now, subject])}
        onUnpick={(subject) =>
          setPicked((now) => now.filter((each) => !sameSubject(each, subject)))
        }
        disabled={sending}
        search={search}
      />
      <div className="teams-card shares-fields" data-flat>
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">Access</span>
          </span>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                className="shares-row-status"
                data-share-access-field
                disabled={sending}
              >
                <span>{accessLabels[access]}</span>
                <DesktopIcon name="chevronDown" />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <MenuRadioGroup
                value={access}
                onValueChange={(next) => {
                  const chosen = shareAccesses.find((each) => each === next)
                  if (chosen) setAccess(chosen)
                }}
              >
                {shareAccesses.map((each) => (
                  <MenuRadioItem key={each} value={each} data-access={each}>
                    {accessLabels[each]}
                  </MenuRadioItem>
                ))}
              </MenuRadioGroup>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">Ends</span>
          </span>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button
                type="button"
                className="shares-row-status"
                data-share-ends-field
                disabled={sending}
              >
                <span>{endLabel(endsAtMs)}</span>
                <DesktopIcon name="chevronDown" />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <MenuItem onSelect={() => setEndsAtMs(undefined)}>No end date</MenuItem>
              {endChoices(now()).map((choice) => (
                <MenuItem
                  key={choice.label}
                  onSelect={() => setEndsAtMs(choice.endsAtMs)}
                >
                  {choice.label}
                </MenuItem>
              ))}
              <MenuSeparator />
              <MenuItem onSelect={() => setPicking(true)}>Pick a date…</MenuItem>
            </DropdownMenuContent>
          </DropdownMenu>
        </div>
      </div>
      {listShares ? (
        <CurrentShares
          read={current}
          candidates={known}
          changing={changing}
          onChange={changeRow}
        />
      ) : null}
      <p className="teams-refusal" role="status">
        {why}
      </p>
      {picking ? (
        <PickDateDialog
          onPick={(ms) => {
            setPicking(false)
            setEndsAtMs(ms)
          }}
          onCancel={() => setPicking(false)}
        />
      ) : null}
    </Dialog>
  )
}

function CurrentShares({
  read,
  candidates,
  changing,
  onChange,
}: {
  read: Shown<SharesRead>
  candidates: Candidates | undefined
  changing: string | null
  onChange: (subject: ShareSubject, revision: number, change: RowChange) => void
}) {
  if (read.kind === "failed")
    return (
      <ReadFailure text="Who it’s shared with couldn’t be read." retry={read.retry} />
    )
  if (read.kind === "reading" || read.value.shares.length === 0) return null
  return (
    <div className="teams-section shares-current">
      <div className="teams-section-head">
        <h3>Shared with</h3>
      </div>
      <div className="teams-card" data-flat>
        {read.value.shares.map((share) => (
          <ShareRow
            key={subjectKey(share.subject)}
            share={share}
            candidates={candidates}
            busy={changing === subjectKey(share.subject)}
            onChange={(change) => onChange(share.subject, share.revision, change)}
          />
        ))}
      </div>
    </div>
  )
}

/**
 * Who to share with: chips for the picked, and a field that finds people and
 * teams of the organization as the person types. Someone the work is already
 * shared with is listed as Has access and cannot be picked again here.
 */
function Picker({
  candidates,
  held,
  picked,
  onPick,
  onUnpick,
  disabled,
  search,
}: {
  search: (query: string) => Promise<Candidates>
  candidates: Shown<Candidates>
  held: readonly ShareSubject[]
  picked: readonly ShareSubject[]
  onPick: (subject: ShareSubject) => void
  onUnpick: (subject: ShareSubject) => void
  disabled: boolean
}) {
  const [text, setText] = useState("")
  const [open, setOpen] = useState(false)
  const known = candidates.kind === "read" ? candidates.value : undefined
  const needle = text.trim().toLocaleLowerCase()
  const found = useSearch(known?.complete === false ? needle : "", search)
  const all = useMemo(() => offers(found ?? known), [found, known])
  const shown = all
    .filter((offer) => !picked.some((each) => sameSubject(each, offer.subject)))
    .filter((offer) => matches(offer, needle))
    .slice(0, 8)
  return (
    <div className="shares-picker">
      <div className="shares-field" data-disabled={disabled || undefined}>
        {picked.map((subject) => {
          const name = subjectName(subject, known)
          return (
            <span
              key={subjectKey(subject)}
              className="shares-chip"
              data-picked={subjectKey(subject)}
            >
              <OwnerMark owner={subject} name={name} />
              <span>{name}</span>
              <button
                type="button"
                className="shares-chip-remove"
                aria-label={`Remove ${name}`}
                disabled={disabled}
                onClick={() => onUnpick(subject)}
              >
                <DesktopIcon name="close" />
              </button>
            </span>
          )
        })}
        <input
          className="shares-find"
          data-share-find
          aria-label="Add people or teams"
          placeholder={picked.length === 0 ? "Add people or teams" : ""}
          value={text}
          disabled={disabled}
          onFocus={() => setOpen(true)}
          onBlur={() => setOpen(false)}
          onChange={(event) => {
            setText(event.target.value)
            setOpen(true)
          }}
          onKeyDown={(event) => {
            if (composing(event)) return
            if (event.key === "Backspace" && text === "" && picked.length > 0)
              onUnpick(picked[picked.length - 1] as ShareSubject)
            if (event.key === "Enter") {
              const first = shown.find(
                (offer) => !held.some((each) => sameSubject(each, offer.subject)),
              )
              if (first) {
                event.preventDefault()
                onPick(first.subject)
                setText("")
              }
            }
          }}
        />
      </div>
      {open ? (
        <div
          className="teams-card shares-offers"
          role="listbox"
          aria-label="People and teams"
        >
          {candidates.kind === "failed" ? (
            <ReadFailure
              text="Who it can be shared with couldn’t be read."
              retry={candidates.retry}
            />
          ) : shown.length === 0 ? (
            <p className="teams-empty">
              {candidates.kind === "reading" ? "Reading…" : "No one found"}
            </p>
          ) : (
            shown.map((offer) => {
              const has = held.some((each) => sameSubject(each, offer.subject))
              return (
                <button
                  key={subjectKey(offer.subject)}
                  type="button"
                  role="option"
                  aria-selected={false}
                  className="teams-choice"
                  data-share-offer={subjectKey(offer.subject)}
                  disabled={has}
                  onMouseDown={(event) => {
                    event.preventDefault()
                    if (has) return
                    onPick(offer.subject)
                    setText("")
                  }}
                >
                  <OwnerMark owner={offer.subject} name={offer.name} />
                  <span className="teams-row-text">
                    <span className="teams-row-name">{offer.name}</span>
                  </span>
                  <span className="teams-row-side">
                    {has ? "Has access" : (offer.detail ?? "")}
                  </span>
                </button>
              )
            })
          )}
        </div>
      ) : null}
    </div>
  )
}

export default ShareDialog
