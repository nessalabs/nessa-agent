import { useEffect, useState, type ReactNode } from "react"
import {
  ArrowUpRight,
  Check,
  ChevronDown,
  ChevronLeft,
  Copy,
  Sparkle,
} from "lucide-react"
import { Button } from "@nessa-ui/react/button"
import { Dialog } from "@nessa-ui/react/dialog"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { Switch } from "@nessa-ui/react/switch"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuRadioGroup,
  MenuRadioItem,
  MenuSeparator,
} from "../ui/menu"
import { showScene } from "./driver"
import {
  addressOf,
  isLive,
  mockState,
  newest,
  publishLimit,
  reachNames,
  roleNames,
  setMock,
  useMock,
  you,
  type DialogTab,
  type Member,
  type Reach,
  type Role,
  type Version,
} from "./model"
import { tripArtifactId } from "./sample-ids"
import { DeletePage } from "./delete-dialog"
import { approvalCode } from "./recovery-code"
import "./publish.css"

const close = () => setMock({ dialog: null })

export function PublishDialog() {
  const dialog = useMock((state) => state.dialog)
  const browsing = useMock((state) => state.browser !== null)
  const deleting = useMock((state) =>
    state.published.find((each) => each.id === state.deleting),
  )
  if (browsing) return null
  if (deleting) return <DeletePage key={deleting.id} item={deleting} />
  if (dialog === null) return null
  if (dialog === "password") return <VaultPassword />
  if (dialog === "approve") return <ApproveComputer />
  return dialog === "doc" ? <DocShare /> : <AppPublish />
}

function AppPublish() {
  const step = useMock((state) => state.step)
  const live = useMock(isLive)
  if (step === "signin") return <SignIn />
  if (step === "full") return <ShelfFull />
  if (step === "paused") return <Paused />
  if (step === "behind" || step === "merging" || step === "merged") return <Behind />
  if (step === "down") return <Down />
  return live ? <Live /> : <First />
}

function Frame({
  title,
  footer,
  children,
}: {
  title: string
  footer?: ReactNode
  children: ReactNode
}) {
  return (
    <Dialog
      open
      size="md"
      title={title}
      className="pm-dialog"
      footer={footer}
      onOpenChange={(open) => {
        if (!open) close()
      }}
    >
      {children}
    </Dialog>
  )
}

function Cancel({ label = "Cancel" }: { label?: string }) {
  return (
    <Button variant="tinted" size="30" onClick={close}>
      {label}
    </Button>
  )
}

function First() {
  const step = useMock((state) => state.step)
  const address = useMock((state) => state.address)
  const taken = address === "trip"
  const busy = step === "publishing"
  useEffect(() => {
    if (!busy) return
    const timer = window.setTimeout(() => {
      const { address: name, published } = mockState()
      setMock({
        step: "live",
        live: 1,
        versions: [{ n: 1, what: "First version", by: you, when: "Just now" }],
        people: [{ id: "saurav", name: you, role: "owner", here: true }],
        published: [
          {
            id: "trip-planner",
            artifactId: tripArtifactId,
            name: "Trip planner",
            kind: "app",
            address: addressOf(name),
            when: "Just now",
          },
          ...published,
        ],
      })
    }, 1500)
    return () => window.clearTimeout(timer)
  }, [busy])
  return (
    <Frame
      title="Publish Trip planner"
      footer={
        <>
          <Cancel />
          <Button
            variant="inverse"
            size="30"
            disabled={busy || taken || address === ""}
            onClick={() => setMock({ step: "publishing" })}
          >
            {busy ? "Publishing…" : "Publish"}
          </Button>
        </>
      }
    >
      <label className="pm-address-field">
        <input
          aria-label="Address"
          value={address}
          disabled={busy}
          spellCheck={false}
          size={Math.max(4, address.length)}
          onChange={(event) =>
            setMock({
              address: event.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"),
            })
          }
        />
        <span>-saurav.nessa.page</span>
        <small data-bad={taken || undefined}>{taken ? "Taken" : <Check />}</small>
      </label>
      <Access />
      <p className="pm-note">People who open the app can also read its code.</p>
    </Frame>
  )
}

export interface AccessChoices {
  readonly reach: Reach
  readonly together: boolean
  readonly remix: boolean
}

function Access({ remix = false }: { remix?: boolean }) {
  const reach = useMock((state) => state.reach)
  const together = useMock((state) => state.together)
  const copies = useMock((state) => state.remix)
  return (
    <div className="pm-rows">
      <AccessRows
        choices={{ reach, together, remix: copies }}
        onChoices={setMock}
        remix={remix}
      />
    </div>
  )
}

export function AccessRows({
  choices,
  onChoices,
  remix,
}: {
  choices: AccessChoices
  onChoices: (change: Partial<AccessChoices>) => void
  remix: boolean
}) {
  return (
    <>
      <div className="pm-row">
        <span className="pm-row-name">Who can open it</span>
        <Pick<Reach>
          value={choices.reach}
          names={reachNames}
          label="Who can open it"
          onPick={(reach) => onChoices({ reach })}
        />
      </div>
      <div className="pm-row">
        <span className="pm-row-name">Use it together, live</span>
        <Switch
          aria-label="Use it together, live"
          checked={choices.together}
          onCheckedChange={(together) => onChoices({ together })}
        />
      </div>
      {remix ? (
        <div className="pm-row">
          <span className="pm-row-name">Let others make their own copy</span>
          <Switch
            aria-label="Let others make their own copy"
            checked={choices.remix}
            onCheckedChange={(next) => onChoices({ remix: next })}
          />
        </div>
      ) : null}
    </>
  )
}

export function Pick<T extends string>({
  value,
  names,
  label,
  onPick,
  extra,
}: {
  value: T
  names: Readonly<Record<T, string>>
  label: string
  onPick: (value: T) => void
  extra?: ReactNode
}) {
  const choices = Object.keys(names) as T[]
  return (
    <DropdownMenu>
      <DropdownMenuTrigger asChild>
        <button
          type="button"
          className="pm-pick"
          aria-label={`${label}: ${names[value]}`}
        >
          <span>{names[value]}</span>
          <ChevronDown />
        </button>
      </DropdownMenuTrigger>
      <DropdownMenuContent align="end">
        <MenuRadioGroup
          value={value}
          onValueChange={(next) => {
            const found = choices.find((choice) => choice === next)
            if (found) onPick(found)
          }}
        >
          {choices.map((choice) => (
            <MenuRadioItem key={choice} value={choice}>
              {names[choice]}
            </MenuRadioItem>
          ))}
        </MenuRadioGroup>
        {extra}
      </DropdownMenuContent>
    </DropdownMenu>
  )
}

const tabNames: Readonly<Record<DialogTab, string>> = {
  link: "Link",
  people: "People",
}

const tabScenes: Readonly<Record<DialogTab, string>> = {
  link: "publish-live",
  people: "people-list",
}

function Live() {
  const tab = useMock((state) => state.tab)
  return (
    <Frame title="Trip planner">
      <Tabs
        value={tab}
        onValueChange={(next) => {
          const found = (Object.keys(tabNames) as DialogTab[]).find(
            (each) => each === next,
          )
          if (found) setMock({ tab: found, history: false })
        }}
      >
        <TabsList aria-label="Trip planner" className="pm-tabs-list">
          {(Object.keys(tabNames) as DialogTab[]).map((each) => (
            <TabsTrigger key={each} value={each} data-scene={tabScenes[each]}>
              {tabNames[each]}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
      <div className="pm-panel">
        {tab === "link" ? <LinkTab /> : null}
        {tab === "people" ? <PeopleTab /> : null}
      </div>
    </Frame>
  )
}

function useCopied(): readonly [boolean, () => void] {
  const [copied, setCopied] = useState(false)
  useEffect(() => {
    if (!copied) return
    const timer = window.setTimeout(() => setCopied(false), 1600)
    return () => window.clearTimeout(timer)
  }, [copied])
  return [copied, () => setCopied(true)]
}

export function LinkRow({
  address,
  onOpen,
  what = "Copy link",
}: {
  address: string
  onOpen?: () => void
  what?: string
}) {
  const [copied, copy] = useCopied()
  return (
    <div className="pm-link">
      <span className="pm-link-address">{address}</span>
      {onOpen ? (
        <Button variant="ghost" size="icon-sm" label="Open in browser" onClick={onOpen}>
          <ArrowUpRight />
        </Button>
      ) : null}
      <Button variant="inverse" size="28" className="pm-copy" onClick={copy}>
        {copied ? <Check /> : <Copy />}
        {copied ? "Copied" : what}
      </Button>
    </div>
  )
}

function LinkTab() {
  const address = useMock((state) => state.address)
  const live = useMock((state) => state.live)
  const latest = useMock(newest)
  const what = useMock((state) => state.versions[0]?.what ?? "")
  const [updating, setUpdating] = useState(false)
  useEffect(() => {
    if (!updating) return
    const timer = window.setTimeout(() => {
      setMock({ live: newest(mockState()) })
      setUpdating(false)
    }, 1100)
    return () => window.clearTimeout(timer)
  }, [updating])
  return (
    <>
      <LinkRow
        address={addressOf(address)}
        onOpen={() => showScene("open-together", { guest: you })}
      />
      {latest > live ? (
        <div className="pm-callout">
          <span>
            <strong>Version {latest} is ready</strong>
            <small>{what}</small>
            <small>People still see version {live}.</small>
          </span>
          <Button
            variant="tinted"
            size="28"
            disabled={updating}
            onClick={() => setUpdating(true)}
          >
            {updating ? "Updating…" : "Update"}
          </Button>
        </div>
      ) : null}
      <Access remix />
      <div className="pm-foot">
        <span>Version {live} is live.</span>
        <AllSettings scene="page-general" />
      </div>
    </>
  )
}

function AllSettings({ scene }: { scene: string }) {
  return (
    <button type="button" className="pm-text" onClick={() => showScene(scene)}>
      All settings
    </button>
  )
}

export function Avatar({ member }: { member: Member }) {
  return member.kind === "agent" ? (
    <span className="pm-agent">
      <Sparkle />
    </span>
  ) : (
    <RandomAvatar className="pm-avatar" seed={member.id} name={member.name} />
  )
}

function MemberRow({
  member,
  here,
  onRole,
  onRemove,
}: {
  member: Member
  here: string
  onRole: (role: Role) => void
  onRemove: () => void
}) {
  return (
    <li className="pm-row">
      <Avatar member={member} />
      <span className="pm-row-text">
        <span className="pm-row-name">{member.name}</span>
        <small>{here}</small>
      </span>
      {member.role === "owner" ? (
        <span className="pm-owner">Owner</span>
      ) : (
        <Pick<Role>
          value={member.role}
          names={roleNames}
          label={`What ${member.name} can do`}
          onPick={onRole}
          extra={
            <>
              <MenuSeparator />
              <MenuItem onSelect={onRemove}>Remove</MenuItem>
            </>
          }
        />
      )}
    </li>
  )
}

function whereabouts(member: Member): string {
  if (member.kind === "agent") return member.here ? "Helping now" : "Away"
  const kind = member.kind === "guest" ? "Guest" : "Nessa account"
  return member.here ? `Here now · ${kind}` : `Away · ${kind}`
}

export function PeopleTab() {
  const people = useMock((state) => state.people)
  const history = useMock((state) => state.history)
  const change = (next: readonly Member[]) => setMock({ people: next })
  if (history)
    return (
      <>
        <div className="pm-crumb">
          <Button
            variant="ghost"
            size="icon-sm"
            label="Back to people"
            onClick={() => setMock({ history: false })}
          >
            <ChevronLeft />
          </Button>
          <span>Earlier copies</span>
        </div>
        <Copies />
      </>
    )
  return (
    <>
      <Invite />
      <ul className="pm-rows">
        {people.map((member) => (
          <MemberRow
            key={member.id}
            member={member}
            here={whereabouts(member)}
            onRole={(role) =>
              change(
                people.map((each) => (each.id === member.id ? { ...each, role } : each)),
              )
            }
            onRemove={() => change(people.filter((each) => each.id !== member.id))}
          />
        ))}
      </ul>
      {people.some((member) => member.kind === "agent") ? null : (
        <button
          type="button"
          className="pm-text pm-add-agent"
          onClick={() =>
            change([
              ...people,
              {
                id: "agent",
                name: "Your agent",
                role: "edit",
                here: true,
                kind: "agent",
              },
            ])
          }
        >
          Add your agent
        </button>
      )}
      <div className="pm-foot">
        <span />
        <button
          type="button"
          className="pm-text"
          onClick={() => setMock({ history: true })}
        >
          Earlier copies
        </button>
      </div>
    </>
  )
}

function Invite() {
  const [role, setRole] = useState<Role>("edit")
  const [copied, copy] = useCopied()
  return (
    <div className="pm-link">
      <span className="pm-link-address">Anyone with the invite link</span>
      <Pick<Role>
        value={role}
        names={roleNames}
        label="What the link allows"
        onPick={setRole}
      />
      <Button variant="inverse" size="28" className="pm-copy" onClick={copy}>
        {copied ? <Check /> : <Copy />}
        {copied ? "Copied" : "Copy link"}
      </Button>
    </div>
  )
}

const savedCopies = [
  { id: "now", when: "Now", what: "7 ideas, 3 bookings" },
  { id: "noon", when: "Today, 12:10", what: "6 ideas, 2 bookings" },
  { id: "eve", when: "Yesterday, 21:42", what: "4 ideas, 1 booking" },
  { id: "sun", when: "Sunday, 18:05", what: "Just started" },
] as const

function Copies() {
  const [current, setCurrent] = useState<string>("now")
  return (
    <ul className="pm-rows">
      {savedCopies.map((copy) => (
        <li key={copy.id} className="pm-row">
          <span className="pm-row-text">
            <span className="pm-row-name">{copy.when}</span>
            <small>{copy.what}</small>
          </span>
          {copy.id === current ? (
            <span className="pm-owner">Shown to everyone</span>
          ) : (
            <Button variant="tinted" size="28" onClick={() => setCurrent(copy.id)}>
              Go back to this
            </Button>
          )}
        </li>
      ))}
    </ul>
  )
}

export function BuildersTab() {
  const builders = useMock((state) => state.builders)
  const [email, setEmail] = useState("")
  const invite = () => {
    const name = email.split("@")[0]?.trim()
    if (!name) return
    setMock({
      builders: [
        ...builders,
        {
          id: name,
          name: name.slice(0, 1).toUpperCase() + name.slice(1),
          role: "edit",
          here: false,
        },
      ],
    })
    setEmail("")
  }
  return (
    <>
      <p className="pm-lead">
        Builders change the app from their own Nessa, with their own agent.
      </p>
      <div className="pm-link">
        <input
          aria-label="Invite a builder by email"
          placeholder="Invite by email"
          value={email}
          onChange={(event) => setEmail(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === "Enter") invite()
          }}
        />
        <Button
          variant="inverse"
          size="28"
          disabled={!email.includes("@")}
          onClick={invite}
        >
          Invite
        </Button>
      </div>
      <ul className="pm-rows">
        {builders.map((builder) => (
          <li key={builder.id} className="pm-row">
            <Avatar member={builder} />
            <span className="pm-row-text">
              <span className="pm-row-name">{builder.name}</span>
              <small>
                {builder.role === "owner"
                  ? "Owner"
                  : builder.here
                    ? "Trying a draft now"
                    : "Invited"}
              </small>
            </span>
            {builder.role === "owner" ? null : (
              <button
                type="button"
                className="pm-text"
                onClick={() =>
                  setMock({ builders: builders.filter((each) => each.id !== builder.id) })
                }
              >
                Remove
              </button>
            )}
          </li>
        ))}
      </ul>
      <div className="pm-foot">
        <span>Draft 5 is open for testing.</span>
        <Button variant="tinted" size="28" onClick={() => showScene("build-draft")}>
          Open draft
        </Button>
      </div>
    </>
  )
}

export function VersionsTab() {
  const versions = useMock((state) => state.versions)
  const live = useMock((state) => state.live)
  return (
    <ul className="pm-rows">
      {versions.map((version) => (
        <VersionRow key={version.n} version={version} live={version.n === live} />
      ))}
    </ul>
  )
}

export function VersionRow({ version, live }: { version: Version; live: boolean }) {
  const current = useMock((state) => state.live)
  return (
    <li className="pm-row">
      <span className="pm-row-text">
        <span className="pm-row-name">{version.what}</span>
        <small>
          Version {version.n} · {version.by} · {version.when}
        </small>
      </span>
      {live ? (
        <span className="pm-live">Live</span>
      ) : (
        <Button variant="tinted" size="28" onClick={() => setMock({ live: version.n })}>
          {version.n > current ? "Make live" : "Go back to this"}
        </Button>
      )}
    </li>
  )
}

function Down() {
  return (
    <Frame
      title="Trip planner isn’t published"
      footer={
        <>
          <Cancel label="Close" />
          <Button variant="inverse" size="30" onClick={() => showScene("publish-new")}>
            Publish again
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        Its page was deleted. Your own copy is still here, and you can publish it again.
      </p>
    </Frame>
  )
}

function SignIn() {
  const [waiting, setWaiting] = useState(false)
  useEffect(() => {
    if (!waiting) return
    const timer = window.setTimeout(() => showScene("publish-new"), 1500)
    return () => window.clearTimeout(timer)
  }, [waiting])
  return (
    <Frame
      title="Sign in to publish"
      footer={
        <>
          <Cancel />
          <Button
            variant="inverse"
            size="30"
            disabled={waiting}
            onClick={() => setWaiting(true)}
          >
            {waiting ? "Waiting for your browser…" : "Sign in with Nessa"}
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        Publishing uses your free Nessa Cloud account. Your chats and files stay on this
        computer.
      </p>
    </Frame>
  )
}

function ShelfFull() {
  const published = useMock((state) => state.published)
  const room = publishLimit - published.length
  return (
    <Frame
      title={room > 0 ? "Ready to publish" : "You’ve published 10 of 10"}
      footer={
        <>
          <Cancel />
          <Button
            variant="inverse"
            size="30"
            disabled={room <= 0}
            onClick={() => showScene("publish-new", { published })}
          >
            Continue
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        {room > 0
          ? "There’s room for Trip planner now."
          : "Delete one to make room for Trip planner. Your own copy stays in your Library."}
      </p>
      <ul className="pm-rows">
        {[...published].reverse().map((each) => (
          <li key={each.id} className="pm-row">
            <span className="pm-row-text">
              <span className="pm-row-name">{each.name}</span>
              <small>
                {each.kind === "app" ? "App" : "Doc"} · Published{" "}
                {each.when.toLowerCase()}
              </small>
            </span>
            <Button
              variant="tinted"
              size="28"
              disabled={room > 0}
              onClick={() => setMock({ deleting: each.id })}
            >
              Delete…
            </Button>
          </li>
        ))}
      </ul>
    </Frame>
  )
}

function Paused() {
  return (
    <Frame title="Publishing is paused" footer={<Cancel label="Close" />}>
      <p className="pm-lead">
        Nessa has paused publishing for your account. What you already published stays
        online.
      </p>
      <a className="pm-text" href="mailto:support@nessalabs.com">
        Contact support
      </a>
    </Frame>
  )
}

function Behind() {
  const step = useMock((state) => state.step)
  useEffect(() => {
    if (step !== "merging") return
    const timer = window.setTimeout(() => setMock({ step: "merged" }), 1900)
    return () => window.clearTimeout(timer)
  }, [step])
  const merged = step === "merged"
  return (
    <Frame
      title={merged ? "Both changes are in" : "Maya published first"}
      footer={
        <>
          <Cancel label={merged ? "Look at it first" : "Cancel"} />
          <Button
            variant="inverse"
            size="30"
            disabled={step === "merging"}
            onClick={() =>
              merged
                ? showScene("publish-live", {
                    live: 5,
                    versions: [
                      { n: 5, what: "Total cost per person", by: you, when: "Just now" },
                      {
                        n: 4,
                        what: "Colour for each day",
                        by: "Maya",
                        when: "6 min ago",
                      },
                      ...mockState().versions,
                    ],
                  })
                : setMock({ step: "merging" })
            }
          >
            {step === "merging"
              ? "Agent is merging…"
              : merged
                ? "Publish version 5"
                : "Merge with agent"}
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        {merged
          ? "Your agent kept Maya’s change and added yours."
          : "Version 4 went live while you were working. Your change isn’t in it yet."}
      </p>
      <div className="pm-rows">
        <div className="pm-row">
          <Avatar member={{ id: "maya", name: "Maya", role: "edit", here: true }} />
          <span className="pm-row-text">
            <span className="pm-row-name">Colour for each day</span>
            <small>Maya · 6 min ago</small>
          </span>
          <span className="pm-live">Live</span>
        </div>
        <div className="pm-row">
          <Avatar member={{ id: "saurav", name: you, role: "owner", here: true }} />
          <span className="pm-row-text">
            <span className="pm-row-name">Total cost per person</span>
            <small>You · Just now</small>
          </span>
          <span className="pm-owner">{merged ? "Merged" : "Not published"}</span>
        </div>
      </div>
    </Frame>
  )
}

function DocShare() {
  return (
    <Frame title="Share Lisbon notes">
      <DocPeople />
      <div className="pm-foot">
        <span>Guests don’t need an account.</span>
        <AllSettings scene="page-doc" />
      </div>
    </Frame>
  )
}

export function DocPeople() {
  const people = useMock((state) => state.docPeople)
  return (
    <>
      <Invite />
      <ul className="pm-rows">
        {people.map((member) => (
          <MemberRow
            key={member.id}
            member={member}
            here={whereabouts(member)}
            onRole={(role) =>
              setMock({
                docPeople: people.map((each) =>
                  each.id === member.id ? { ...each, role } : each,
                ),
              })
            }
            onRemove={() =>
              setMock({ docPeople: people.filter((each) => each.id !== member.id) })
            }
          />
        ))}
      </ul>
    </>
  )
}

export function PublishAsk() {
  const address = useMock((state) => state.address)
  const [answer, setAnswer] = useState<"yes" | "no" | "asked">("asked")
  if (answer === "no") return <p className="pm-lead">Not published.</p>
  if (answer === "yes")
    return (
      <div className="pm-ask">
        <strong>Trip planner is live</strong>
        <LinkRow address={addressOf(address)} onOpen={() => showScene("open-join")} />
      </div>
    )
  return (
    <div className="pm-ask" role="group" aria-label="Publish Trip planner?">
      <strong>Publish Trip planner?</strong>
      <span>{addressOf(address)}</span>
      <span>Anyone with the link can open it and use it together.</span>
      <div>
        <Button variant="ghost" size="30" onClick={() => showScene("publish-new")}>
          Change…
        </Button>
        <span />
        <Button variant="tinted" size="30" onClick={() => setAnswer("no")}>
          Not now
        </Button>
        <Button variant="inverse" size="30" onClick={() => setAnswer("yes")}>
          Publish
        </Button>
      </div>
    </div>
  )
}

function ApproveComputer() {
  return (
    <Frame
      title="Approve MacBook Air?"
      footer={
        <>
          <Button variant="ghost" size="30" onClick={() => setMock({ dialog: null })}>
            Not me
          </Button>
          <Button variant="inverse" size="30" onClick={() => setMock({ dialog: null })}>
            Approve
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        It will be able to open your vault and synced artifacts. Check that it shows the
        same number.
      </p>
      <p className="pm-code">{approvalCode}</p>
    </Frame>
  )
}

const easy = (password: string) =>
  new Set(password).size === 1 ||
  "01234567890".includes(password) ||
  "09876543210".includes(password)

function VaultPassword() {
  const [password, setPassword] = useState("")
  const [again, setAgain] = useState("")
  const [code, setCode] = useState(false)
  const good = password.length >= 4 && !easy(password)
  if (code)
    return (
      <Frame
        title="Keep your recovery code"
        footer={
          <Button variant="inverse" size="30" onClick={() => showScene("library-synced")}>
            I’ve saved it
          </Button>
        }
      >
        <p className="pm-lead">
          If you lose all your devices, only this code can open your artifacts. We can’t
          show it again.
        </p>
        <LinkRow address="7KQM-4TXD-91RA-VH3E" what="Copy" />
      </Frame>
    )
  return (
    <Frame
      title="Set your Nessa vault password"
      footer={
        <>
          <Cancel />
          <Button
            variant="inverse"
            size="30"
            disabled={!good || again !== password}
            onClick={() => setCode(true)}
          >
            Continue
          </Button>
        </>
      }
    >
      <p className="pm-lead">
        One password for everything Nessa keeps safe, synced artifacts included.
      </p>
      <div className="pm-fields">
        <div className="pm-link">
          <input
            type="password"
            aria-label="Vault password"
            placeholder="Password"
            autoComplete="new-password"
            value={password}
            onChange={(event) => setPassword(event.target.value)}
          />
        </div>
        <div className="pm-link">
          <input
            type="password"
            aria-label="Password again"
            placeholder="Again"
            autoComplete="new-password"
            value={again}
            onChange={(event) => setAgain(event.target.value)}
          />
        </div>
      </div>
      <p className="pm-note" role="status">
        {password.length < 4
          ? "4 digits or more."
          : !good
            ? "Too easy to guess."
            : again !== "" && again !== password
              ? "These don’t match."
              : "Nessa never sees it and can’t reset it."}
      </p>
    </Frame>
  )
}
