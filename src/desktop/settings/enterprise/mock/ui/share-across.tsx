import { useRef, useState, type KeyboardEvent } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { DesktopIcon } from "../../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuRadioGroup,
  MenuRadioItem,
} from "../../../../ui/menu"
import { PersonMark, TeamMark, peopleCount } from "../../../../teams"
import {
  discoverable,
  seenIn,
  orgOf,
  outwardBlock,
  shareBlock,
  type EnterpriseMock,
  type ShareBlock,
} from "../model/enterprise-mock"
import "../../../../teams/ui/teams.css"
import "../../../../shares/ui/shares.css"
import "./enterprise-mock.css"

export interface Offer {
  readonly key: string
  readonly kind: "person" | "team"
  readonly name: string
  readonly org: string
  readonly people?: number
}

type Access = "read" | "comment" | "use"
const accesses: readonly Access[] = ["read", "comment", "use"]
const accessLabels: Readonly<Record<Access, string>> = {
  read: "Can read",
  comment: "Can comment",
  use: "Can use",
}

const blocks: Readonly<Record<ShareBlock | "none", string | undefined>> = {
  none: undefined,
  sharing_out_off: "Sharing off",
  sharing_in_off: "Not accepting shares",
  view_too_old: "Paused",
  leaving: "Leaving",
}

function byTurns(offers: readonly Offer[]): readonly Offer[] {
  const groups = new Map<string, Offer[]>()
  for (const offer of offers)
    groups.set(offer.org, [...(groups.get(offer.org) ?? []), offer])
  const lists = [...groups.values()]
  const longest = Math.max(0, ...lists.map((list) => list.length))
  return Array.from({ length: longest }, (_, at) =>
    lists.flatMap((list) => list[at] ?? []),
  ).flat()
}

function offersOf(state: EnterpriseMock): readonly Offer[] {
  return byTurns([
    ...state.people.flatMap((person) => {
      const org = seenIn(state, person)
      return person.id !== state.you && person.standing === "active" && org
        ? [{ key: person.id, kind: "person" as const, name: person.name, org }]
        : []
    }),
    ...state.teams
      .filter((team) => discoverable(state, team.org))
      .map((team) => ({
        key: team.id,
        kind: "team" as const,
        name: team.name,
        org: team.org,
        people: team.people,
      })),
  ])
}

export function ShareAcrossDialog({
  state,
  workName,
  shared,
  onShare,
  onCancel,
}: {
  state: EnterpriseMock
  shared: readonly Offer[]
  workName: string
  onShare: (offers: readonly Offer[]) => void
  onCancel: () => void
}) {
  const [text, setText] = useState("")
  const [open, setOpen] = useState(true)
  const [access, setAccess] = useState<Access>("read")
  const [picked, setPicked] = useState<readonly Offer[]>([])
  const findRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLDivElement>(null)
  const pick = (offer: Offer) => {
    setPicked((was) => [...was, offer])
    setText("")
    findRef.current?.focus()
  }
  const step = (event: KeyboardEvent<HTMLElement>) => {
    if (event.key !== "ArrowDown" && event.key !== "ArrowUp") return
    const options = [
      ...(listRef.current?.querySelectorAll<HTMLButtonElement>(
        '[role="option"]:not(:disabled)',
      ) ?? []),
    ]
    if (options.length === 0) return
    event.preventDefault()
    const at = options.findIndex((each) => each === event.currentTarget)
    const next =
      event.key === "ArrowDown"
        ? (options[at + 1] ?? (at === -1 ? options[0] : undefined))
        : at <= 0
          ? undefined
          : options[at - 1]
    if (next) next.focus()
    else if (event.key === "ArrowUp") findRef.current?.focus()
  }
  const needle = text.trim().toLocaleLowerCase()
  const outward = outwardBlock(state)
  const hasAccess = (offer: Offer) => shared.some((each) => each.key === offer.key)
  const blockOf = (offer: Offer) =>
    hasAccess(offer) ? "Has access" : blocks[shareBlock(state, offer.org) ?? "none"]
  const shown = offersOf(state)
    .filter((offer) => !picked.some((each) => each.key === offer.key))
    .filter((offer) => needle !== "" || blockOf(offer) === undefined)
    .filter((offer) => needle === "" || offer.name.toLocaleLowerCase().includes(needle))
    .slice(0, 8)
  const ownName = orgOf(state, state.yourOrg)?.name ?? ""
  const outwardLine =
    outward === "view_too_old"
      ? `Sharing is paused. Only ${ownName} for now.`
      : outward === "sharing_out_off"
        ? `${ownName} doesn't share with other organizations.`
        : null
  const mark = (offer: Offer) =>
    offer.kind === "person" ? (
      <PersonMark id={offer.key} name={offer.name} />
    ) : (
      <TeamMark name={offer.name} />
    )
  return (
    <Dialog
      open
      size="lg"
      title={`Share ${workName}`}
      className="teams-dialog shares-dialog"
      onOpenChange={(next) => {
        if (!next) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            variant="inverse"
            size="30"
            disabled={picked.length === 0}
            onClick={() => onShare(picked)}
          >
            Share
          </Button>
        </>
      }
    >
      <div
        className="shares-picker"
        onBlur={(event) => {
          if (!event.currentTarget.contains(event.relatedTarget)) setOpen(false)
        }}
      >
        <div className="shares-field">
          {picked.map((offer) => (
            <span key={offer.key} className="shares-chip" data-picked={offer.key}>
              {mark(offer)}
              <span>{offer.name}</span>
              <button
                type="button"
                className="shares-chip-remove"
                aria-label={`Remove ${offer.name}`}
                onClick={() =>
                  setPicked((was) => was.filter((each) => each.key !== offer.key))
                }
              >
                <DesktopIcon name="close" />
              </button>
            </span>
          ))}
          <input
            className="shares-find"
            aria-label="Add people or teams"
            placeholder={picked.length === 0 ? "Add people or teams" : ""}
            value={text}
            autoFocus
            ref={findRef}
            onFocus={() => setOpen(true)}
            onKeyDown={step}
            onChange={(event) => {
              setText(event.target.value)
              setOpen(true)
            }}
          />
        </div>
        {open ? (
          <div
            className="teams-card shares-offers"
            role="listbox"
            aria-label="People and teams"
            ref={listRef}
          >
            {shown.length === 0 ? <p className="teams-empty">No one found</p> : null}
            {shown.map((offer) => {
              const block = blockOf(offer)
              const org = orgOf(state, offer.org)?.name ?? ""
              return (
                <button
                  key={offer.key}
                  type="button"
                  role="option"
                  aria-selected={false}
                  className="teams-choice"
                  data-share-offer={offer.key}
                  disabled={block !== undefined}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => {
                    if (!block) pick(offer)
                  }}
                  onKeyDown={step}
                >
                  {mark(offer)}
                  <span className="teams-row-text">
                    <span className="teams-row-name">{offer.name}</span>
                  </span>
                  <span className="teams-row-side">
                    {block ??
                      [
                        offer.people === undefined ? null : peopleCount(offer.people),
                        offer.org === state.yourOrg ? null : `In ${org}`,
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                  </span>
                </button>
              )
            })}
          </div>
        ) : null}
      </div>
      {outwardLine ? (
        <p className="teams-quiet enterprise-share-note" role="status">
          {outwardLine}
        </p>
      ) : null}
      <div className="teams-card shares-fields" data-flat>
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">Access</span>
          </span>
          <DropdownMenu>
            <DropdownMenuTrigger asChild>
              <button type="button" className="shares-row-status">
                <span>{accessLabels[access]}</span>
                <DesktopIcon name="chevronDown" />
              </button>
            </DropdownMenuTrigger>
            <DropdownMenuContent align="end">
              <MenuRadioGroup
                value={access}
                onValueChange={(next) => {
                  const chosen = accesses.find((each) => each === next)
                  if (chosen) setAccess(chosen)
                }}
              >
                {accesses.map((each) => (
                  <MenuRadioItem key={each} value={each}>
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
          <button type="button" className="shares-row-status">
            <span>No end date</span>
            <DesktopIcon name="chevronDown" />
          </button>
        </div>
      </div>
    </Dialog>
  )
}

export function SharedWork({
  state,
  workName,
}: {
  state: EnterpriseMock
  workName: string
}) {
  const [open, setOpen] = useState(true)
  const [shared, setShared] = useState<readonly Offer[]>([])
  return (
    <div className="teams-page enterprise-page">
      <header className="teams-head enterprise-head">
        <h2 className="teams-title">{workName}</h2>
        <Button variant="tinted" size="30" onClick={() => setOpen(true)}>
          Share…
        </Button>
      </header>
      <div className="teams-section">
        <div className="teams-section-head">
          <h3>Shared with</h3>
        </div>
        <div className="teams-card">
          {shared.length === 0 ? <p className="teams-empty">No one yet</p> : null}
          {shared.map((each) => (
            <div key={each.key} className="teams-item">
              {each.kind === "person" ? (
                <PersonMark id={each.key} name={each.name} />
              ) : (
                <TeamMark name={each.name} />
              )}
              <span className="teams-row-text">
                <span className="teams-row-name">{each.name}</span>
              </span>
              <span className="teams-row-side">
                {each.org === state.yourOrg ? null : `In ${orgOf(state, each.org)?.name}`}
              </span>
            </div>
          ))}
        </div>
      </div>
      {open ? (
        <ShareAcrossDialog
          state={state}
          workName={workName}
          shared={shared}
          onCancel={() => setOpen(false)}
          onShare={(offers) => {
            setShared((was) => [
              ...was,
              ...offers.filter((offer) => !was.some((each) => each.key === offer.key)),
            ])
            setOpen(false)
          }}
        />
      ) : null}
    </div>
  )
}
