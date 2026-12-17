import { useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchField } from "@nessa-ui/react/search-field"
import { Switch } from "@nessa-ui/react/switch"
import { DesktopIcon } from "../../../../ui/icons"
import {
  PeopleSection,
  PersonMark,
  TeamMark,
  peopleCount,
  countOf,
} from "../../../../teams"
import { IconButton } from "../../../../ui/icon-button"
import {
  decide,
  findPeople,
  PEOPLE_PAGE,
  fresh,
  isAdmin,
  isOrgAdmin,
  membersOf,
  discoverable,
  seenIn,
  runsOrg,
  orgOf,
  yourOrg,
  type EnterpriseChange,
  type EnterpriseMock,
  type Organization,
  type Person,
  type Refusal,
  type RuleKey,
} from "../model/enterprise-mock"
import {
  AddAdminDialog,
  AddOrgDialog,
  CreateEnterpriseDialog,
  JoinDialog,
  copyInvite,
} from "./dialogs"
import { Actions, Confirm, NameField, Section, refusalText, type Action } from "./parts"

export type Place =
  | { readonly page: "home" }
  | { readonly page: "org"; readonly org: string }
  | { readonly page: "people" }

type Opened =
  | { readonly kind: "none" }
  | { readonly kind: "createEnterprise" }
  | { readonly kind: "join" }
  | { readonly kind: "addOrg" }
  | { readonly kind: "addAdmin" }
  | {
      readonly kind: "confirm"
      readonly title: string
      readonly confirm: string
      readonly change: EnterpriseChange
      readonly then?: Place
    }

type Renaming =
  | { readonly kind: "enterprise" }
  | { readonly kind: "org"; readonly id: string }
  | { readonly kind: "invite"; readonly id: string }
  | { readonly kind: "person"; readonly id: string }

const ruleRows: readonly {
  readonly key: RuleKey
  readonly label: string
  readonly off: string
  readonly on: string
}[] = [
  { key: "listed", label: "Show in people search", on: "Shown", off: "Hidden" },
  { key: "sharingOut", label: "Share with other organizations", on: "On", off: "Off" },
  {
    key: "sharingIn",
    label: "Accept shares from other organizations",
    on: "On",
    off: "Off",
  },
]

const ago = (minutes: number) => (minutes <= 1 ? "just now" : `${minutes} min ago`)

export function EnterpriseSettings({
  initial,
  place: startPlace = { page: "home" },
}: {
  initial: EnterpriseMock
  place?: Place
}) {
  const [state, setState] = useState(initial)
  const [place, setPlace] = useState<Place>(startPlace)
  const [opened, setOpened] = useState<Opened>({ kind: "none" })
  const [renaming, setRenaming] = useState<Renaming>()
  const [refusal, setRefusal] = useState<Refusal>()
  const [query, setQuery] = useState("")
  const [pages, setPages] = useState(1)

  const send = (change: EnterpriseChange): boolean => {
    const outcome = decide(state, change)
    if (outcome.kind === "refused") {
      setRefusal(outcome.refusal)
      return false
    }
    setRefusal(undefined)
    setState(outcome.state)
    return true
  }
  const rename = (change: EnterpriseChange, was: string, name: string) => {
    setRenaming(undefined)
    if (name.trim() !== was) send(change)
    else setRefusal(undefined)
  }
  const close = () => setOpened({ kind: "none" })
  const go = (next: Place) => {
    setRefusal(undefined)
    setRenaming(undefined)
    setQuery("")
    setPages(1)
    setPlace(next)
  }

  const admin = isAdmin(state)
  const orgAdmin = isOrgAdmin(state)
  const own = yourOrg(state)

  const personActions = (person: Person): Action[] => {
    if (!admin || state.kind === "alone") return []
    const actions: Action[] = [
      {
        label: "Rename",
        takesFocus: true,
        onSelect: () => setRenaming({ kind: "person", id: person.id }),
      },
    ]
    if (!state.admins.includes(person.id) && person.standing === "active")
      actions.push({
        label: "Make enterprise admin",
        onSelect: () => send({ kind: "addAdmin", person: person.id }),
      })
    actions.push(
      person.standing === "active"
        ? {
            label: "Suspend",
            apart: true,
            onSelect: () => send({ kind: "suspendPerson", person: person.id }),
          }
        : {
            label: "Restore",
            apart: true,
            onSelect: () => send({ kind: "restorePerson", person: person.id }),
          },
      {
        label: "Remove from enterprise…",
        onSelect: () =>
          setOpened({
            kind: "confirm",
            title: `Remove ${person.name}?`,
            confirm: "Remove",
            change: { kind: "removePerson", person: person.id },
          }),
      },
    )
    return actions
  }

  const personName = (person: Person) => (
    <>
      {renaming?.kind === "person" && renaming.id === person.id ? (
        <NameField
          name={person.name}
          label="Person’s name"
          renaming
          onRename={(name) =>
            rename({ kind: "renamePerson", person: person.id, name }, person.name, name)
          }
          onCancel={() => setRenaming(undefined)}
        />
      ) : (
        <span className="teams-row-name">
          {person.name}
          {person.id === state.you ? <span className="teams-quiet"> (you)</span> : null}
        </span>
      )}
    </>
  )

  const personSide = (person: Person, showOrg: boolean, runs?: string) => (
    <>
      {runs && runsOrg(state, runs, person.id) ? <span>Admin</span> : null}
      {person.standing === "suspended" ? <span>Suspended</span> : null}
      {showOrg ? (
        <span className="enterprise-org-tag">
          {orgOf(state, seenIn(state, person) ?? person.org)?.name}
        </span>
      ) : null}
      <Actions label={`Actions for ${person.name}`} actions={personActions(person)} />
    </>
  )

  const peopleSection = (
    title: string,
    people: readonly Person[],
    showOrg: boolean,
    action?: ReactNode,
    runs?: string,
  ) => {
    const byId = new Map(people.map((person) => [person.id, person]))
    return (
      <PeopleSection
        title={title}
        people={{
          kind: "read",
          value: {
            people: people.map((person) => ({
              principalId: person.id,
              name: person.name,
              you: person.id === state.you,
            })),
            complete: true,
          },
        }}
        empty="Nobody yet"
        action={action}
        nameOf={(row) => {
          const person = byId.get(row.principalId)
          return person ? personName(person) : undefined
        }}
        side={(row) => {
          const person = byId.get(row.principalId)
          return person ? personSide(person, showOrg, runs) : null
        }}
      />
    )
  }

  const personRow = (person: Person) => (
    <div key={person.id} className="teams-item" data-person-row={person.id}>
      <PersonMark id={person.id} name={person.name} />
      <span className="teams-row-text">{personName(person)}</span>
      <span className="teams-row-side">{personSide(person, true)}</span>
    </div>
  )

  const peopleCard = (
    rows: readonly Person[],
    more: () => void,
    moreLabel: string | null,
  ) => (
    <div className="teams-card">
      {rows.length === 0 ? <p className="teams-empty">No match.</p> : rows.map(personRow)}
      {moreLabel ? (
        <button type="button" className="teams-more" onClick={more}>
          {moreLabel}
        </button>
      ) : null}
    </div>
  )

  const header = (
    title: string,
    actions: Action[],
    meta: string | null,
    crumb = false,
  ) => {
    const name = (
      <NameField
        title
        name={title}
        label="Name"
        renaming={
          renaming?.kind === "enterprise" ||
          (renaming?.kind === "org" && place.page === "org")
        }
        onRename={(next) =>
          place.page === "org"
            ? rename({ kind: "renameOrg", org: place.org, name: next }, title, next)
            : rename({ kind: "renameEnterprise", name: next }, title, next)
        }
        onCancel={() => setRenaming(undefined)}
      />
    )
    return (
      <header className="teams-head enterprise-head">
        <div className="enterprise-title">
          {crumb ? (
            <nav className="teams-crumb" aria-label="Where this sits">
              <button type="button" onClick={() => go({ page: "home" })}>
                {state.name}
              </button>
              <span className="teams-crumb-step" data-here="">
                <DesktopIcon name="chevronRight" />
                {name}
              </span>
            </nav>
          ) : (
            name
          )}
          {meta ? <p className="enterprise-meta">{meta}</p> : null}
        </div>
        <Actions label={`${title} actions`} actions={actions} inRow={false} />
      </header>
    )
  }

  const refusalLine = (
    <p className="teams-refusal" role="status">
      {refusalText(refusal)}
    </p>
  )

  const dialogs = (
    <>
      {opened.kind === "createEnterprise" ? (
        <CreateEnterpriseDialog
          onCancel={close}
          onCreate={(name, invites) => {
            if (send({ kind: "createEnterprise", name, invites })) close()
          }}
        />
      ) : null}
      {opened.kind === "join" ? (
        <JoinDialog
          you={own?.name ?? state.name}
          people={state.people}
          onCancel={close}
          onJoin={() => {
            if (send({ kind: "joinEnterprise", code: "match" })) close()
          }}
        />
      ) : null}
      {opened.kind === "addOrg" ? (
        <AddOrgDialog
          enterprise={state.name}
          people={state.people.filter((person) => person.standing === "active")}
          orgName={(id) => orgOf(state, id)?.name ?? ""}
          onCancel={close}
          onInvite={(name) => send({ kind: "inviteOrg", name })}
          onCreate={(name, adminId) => {
            if (send({ kind: "createOrg", name, admin: adminId })) close()
          }}
        />
      ) : null}
      {opened.kind === "addAdmin" ? (
        <AddAdminDialog
          people={state.people.filter(
            (person) => person.standing === "active" && !state.admins.includes(person.id),
          )}
          orgName={(id) => orgOf(state, id)?.name ?? ""}
          onCancel={close}
          onAdd={(person) => {
            if (send({ kind: "addAdmin", person })) close()
          }}
        />
      ) : null}
      {opened.kind === "confirm" ? (
        <Confirm
          title={opened.title}
          confirm={opened.confirm}
          onCancel={close}
          onConfirm={() => {
            const then = opened.then
            close()
            if (send(opened.change) && then) go(then)
          }}
        />
      ) : null}
    </>
  )

  if (state.kind === "alone")
    return (
      <div className="teams-page enterprise-page">
        {header(
          state.name,
          admin
            ? [
                {
                  label: "Rename",
                  takesFocus: true,
                  onSelect: () => setRenaming({ kind: "enterprise" }),
                },
              ]
            : [],
          "Just this organization",
        )}
        {refusalLine}
        {orgAdmin ? (
          <div className="enterprise-start">
            <Button
              variant="inverse"
              size="30"
              onClick={() => setOpened({ kind: "createEnterprise" })}
            >
              Create enterprise…
            </Button>
            <Button
              variant="tinted"
              size="30"
              onClick={() => setOpened({ kind: "join" })}
            >
              Join an enterprise…
            </Button>
          </div>
        ) : null}
        {dialogs}
      </div>
    )

  if (place.page === "org") {
    const org = orgOf(state, place.org)
    if (!org) {
      go({ page: "home" })
      return null
    }
    const mine = org.id === state.yourOrg
    const editable = mine && orgAdmin
    const actions: Action[] = []
    if (admin && org.state === "joined")
      actions.push({
        label: "Rename",
        takesFocus: true,
        onSelect: () => setRenaming({ kind: "org", id: org.id }),
      })
    if (mine && orgAdmin && org.state === "joined")
      actions.push({
        label: "Leave enterprise…",
        apart: true,
        onSelect: () =>
          setOpened({
            kind: "confirm",
            title: `Leave ${state.name}?`,
            confirm: "Leave",
            change: { kind: "leaveEnterprise" },
            then: { page: "home" },
          }),
      })
    if (!mine && admin && org.state === "joined")
      actions.push({
        label: "Remove from enterprise…",
        apart: true,
        onSelect: () =>
          setOpened({
            kind: "confirm",
            title: `Remove ${org.name}?`,
            confirm: "Remove",
            change: { kind: "removeOrg", org: org.id },
          }),
      })
    const members = membersOf(state, org.id)
    const seesTeams = discoverable(state, org.id)
    const teams = seesTeams ? state.teams.filter((team) => team.org === org.id) : []
    return (
      <div className="teams-page enterprise-page">
        {header(
          org.name,
          actions,
          [mine ? "Yours" : null, org.state === "leaving" ? "Leaving" : null]
            .filter(Boolean)
            .join(" · "),
          true,
        )}
        {refusalLine}
        <Section title="Rule">
          <div className="teams-card">
            {ruleRows.map((row) => (
              <div key={row.key} className="teams-item">
                <span className="teams-row-text">
                  <span className="teams-row-name">{row.label}</span>
                </span>
                {editable ? (
                  <Switch
                    checked={org.rule[row.key]}
                    aria-label={row.label}
                    onCheckedChange={(on) => send({ kind: "setRule", key: row.key, on })}
                  />
                ) : (
                  <span className="teams-row-side">
                    {org.rule[row.key] ? row.on : row.off}
                  </span>
                )}
              </div>
            ))}
          </div>
        </Section>
        {discoverable(state, org.id)
          ? peopleSection("People", members, false, undefined, org.id)
          : null}
        {teams.length > 0 ? (
          <Section title="Teams">
            <div className="teams-card">
              {teams.map((team) => (
                <div key={team.id} className="teams-item">
                  <TeamMark name={team.name} />
                  <span className="teams-row-text">
                    <span className="teams-row-name">{team.name}</span>
                  </span>
                  <span className="teams-row-side">{peopleCount(team.people)}</span>
                </div>
              ))}
            </div>
          </Section>
        ) : null}
        {dialogs}
      </div>
    )
  }

  const found = findPeople(state, query, place.page === "people" ? pages : 1)
  const search = (
    <SearchField
      size="sm"
      className="teams-people-search"
      placeholder="Find someone"
      aria-label="Find someone"
      value={query}
      onValueChange={(value) => {
        setQuery(value)
        setPages(1)
      }}
    />
  )

  if (place.page === "people")
    return (
      <div className="teams-page enterprise-page">
        {header("People", [], null, true)}
        {refusalLine}
        <div className="teams-list-head enterprise-people-head">
          {search}
          <span className="teams-quiet enterprise-count">{peopleCount(found.total)}</span>
        </div>
        <div className="teams-section teams-people-list">
          {peopleCard(
            found.rows,
            () => setPages((was) => was + 1),
            found.more
              ? `Show ${Math.min(PEOPLE_PAGE, found.total - found.rows.length)} more`
              : null,
          )}
        </div>
        {dialogs}
      </div>
    )

  const homeActions: Action[] = admin
    ? [
        {
          label: "Rename",
          takesFocus: true,
          onSelect: () => setRenaming({ kind: "enterprise" }),
        },
        ...(state.orgs.length === 1
          ? [
              {
                label: "Delete enterprise…",
                apart: true,
                onSelect: () =>
                  setOpened({
                    kind: "confirm",
                    title: `Delete ${state.name}?`,
                    confirm: "Delete",
                    change: { kind: "deleteEnterprise" },
                  }),
              },
            ]
          : []),
      ]
    : []

  const orgRow = (org: Organization) => (
    <div key={org.id} role="listitem" className="enterprise-row-item">
      <button
        type="button"
        className="teams-item"
        onClick={() => go({ page: "org", org: org.id })}
      >
        <TeamMark name={org.name} />
        <span className="teams-row-text">
          <span className="teams-row-name">{org.name}</span>
        </span>
        <span className="teams-row-side">
          {org.id === state.yourOrg ? <span>Yours</span> : null}
          {org.state === "leaving" ? <span>Leaving</span> : null}
          {!org.rule.listed ? <span>Hidden</span> : null}
          <span>{peopleCount(membersOf(state, org.id).length)}</span>
        </span>
        <DesktopIcon name="chevronRight" className="teams-chevron" />
      </button>
    </div>
  )

  const admins = state.admins.flatMap((id) => {
    const person = state.people.find((each) => each.id === id)
    return person ? [person] : []
  })

  return (
    <div className="teams-page enterprise-page">
      {header(
        state.name,
        homeActions,
        `${admin ? "Admin" : "Member"} · ${fresh(state) ? `Updated ${ago(state.viewAgeMin)}` : `Sharing paused, not updated for ${state.viewAgeMin} min`}`,
      )}
      {refusalLine}
      <Section
        title="Organizations"
        action={
          admin ? (
            <IconButton
              icon="add"
              label="Add organization"
              size="sm"
              tone="muted"
              disabled={!fresh(state)}
              onClick={() => setOpened({ kind: "addOrg" })}
            />
          ) : undefined
        }
      >
        <div className="teams-card" role="list" aria-label="Organizations">
          {state.orgs.map(orgRow)}
        </div>
      </Section>
      {state.invites.length > 0 ? (
        <Section title="Invited">
          <div className="teams-card">
            {state.invites.map((invite) => (
              <div key={invite.id} className="teams-item">
                <TeamMark name={invite.name} />
                <span className="teams-row-text">
                  <NameField
                    name={invite.name}
                    label="Organization name"
                    renaming={renaming?.kind === "invite" && renaming.id === invite.id}
                    onRename={(name) =>
                      rename(
                        { kind: "renameInvite", invite: invite.id, name },
                        invite.name,
                        name,
                      )
                    }
                    onCancel={() => setRenaming(undefined)}
                  />
                </span>
                <span className="teams-row-side">
                  <span>{`Expires in ${countOf(invite.expiresInDays, "day")}`}</span>
                  <Actions
                    label={`Actions for ${invite.name}`}
                    actions={
                      admin
                        ? [
                            {
                              label: "Rename",
                              takesFocus: true,
                              onSelect: () =>
                                setRenaming({ kind: "invite", id: invite.id }),
                            },
                            {
                              label: "Copy invite link",
                              onSelect: () => void copyInvite(),
                            },
                            {
                              label: "Withdraw invite",
                              apart: true,
                              onSelect: () =>
                                send({ kind: "withdrawInvite", invite: invite.id }),
                            },
                          ]
                        : []
                    }
                  />
                </span>
              </div>
            ))}
          </div>
        </Section>
      ) : null}
      {peopleSection(
        "People",
        findPeople(state, "", 100).rows,
        true,
        <IconButton
          icon="search"
          label="Find someone"
          size="sm"
          tone="muted"
          onClick={() => go({ page: "people" })}
        />,
      )}
      <Section
        title="Enterprise admins"
        action={
          admin ? (
            <IconButton
              icon="add"
              label="Add enterprise admin"
              size="sm"
              tone="muted"
              onClick={() => setOpened({ kind: "addAdmin" })}
            />
          ) : undefined
        }
      >
        <div className="teams-card">
          {admins.map((person) => (
            <div key={person.id} className="teams-item">
              <PersonMark id={person.id} name={person.name} />
              <span className="teams-row-text">
                <span className="teams-row-name">
                  {person.name}
                  {person.id === state.you ? (
                    <span className="teams-quiet"> (you)</span>
                  ) : null}
                </span>
              </span>
              <span className="teams-row-side">
                <span className="enterprise-org-tag">
                  {orgOf(state, person.org)?.name}
                </span>
                <Actions
                  label={`Admin actions for ${person.name}`}
                  actions={
                    admin
                      ? [
                          {
                            label: "Remove as admin",
                            onSelect: () =>
                              send({ kind: "removeAdmin", person: person.id }),
                          },
                        ]
                      : []
                  }
                />
              </span>
            </div>
          ))}
        </div>
      </Section>
      {dialogs}
    </div>
  )
}
