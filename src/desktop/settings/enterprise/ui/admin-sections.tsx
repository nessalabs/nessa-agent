import { useCallback, useContext, useReducer, useRef, useState } from "react"
import { useNow } from "../../../../clock"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import {
  PersonMark,
  RadioList,
  ReadFailure,
  TeamMark,
  useAnsweredTeamRead,
  type Shown,
} from "../../../teams"
import { IconButton } from "../../../ui/icon-button"
import { adminCall, idleCall, type AdminCallState } from "../model/admin-call"
import { adminRefusalText } from "../model/admin-refusals"
import {
  addAdmin,
  PEOPLE_PAGE,
  type AdminChange,
  type AdminRow,
  type DirectoryPerson,
  type InviteRow,
  type SentInvite,
} from "../model/enterprise-admin"
import { codeOf, type EnterpriseAdmin } from "../adapters/enterprise-admin"
import { DialogStep, TextInput } from "./dialog-step"
import { EnterpriseAdminContext } from "./enterprise-admin-context"
import { JoinDialog } from "./join-dialog"

const DAY_MS = 86_400_000
export const inviteLifetimeMs = 7 * DAY_MS

function useAdminCall(admin: EnterpriseAdmin, after: () => void) {
  const [state, dispatch] = useReducer(adminCall, idleCall)
  const flying = useRef<number | undefined>(undefined)
  const run = useCallback(
    (
      change: AdminChange,
      revision: number,
      settled?: (invite: SentInvite | undefined) => void,
    ): void => {
      if (state.kind === "running") return
      const version = state.next
      flying.current = version
      dispatch({ kind: "start" })
      admin.run(change, revision).then(
        (answer) => {
          if (flying.current !== version) return
          flying.current = undefined
          dispatch({ kind: "answered", version })
          after()
          settled?.(answer.invite)
        },
        (error: unknown) => {
          if (flying.current !== version) return
          flying.current = undefined
          dispatch({ kind: "failed", version, code: codeOf(error) })
        },
      )
    },
    [admin, after, state.kind, state.next],
  )
  return [state, run] as const
}

function Refusal({ call }: { call: AdminCallState }) {
  if (call.kind === "unavailable")
    return (
      <p className="teams-refusal" role="status">
        This gateway can’t do that yet.
      </p>
    )
  return call.kind === "refused" ? (
    <p className="teams-refusal" role="status">
      {adminRefusalText(call.code)}
    </p>
  ) : null
}

const gone = (shown: Shown<unknown>) =>
  shown.kind === "failed" && codeOf(shown.error) === "method_not_found"

function Failed<T>({ shown, text }: { shown: Shown<T>; text: string }) {
  return shown.kind === "failed" ? <ReadFailure text={text} retry={shown.retry} /> : null
}

export function InvitedSection({
  admin,
  version,
  revision,
  changed,
}: {
  admin: EnterpriseAdmin
  version: number
  revision: number
  changed: () => void
}) {
  const now = useNow(60_000)
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.invites(), [admin]),
    `invites:${version}:${revision}`,
  )
  const [call, run] = useAdminCall(admin, changed)
  if (gone(shown)) return null
  const rows: readonly InviteRow[] = shown.kind === "read" ? shown.value : []
  if (shown.kind === "read" && rows.length === 0) return null
  return (
    <div className="teams-section" data-enterprise-section="invited">
      <div className="teams-section-head">
        <h3>Invited</h3>
      </div>
      <Failed shown={shown} text="Couldn’t read the invites." />
      <Refusal call={call} />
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
                  disabled={call.kind === "running"}
                  onClick={() =>
                    run({ kind: "withdrawInvite", invite: row.invite }, revision)
                  }
                >
                  Withdraw
                </button>
              </span>
            </div>
          ))}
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
  admin,
  revision,
  onSent,
  onCancel,
}: {
  admin: EnterpriseAdmin
  revision: number
  onSent: () => void
  onCancel: () => void
}) {
  const now = useNow(60_000)
  const [name, setName] = useState("")
  const [sent, setSent] = useState<{
    readonly invite: SentInvite
    readonly name: string
  }>()
  const [copied, setCopied] = useState(false)
  const [call, run] = useAdminCall(admin, onSent)
  const send = () => {
    const asked = name.trim()
    if (asked === "" || call.kind === "running") return
    run(
      {
        kind: "invite",
        organizationName: asked,
        expiresAtMs: now + inviteLifetimeMs,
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
        <p className="teams-empty">
          Code <span className="enterprise-fingerprint">{sent.invite.fingerprint}</span>.
          They see the same code when they join.
        </p>
      </DialogStep>
    )
  return (
    <DialogStep
      title="Invite an organization"
      nextLabel="Create invite"
      next={name.trim() !== "" && call.kind !== "running" ? send : undefined}
      onCancel={onCancel}
    >
      <TextInput
        label="Organization name"
        disabled={call.kind === "running"}
        value={name}
        onChange={setName}
        onEnter={send}
      />
      <Refusal call={call} />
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

export function AdminsSection({
  admin,
  isAdmin,
  version,
  organizationName,
  revision,
  changed,
}: {
  admin: EnterpriseAdmin
  isAdmin: boolean
  version: number
  organizationName: (id: string) => string | undefined
  revision: number
  changed: () => void
}) {
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.admins(), [admin]),
    `admins:${version}:${revision}`,
  )
  const [call, run] = useAdminCall(admin, changed)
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
            disabled={shown.kind !== "read"}
            onClick={() => setAdding(true)}
          />
        ) : null}
      </div>
      <Failed shown={shown} text="Couldn’t read the admins." />
      <Refusal call={call} />
      {shown.kind === "read" ? (
        <div className="teams-card">
          {rows.map((row) => {
            return (
              <div key={row.person} className="teams-item" data-admin={row.person}>
                <PersonMark id={row.person} name={row.name} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{row.name}</span>
                </span>
                <span className="teams-row-side">
                  <span className="enterprise-org-tag">
                    {organizationName(row.organization)}
                  </span>
                  {isAdmin ? (
                    <button
                      type="button"
                      className="teams-text-button"
                      data-quiet=""
                      disabled={call.kind === "running"}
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
            if (call.kind === "running" || shown.kind !== "read") return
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
  organizations,
  revision,
  reread,
}: {
  isAdmin: boolean
  revision: number
  organizations: readonly { readonly organizationId: string; readonly name: string }[]
  reread: () => void
}) {
  const admin = useContext(EnterpriseAdminContext)
  const [version, bump] = useReducer((n: number) => n + 1, 0)
  const changed = useCallback(() => {
    bump()
    reread()
  }, [reread])
  if (!admin) return null
  const nameOf = (id: string) =>
    organizations.find((org) => org.organizationId === id)?.name
  return (
    <>
      {isAdmin ? (
        <>
          <InvitedSection
            admin={admin}
            version={version}
            revision={revision}
            changed={changed}
          />
          <PeopleList admin={admin} />
        </>
      ) : null}
      <AdminsSection
        admin={admin}
        isAdmin={isAdmin}
        version={version}
        organizationName={nameOf}
        revision={revision}
        changed={changed}
      />
    </>
  )
}

export function InviteAction({
  revision,
  reread,
}: {
  revision: number
  reread: () => void
}) {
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
        <InviteOrganization
          admin={admin}
          revision={revision}
          onSent={reread}
          onCancel={() => setOpen(false)}
        />
      ) : null}
    </>
  )
}

export function JoinStart({ onJoined }: { onJoined: () => void }) {
  const admin = useContext(EnterpriseAdminContext)
  const [open, setOpen] = useState(false)
  if (!admin) return null
  return (
    <>
      <div className="enterprise-start">
        <Button variant="tinted" size="30" onClick={() => setOpen(true)}>
          Join an enterprise…
        </Button>
      </div>
      {open ? (
        <JoinDialog
          admin={admin}
          onChanged={onJoined}
          onJoined={() => setOpen(false)}
          onCancel={() => setOpen(false)}
        />
      ) : null}
    </>
  )
}
