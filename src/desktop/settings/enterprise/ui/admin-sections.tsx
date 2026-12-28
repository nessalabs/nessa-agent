import { useCallback, useContext, useRef, useState } from "react"
import { useNow } from "../../../../clock"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  PersonMark,
  RadioList,
  ReadFailure,
  TeamMark,
  useAnsweredTeamRead,
  useTeamRead,
  type Shown,
} from "../../../teams"
import { IconButton } from "../../../ui/icon-button"
import { notThereCode } from "../model/admin-call"
import {
  addAdmin,
  PEOPLE_PAGE,
  type AdminRow,
  type DirectoryPerson,
  type InviteRow,
  type SentInvite,
} from "../model/enterprise-admin"
import { codeOf, type EnterpriseAdmin } from "../adapters/enterprise-admin"
import { CallStatus, useAdminChanges } from "./admin-changes"
import { DialogStep, TextInput } from "./dialog-step"
import { EnterpriseAdminContext } from "./enterprise-admin-context"
import { JoinDialog } from "./join-dialog"

const DAY_MS = 86_400_000
export const inviteLifetimeMs = 7 * DAY_MS

const gone = (shown: Shown<unknown>) =>
  shown.kind === "failed" && codeOf(shown.error) === notThereCode

function Failed<T>({ shown, text }: { shown: Shown<T>; text: string }) {
  return shown.kind === "failed" ? <ReadFailure text={text} retry={shown.retry} /> : null
}

export function InvitedSection({
  admin,
  revision,
}: {
  admin: EnterpriseAdmin
  revision: number
}) {
  const now = useNow(60_000)
  const { version, busy, run } = useAdminChanges("invited")
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.invites(), [admin]),
    `invites:${version}:${revision}`,
  )
  if (gone(shown)) return null
  const rows: readonly InviteRow[] = shown.kind === "read" ? shown.value.invites : []
  if (shown.kind === "read" && rows.length === 0) return null
  return (
    <div className="teams-section" data-enterprise-section="invited">
      <div className="teams-section-head">
        <h3>Invited</h3>
      </div>
      <Failed shown={shown} text="Couldn’t read the invites." />
      <CallStatus asker="invited" />
      {rows.length > 0 ? (
        <div className="teams-card">
          {rows.map((row) => (
            <div key={row.invite} className="teams-item" data-invite={row.invite}>
              <TeamMark name={row.organizationName} />
              <span className="teams-row-text">
                <span className="teams-row-name">{row.organizationName}</span>
              </span>
              <span className="teams-row-side">
                <span>{expiresText(row.expiresAtMs, now)}</span>
                <button
                  type="button"
                  className="teams-text-button"
                  data-quiet=""
                  disabled={busy}
                  onClick={() =>
                    run({ kind: "withdrawInvite", invite: row.invite }, revision)
                  }
                >
                  Withdraw
                </button>
              </span>
            </div>
          ))}
          {shown.kind === "read" && !shown.value.complete ? (
            <p className="teams-empty">{`Showing the first ${rows.length}.`}</p>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}

const expiresText = (expiresAtMs: number, now: number) => {
  if (expiresAtMs <= now) return "Expired"
  const days = Math.ceil((expiresAtMs - now) / DAY_MS)
  return days === 0
    ? "Expires today"
    : `Expires in ${days} ${days === 1 ? "day" : "days"}`
}

export function InviteOrganization({
  revision,
  onCancel,
}: {
  revision: number
  onCancel: () => void
}) {
  const now = useNow(60_000)
  const [name, setName] = useState("")
  const [sent, setSent] = useState<{
    readonly invite: SentInvite
    readonly name: string
  }>()
  const [copied, setCopied] = useState(false)
  const { busy, run } = useAdminChanges("invite")
  const send = () => {
    const asked = name.trim()
    if (asked === "" || busy) return
    run(
      {
        kind: "invite",
        organizationName: asked,
        expiresAtMs: Math.round(now + inviteLifetimeMs),
      },
      revision,
      (invite) => invite && setSent({ invite, name: asked }),
    )
  }
  if (sent)
    return (
      <DialogStep
        title={`Invite for ${sent.name}`}
        nextLabel="Done"
        finished
        next={onCancel}
        onCancel={onCancel}
      >
        <div className="enterprise-link">
          <code>{sent.invite.token}</code>
          <Button
            variant="tinted"
            size="30"
            onClick={() =>
              void navigator.clipboard.writeText(sent.invite.token).then(
                () => setCopied(true),
                () => setCopied(false),
              )
            }
          >
            {copied ? "Copied" : "Copy"}
          </Button>
        </div>
        <p className="enterprise-code">
          <span>Check code</span>
          <span className="enterprise-fingerprint">{sent.invite.fingerprint}</span>
        </p>
      </DialogStep>
    )
  return (
    <DialogStep
      title="Invite an organization"
      nextLabel="Create invite"
      next={name.trim() !== "" && !busy ? send : undefined}
      onCancel={onCancel}
    >
      <TextInput
        label="Organization name"
        disabled={busy}
        value={name}
        onChange={setName}
        onEnter={send}
      />
      <CallStatus asker="invite" cancels={false} />
    </DialogStep>
  )
}

export function PeopleList({ admin }: { admin: EnterpriseAdmin }) {
  const [query, setQuery] = useState("")
  const [extra, setExtra] = useState<{
    readonly query: string
    readonly people: readonly DirectoryPerson[]
    readonly after: string | null
  }>()
  const asked = useRef(0)
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.people(query, null), [admin, query]),
    `people:${query}`,
  )
  const [more, setMore] = useState(false)
  if (gone(shown)) return null
  const first = shown.kind === "read" ? shown.value : undefined
  const added = extra && extra.query === query ? extra : undefined
  const rows: readonly DirectoryPerson[] = [
    ...(first?.people ?? []),
    ...(added?.people ?? []).filter(
      (person) => !first?.people.some((each) => each.person === person.person),
    ),
  ]
  const after = added ? added.after : (first?.after ?? null)
  return (
    <div className="teams-section" data-enterprise-section="people">
      <div className="teams-section-head">
        <h3>People</h3>
      </div>
      <div className="teams-list-head">
        <SearchField
          size="sm"
          className="teams-people-search"
          placeholder="Find someone"
          aria-label="Find someone"
          value={query}
          onValueChange={(value) => {
            asked.current += 1
            setMore(false)
            setQuery(value)
            setExtra(undefined)
          }}
        />
      </div>
      <Failed shown={shown} text="Couldn’t read the people." />
      {first ? (
        <div className="teams-card">
          {rows.length === 0 ? <p className="teams-empty">No match.</p> : null}
          {rows.map((person) => (
            <div
              key={person.person}
              className="teams-item"
              data-person-row={person.person}
            >
              <PersonMark id={person.person} name={person.name} />
              <span className="teams-row-text">
                <span className="teams-row-name">{person.name}</span>
              </span>
              <span className="teams-row-side">
                {person.standing === "suspended" ? <span>Suspended</span> : null}
                {person.standing === "removed" ? <span>Removed</span> : null}
                <span className="enterprise-org-tag">
                  {person.organizations.map((org) => org.name).join(", ")}
                </span>
              </span>
            </div>
          ))}
          {after ? (
            <button
              type="button"
              className="teams-more"
              disabled={more}
              onClick={() => {
                const ticket = asked.current
                const asking = query
                const cursor = after
                const base = added?.people ?? []
                setMore(true)
                admin.people(asking, cursor).then(
                  (next) => {
                    if (asked.current !== ticket) return
                    setExtra({
                      query: asking,
                      people: [...base, ...next.people],
                      after: next.after,
                    })
                    setMore(false)
                  },
                  () => {
                    if (asked.current === ticket) setMore(false)
                  },
                )
              }}
            >
              Show {PEOPLE_PAGE} more
            </button>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}

const elsewhere = "Admin in another organization"

export function AdminsSection({
  admin,
  isAdmin,
  revision,
}: {
  admin: EnterpriseAdmin
  isAdmin: boolean
  revision: number
}) {
  const { version, busy, run } = useAdminChanges("admins")
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.admins(), [admin]),
    `admins:${version}:${revision}`,
  )
  const [adding, setAdding] = useState(false)
  if (gone(shown)) return null
  const rows: readonly AdminRow[] = shown.kind === "read" ? shown.value : []
  const ids = rows.map((row) => row.person)
  return (
    <div className="teams-section" data-enterprise-section="admins">
      <div className="teams-section-head">
        <h3>Enterprise admins</h3>
        {isAdmin ? (
          <IconButton
            icon="add"
            label="Add enterprise admin"
            size="sm"
            tone="muted"
            disabled={shown.kind !== "read" || busy}
            onClick={() => setAdding(true)}
          />
        ) : null}
      </div>
      <Failed shown={shown} text="Couldn’t read the admins." />
      <CallStatus asker="admins" />
      {shown.kind === "read" ? (
        <div className="teams-card">
          {rows.map((row) => {
            return (
              <div key={row.person} className="teams-item" data-admin={row.person}>
                <PersonMark id={row.person} name={row.name ?? elsewhere} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{row.name ?? elsewhere}</span>
                </span>
                <span className="teams-row-side">
                  {row.organizationName !== null ? (
                    <span className="enterprise-org-tag">{row.organizationName}</span>
                  ) : null}
                  {isAdmin ? (
                    <button
                      type="button"
                      className="teams-text-button"
                      data-quiet=""
                      disabled={busy}
                      onClick={() =>
                        run(
                          {
                            kind: "setAdmins",
                            admins: ids.filter((each) => each !== row.person),
                          },
                          revision,
                        )
                      }
                    >
                      Remove
                    </button>
                  ) : null}
                </span>
              </div>
            )
          })}
        </div>
      ) : null}
      {adding ? (
        <AddAdmin
          admin={admin}
          taken={ids}
          onPick={(person) => {
            if (busy || shown.kind !== "read") return
            setAdding(false)
            run({ kind: "setAdmins", admins: addAdmin(ids, person) }, revision)
          }}
          onCancel={() => setAdding(false)}
        />
      ) : null}
    </div>
  )
}

function AddAdmin({
  admin,
  taken,
  onPick,
  onCancel,
}: {
  admin: EnterpriseAdmin
  taken: readonly string[]
  onPick: (person: string) => void
  onCancel: () => void
}) {
  const [query, setQuery] = useState("")
  const [picked, setPicked] = useState<string>()
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.people(query, null), [admin, query]),
    `add-admin:${query}`,
  )
  const [extra, setExtra] = useState<{
    readonly query: string
    readonly people: readonly DirectoryPerson[]
    readonly after: string | null
  }>()
  const [more, setMore] = useState(false)
  const asked = useRef(0)
  const added = extra && extra.query === query ? extra : undefined
  const everyone: readonly DirectoryPerson[] =
    shown.kind === "read" ? [...shown.value.people, ...(added?.people ?? [])] : []
  const after = shown.kind === "read" ? (added ? added.after : shown.value.after) : null
  const rows = everyone.filter(
    (person) => person.standing === "active" && !taken.includes(person.person),
  )
  const showMore = () => {
    if (after === null) return
    const ticket = asked.current
    const asking = query
    const base = added?.people ?? []
    setMore(true)
    admin.people(asking, after).then(
      (next) => {
        if (asked.current !== ticket) return
        setExtra({ query: asking, people: [...base, ...next.people], after: next.after })
        setMore(false)
      },
      () => {
        if (asked.current === ticket) setMore(false)
      },
    )
  }
  return (
    <DialogStep
      title="Add an enterprise admin"
      nextLabel="Add"
      next={picked ? () => onPick(picked) : undefined}
      onCancel={onCancel}
    >
      <div className="enterprise-picker">
        <SearchField
          size="sm"
          className="teams-people-search"
          placeholder="Find someone"
          aria-label="Find someone"
          value={query}
          onValueChange={(value) => {
            asked.current += 1
            setMore(false)
            setExtra(undefined)
            setPicked(undefined)
            setQuery(value)
          }}
        />
        <Failed shown={shown} text="Couldn’t read the people." />
        {shown.kind === "read" && rows.length === 0 && after === null ? (
          <p className="teams-empty">No match.</p>
        ) : null}
        <RadioList
          label="People"
          items={rows.map((person) => ({
            key: person.person,
            checked: picked === person.person,
            onPick: () => setPicked(person.person),
            content: (
              <>
                <PersonMark id={person.person} name={person.name} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{person.name}</span>
                </span>
              </>
            ),
          }))}
        />
        {after !== null ? (
          <button type="button" className="teams-more" disabled={more} onClick={showMore}>
            Show {PEOPLE_PAGE} more
          </button>
        ) : null}
      </div>
    </DialogStep>
  )
}

export function AdminSections({
  isAdmin,
  revision,
}: {
  isAdmin: boolean
  revision: number
}) {
  const admin = useContext(EnterpriseAdminContext)
  if (!admin) return null
  return (
    <>
      {isAdmin ? (
        <>
          <InvitedSection admin={admin} revision={revision} />
          <PeopleList admin={admin} />
        </>
      ) : null}
      <AdminsSection admin={admin} isAdmin={isAdmin} revision={revision} />
    </>
  )
}

export function InviteAction({ revision }: { revision: number }) {
  const admin = useContext(EnterpriseAdminContext)
  const [open, setOpen] = useState(false)
  if (!admin) return null
  return (
    <>
      <IconButton
        icon="add"
        label="Invite an organization"
        size="sm"
        tone="muted"
        onClick={() => setOpen(true)}
      />
      {open ? (
        <InviteOrganization revision={revision} onCancel={() => setOpen(false)} />
      ) : null}
    </>
  )
}

export function JoinEnterprise({ onJoined }: { onJoined: () => void }) {
  const admin = useContext(EnterpriseAdminContext)
  return admin ? <JoinWith admin={admin} onJoined={onJoined} /> : null
}

function JoinWith({ admin, onJoined }: { admin: EnterpriseAdmin; onJoined: () => void }) {
  const [open, setOpen] = useState<"start" | "join" | null>(null)
  const [read, reread] = useTeamRead(
    useCallback(() => admin.waitingInvite(), [admin]),
    "waiting-invite",
  )
  const waiting = (read.kind === "read" && read.value) || undefined
  return (
    <>
      <Button
        variant={waiting ? "tinted" : "inverse"}
        size="30"
        onClick={() => setOpen("join")}
      >
        Join an enterprise…
      </Button>
      {waiting ? (
        <Button variant="inverse" size="30" onClick={() => setOpen("start")}>
          Start enterprise…
        </Button>
      ) : null}
      {open ? (
        <JoinDialog
          admin={admin}
          {...(open === "start" && waiting && { waiting })}
          onChanged={onJoined}
          onJoined={() => setOpen(null)}
          onCancel={() => {
            setOpen(null)
            reread()
          }}
        />
      ) : null}
    </>
  )
}
