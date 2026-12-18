import { useCallback, useContext, useReducer, useState } from "react"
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
  newerPage,
  removeAdmin,
  type AdminChange,
  type AdminRow,
  type DirectoryPerson,
  type InviteRow,
  type PeoplePage,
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
  const run = useCallback(
    (change: AdminChange, settled?: (invite: SentInvite | undefined) => void): void => {
      const version = state.next
      if (state.kind === "running") return
      dispatch({ kind: "start" })
      admin.run(change).then(
        (answer) => {
          dispatch({ kind: "answered", version })
          after()
          settled?.(answer.invite)
        },
        (error: unknown) => dispatch({ kind: "failed", version, code: codeOf(error) }),
      )
    },
    [admin, after, state.kind, state.next],
  )
  return [state, run, () => dispatch({ kind: "dismiss" })] as const
}

function Refusal({ call }: { call: AdminCallState }) {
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
  isAdmin,
  version,
  changed,
}: {
  admin: EnterpriseAdmin
  isAdmin: boolean
  version: number
  changed: () => void
}) {
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.invites(), [admin]),
    `invites:${version}`,
  )
  const [call, run] = useAdminCall(admin, changed)
  if (!isAdmin || gone(shown)) return null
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
                <button
                  type="button"
                  className="teams-text-button"
                  disabled={call.kind === "running"}
                  onClick={() => run({ kind: "withdrawInvite", invite: row.invite })}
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

export function InviteOrganization({
  admin,
  onSent,
  onCancel,
}: {
  admin: EnterpriseAdmin
  onSent: () => void
  onCancel: () => void
}) {
  const [name, setName] = useState("")
  const [sent, setSent] = useState<SentInvite>()
  const [copied, setCopied] = useState(false)
  const [call, run] = useAdminCall(admin, onSent)
  const send = () => {
    if (name.trim() === "") return
    run(
      { kind: "invite", organizationName: name.trim(), expiresAtMs: inviteLifetimeMs },
      setSent,
    )
  }
  if (sent)
    return (
      <DialogStep
        title={`Invite for ${name.trim()}`}
        nextLabel="Done"
        next={onCancel}
        onCancel={onCancel}
      >
        <div className="enterprise-link">
          <code>{sent.token}</code>
          <Button
            variant="tinted"
            size="30"
            onClick={() =>
              void navigator.clipboard.writeText(sent.token).then(
                () => setCopied(true),
                () => setCopied(false),
              )
            }
          >
            {copied ? "Copied" : "Copy"}
          </Button>
        </div>
        <p className="teams-empty">
          Code <span className="enterprise-fingerprint">{sent.fingerprint}</span>. They
          see the same code when they join.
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
        value={name}
        onChange={setName}
        onEnter={send}
      />
      <Refusal call={call} />
      {call.kind === "unavailable" ? (
        <p className="teams-empty">This gateway can’t invite organizations yet.</p>
      ) : null}
    </DialogStep>
  )
}

export function PeopleList({
  admin,
  isAdmin,
}: {
  admin: EnterpriseAdmin
  isAdmin: boolean
}) {
  const [query, setQuery] = useState("")
  const [extra, setExtra] = useState<PeoplePage>()
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.people(query, null), [admin, query]),
    `people:${query}`,
  )
  const [more, setMore] = useState(false)
  if (!isAdmin || gone(shown)) return null
  const first = shown.kind === "read" ? shown.value : undefined
  const page = first
    ? newerPage(first, extra ?? { people: [], after: first.after })
    : undefined
  const after = extra?.after ?? first?.after ?? null
  const rows: readonly DirectoryPerson[] = page?.people ?? []
  return (
    <div className="teams-section" data-enterprise-section="people">
      <div className="teams-section-head">
        <h3>People</h3>
      </div>
      <SearchField
        size="sm"
        className="teams-people-search"
        placeholder="Find someone"
        aria-label="Find someone"
        value={query}
        onValueChange={(value) => {
          setQuery(value)
          setExtra(undefined)
        }}
      />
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
                setMore(true)
                admin.people(query, after).then(
                  (next) => {
                    setExtra((was) => newerPage(was ?? first, next))
                    setMore(false)
                  },
                  () => setMore(false),
                )
              }}
            >
              Show more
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
  changed,
}: {
  admin: EnterpriseAdmin
  isAdmin: boolean
  version: number
  changed: () => void
}) {
  const [shown] = useAnsweredTeamRead(
    useCallback(() => admin.admins(), [admin]),
    `admins:${version}`,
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
            onClick={() => setAdding(true)}
          />
        ) : null}
      </div>
      <Failed shown={shown} text="Couldn’t read the admins." />
      <Refusal call={call} />
      {shown.kind === "read" ? (
        <div className="teams-card">
          {rows.map((row) => {
            const rest = removeAdmin(ids, row.person)
            return (
              <div key={row.person} className="teams-item" data-admin={row.person}>
                <PersonMark id={row.person} name={row.name} />
                <span className="teams-row-text">
                  <span className="teams-row-name">{row.name}</span>
                </span>
                <span className="teams-row-side">
                  <span className="enterprise-org-tag">{row.organization}</span>
                  {isAdmin ? (
                    <button
                      type="button"
                      className="teams-text-button"
                      disabled={
                        call.kind === "running" || rest === "enterprise_last_admin"
                      }
                      onClick={() =>
                        typeof rest !== "string" &&
                        run({ kind: "setAdmins", admins: rest })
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
            setAdding(false)
            run({ kind: "setAdmins", admins: addAdmin(ids, person) })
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
  const rows =
    shown.kind === "read"
      ? shown.value.people.filter(
          (person) => person.standing === "active" && !taken.includes(person.person),
        )
      : []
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
          onValueChange={setQuery}
        />
        {shown.kind === "read" && rows.length === 0 ? (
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
      </div>
    </DialogStep>
  )
}

export function AdminSections({ isAdmin }: { isAdmin: boolean }) {
  const admin = useContext(EnterpriseAdminContext)
  const [version, bump] = useReducer((n: number) => n + 1, 0)
  const [inviting, setInviting] = useState(false)
  if (!admin) return null
  return (
    <>
      {isAdmin ? (
        <div className="enterprise-start">
          <Button variant="tinted" size="30" onClick={() => setInviting(true)}>
            Invite an organization…
          </Button>
        </div>
      ) : null}
      <InvitedSection admin={admin} isAdmin={isAdmin} version={version} changed={bump} />
      <PeopleList admin={admin} isAdmin={isAdmin} />
      <AdminsSection admin={admin} isAdmin={isAdmin} version={version} changed={bump} />
      {inviting ? (
        <InviteOrganization
          admin={admin}
          onSent={bump}
          onCancel={() => setInviting(false)}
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
          onJoined={() => {
            setOpen(false)
            onJoined()
          }}
          onCancel={() => setOpen(false)}
        />
      ) : null}
    </>
  )
}
