import { useState, type ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { Input } from "@nessa-ui/react/input"
import { SearchField } from "@nessa-ui/react/search-field"
import { PersonMark, RadioList } from "../../../../teams"
import type { Person } from "../model/enterprise-mock"
import { composing } from "../../../../../dom/composing"

function Step({
  title,
  back,
  next,
  nextLabel,
  onCancel,
  children,
}: {
  title: string
  back?: () => void
  next: (() => void) | undefined
  nextLabel: string
  onCancel: () => void
  children?: ReactNode
}) {
  return (
    <Dialog
      open
      size="sm"
      title={title}
      className="teams-dialog enterprise-dialog"
      onOpenChange={(open) => {
        if (!open) onCancel()
      }}
      footer={
        <>
          <Button variant="tinted" size="30" onClick={back ?? onCancel}>
            {back ? "Back" : "Cancel"}
          </Button>
          <Button variant="inverse" size="30" disabled={!next} onClick={next}>
            {nextLabel}
          </Button>
        </>
      }
    >
      {children}
    </Dialog>
  )
}

function NameInput({
  label,
  value,
  onChange,
  onEnter,
}: {
  label: string
  value: string
  onChange: (value: string) => void
  onEnter?: () => void
}) {
  return (
    <Input
      className="enterprise-input"
      type="text"
      aria-label={label}
      placeholder={label}
      autoFocus
      autoComplete="off"
      value={value}
      onChange={(event) => onChange(event.target.value)}
      onKeyDown={(event) => {
        if (event.key === "Enter" && !composing(event) && onEnter) onEnter()
      }}
    />
  )
}

const filled = (value: string) => value.trim() !== ""

const INVITE_LINK = "nessa.link/join/7KQ4-M2XP"

export const copyInvite = (): Promise<boolean> =>
  navigator.clipboard.writeText(INVITE_LINK).then(
    () => true,
    () => false,
  )

function PersonPicker({
  people,
  picked,
  onPick,
  side,
}: {
  people: readonly Person[]
  picked: string | undefined
  onPick: (id: string) => void
  side: (person: Person) => string
}) {
  const [query, setQuery] = useState("")
  const needle = query.trim().toLocaleLowerCase()
  const matches = people
    .filter((person) => needle === "" || person.name.toLocaleLowerCase().includes(needle))
    .slice(0, 6)
  const chosen = people.find((person) => person.id === picked)
  const shown = chosen && !matches.includes(chosen) ? [chosen, ...matches] : matches
  return (
    <div className="enterprise-picker">
      <SearchField
        size="sm"
        className="teams-people-search"
        placeholder="Find someone"
        aria-label="Find someone"
        value={query}
        onValueChange={setQuery}
      />
      {matches.length === 0 && !chosen ? <p className="teams-empty">No match.</p> : null}
      <RadioList
        label="People"
        items={shown.map((person) => ({
          key: person.id,
          checked: picked === person.id,
          onPick: () => onPick(person.id),
          content: (
            <>
              <PersonMark id={person.id} name={person.name} />
              <span className="teams-row-text">
                <span className="teams-row-name">{person.name}</span>
              </span>
              <span className="teams-row-side">{side(person)}</span>
            </>
          ),
        }))}
      />
    </div>
  )
}

export function CreateEnterpriseDialog({
  onCreate,
  onCancel,
}: {
  onCreate: (name: string, invites: readonly string[]) => void
  onCancel: () => void
}) {
  const [step, setStep] = useState<"name" | "invite">("name")
  const [name, setName] = useState("")
  const [invites, setInvites] = useState<readonly string[]>([""])
  if (step === "name")
    return (
      <Step
        title="New enterprise"
        nextLabel="Next"
        next={filled(name) ? () => setStep("invite") : undefined}
        onCancel={onCancel}
      >
        <NameInput
          label="Name"
          value={name}
          onChange={setName}
          onEnter={() => filled(name) && setStep("invite")}
        />
      </Step>
    )
  return (
    <Step
      title="Invite organizations"
      back={() => setStep("name")}
      nextLabel="Create"
      next={() => onCreate(name, invites)}
      onCancel={onCancel}
    >
      <div className="enterprise-fields">
        {invites.map((value, at) => (
          <NameInput
            key={at}
            label="Organization name"
            value={value}
            onChange={(next) =>
              setInvites((was) => was.map((each, index) => (index === at ? next : each)))
            }
          />
        ))}
        <button
          type="button"
          className="teams-text-button"
          onClick={() => setInvites((was) => [...was, ""])}
        >
          Add another
        </button>
      </div>
    </Step>
  )
}

export function JoinDialog({
  you,
  people,
  onJoin,
  onCancel,
}: {
  you: string
  people: readonly Person[]
  onJoin: () => void
  onCancel: () => void
}) {
  const [step, setStep] = useState<"link" | "review">("link")
  const [link, setLink] = useState("")
  const mismatch = link.includes("mismatch")
  if (step === "link")
    return (
      <Step
        title="Join an enterprise"
        nextLabel="Next"
        next={filled(link) ? () => setStep("review") : undefined}
        onCancel={onCancel}
      >
        <NameInput
          label="Invite link"
          value={link}
          onChange={setLink}
          onEnter={() => filled(link) && setStep("review")}
        />
      </Step>
    )
  if (mismatch) {
    const strays = people.slice(1, 4)
    return (
      <Step
        title="Can’t join Acme Group yet"
        back={() => setStep("link")}
        nextLabel="Join"
        next={undefined}
        onCancel={onCancel}
      >
        <div className="teams-card">
          {strays.map((person) => (
            <div key={person.id} className="teams-item">
              <PersonMark id={person.id} name={person.name} />
              <span className="teams-row-text">
                <span className="teams-row-name">{person.name}</span>
              </span>
              <span className="teams-row-side">Signs in another way</span>
            </div>
          ))}
        </div>
      </Step>
    )
  }
  return (
    <Step
      title={`Join Acme Group?`}
      back={() => setStep("link")}
      nextLabel="Join"
      next={onJoin}
      onCancel={onCancel}
    >
      <div className="teams-card">
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">{you}</span>
          </span>
          <span className="teams-row-side">{`${people.length} of ${people.length} people match`}</span>
        </div>
        <div className="teams-item">
          <span className="teams-row-text">
            <span className="teams-row-name">Acme Group</span>
          </span>
          <span className="teams-row-side">2 organizations</span>
        </div>
      </div>
    </Step>
  )
}

export function AddOrgDialog({
  enterprise,
  people,
  orgName,
  onInvite,
  onCreate,
  onCancel,
}: {
  enterprise: string
  people: readonly Person[]
  orgName: (id: string) => string
  onInvite: (name: string) => boolean
  onCreate: (name: string, admin: string) => void
  onCancel: () => void
}) {
  const [step, setStep] = useState<"how" | "name" | "admin" | "link">("how")
  const [how, setHow] = useState<"invite" | "create">("invite")
  const [name, setName] = useState("")
  const [admin, setAdmin] = useState<string>()
  const [copied, setCopied] = useState(false)
  const afterName = () => {
    if (!filled(name)) return
    if (how === "create") setStep("admin")
    else if (onInvite(name)) setStep("link")
  }
  if (step === "how")
    return (
      <Step
        title={`Add to ${enterprise}`}
        nextLabel="Next"
        next={() => setStep("name")}
        onCancel={onCancel}
      >
        <RadioList
          label="How"
          items={(
            [
              ["invite", "Invite an organization"],
              ["create", "Create a new one"],
            ] as const
          ).map(([key, label]) => ({
            key,
            checked: how === key,
            onPick: () => setHow(key),
            content: (
              <span className="teams-row-text">
                <span className="teams-row-name">{label}</span>
              </span>
            ),
          }))}
        />
      </Step>
    )
  if (step === "name")
    return (
      <Step
        title={how === "create" ? "New organization" : "Invite an organization"}
        back={() => setStep("how")}
        nextLabel={how === "create" ? "Next" : "Create invite"}
        next={filled(name) ? afterName : undefined}
        onCancel={onCancel}
      >
        <NameInput
          label="Organization name"
          value={name}
          onChange={setName}
          onEnter={afterName}
        />
      </Step>
    )
  if (step === "admin")
    return (
      <Step
        title={`Who runs ${name.trim()}?`}
        back={() => setStep("name")}
        nextLabel="Create"
        next={admin ? () => onCreate(name, admin) : undefined}
        onCancel={onCancel}
      >
        <PersonPicker
          people={people}
          picked={admin}
          onPick={setAdmin}
          side={(person) => orgName(person.org)}
        />
      </Step>
    )
  return (
    <Dialog
      open
      size="sm"
      title={`Invite for ${name.trim()}`}
      className="teams-dialog enterprise-dialog"
      onOpenChange={(open) => {
        if (!open) onCancel()
      }}
      footer={
        <Button variant="inverse" size="30" onClick={onCancel}>
          Done
        </Button>
      }
    >
      <div className="enterprise-link">
        <code>{INVITE_LINK}</code>
        <Button
          variant="tinted"
          size="30"
          onClick={() => void copyInvite().then(setCopied)}
        >
          {copied ? "Copied" : "Copy"}
        </Button>
      </div>
    </Dialog>
  )
}

export function AddAdminDialog({
  people,
  orgName,
  onAdd,
  onCancel,
}: {
  people: readonly Person[]
  orgName: (id: string) => string
  onAdd: (person: string) => void
  onCancel: () => void
}) {
  const [picked, setPicked] = useState<string>()
  return (
    <Step
      title="Add an enterprise admin"
      nextLabel="Add"
      next={picked ? () => onAdd(picked) : undefined}
      onCancel={onCancel}
    >
      <PersonPicker
        people={people}
        picked={picked}
        onPick={setPicked}
        side={(person) => orgName(person.org)}
      />
    </Step>
  )
}
