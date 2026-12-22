import { useState, type CSSProperties } from "react"
import { Button } from "@nessa-ui/react/button"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { DocPeople, DocReachRow, DocUnlockRow } from "./doc-sharing"
import { DesktopIcon } from "../ui/icons"
import { openTab } from "./artifact-tabs"
import { notesTab, tripTab } from "./own-tabs"
import { sharedSessionId } from "./sample-ids"
import {
  mockState,
  privateAddressOf,
  setMock,
  useMock,
  you,
  type PageTab,
  type PublishedItem,
} from "./model"
import {
  AccessRows,
  Avatar,
  BuildersTab,
  LinkRow,
  PeopleTab,
  Pick,
  VersionRow,
  VersionsTab,
  type AccessChoices,
} from "./publish-dialog"
import "./publish.css"

function openPublished(item: PublishedItem) {
  const own = [tripTab, notesTab].find((each) => each.id === item.artifactId)
  openTab(
    own ?? {
      id: item.artifactId,
      kind: item.kind === "app" ? "page" : "document",
      title: item.name,
      sessionId: sharedSessionId,
    },
  )
}

const names: Readonly<Record<PageTab, string>> = {
  general: "General",
  people: "People",
  visits: "Visits",
  versions: "Versions",
  builders: "Builders",
}

const back = () => setMock({ page: null, libraryTab: "artifacts" })

export function PageSettings({ id }: { id: string }) {
  const item = useMock((state) => state.published.find((each) => each.id === id))
  const tab = useMock((state) => state.pageTab)
  if (!item) return null
  const tabs = (Object.keys(names) as PageTab[]).filter(
    (each) => each !== "builders" || item.kind === "app",
  )
  return (
    <div className="library-page pm-page">
      <div className="library-head">
        <nav className="library-crumb" aria-label="Library">
          <button type="button" className="library-crumb-back" onClick={back}>
            Library
          </button>
          <DesktopIcon name="chevronRight" size={14} />
        </nav>
        <h1 className="library-title">{item.name}</h1>
      </div>
      <Tabs
        value={tab}
        onValueChange={(next) => {
          const found = tabs.find((each) => each === next)
          if (found) setMock({ pageTab: found, history: false })
        }}
      >
        <TabsList aria-label={item.name} className="library-tabs">
          {tabs.map((each) => (
            <TabsTrigger key={each} value={each} className="library-tab">
              {names[each]}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
      <div className="pm-page-body">
        {tab === "general" ? <General key={id} item={item} /> : null}
        {tab === "people" ? <People item={item} /> : null}
        {tab === "visits" ? <Visits item={item} /> : null}
        {tab === "versions" ? <Versions item={item} /> : null}
        {tab === "builders" ? <Builders item={item} /> : null}
      </div>
    </div>
  )
}

function General({ item }: { item: PublishedItem }) {
  const [choices, setChoices] = useState<AccessChoices>({
    reach: "link",
    together: true,
    remix: false,
  })
  const paid = useMock((state) => state.paid)
  const docClosed = useMock((state) => !state.docPublic)
  return (
    <>
      <Address
        item={item}
        closed={item.kind === "doc" ? docClosed : choices.reach === "invited"}
      />
      <div className="pm-rows">
        {item.kind === "doc" ? (
          <>
            <DocReachRow />
            <DocUnlockRow />
          </>
        ) : (
          <AccessRows
            choices={choices}
            onChoices={(change) => setChoices((now) => ({ ...now, ...change }))}
            remix
          />
        )}
        {paid ? null : (
          <div className="pm-row">
            <span className="pm-row-name">Made with Nessa badge</span>
            <span className="pm-owner">Free plan only</span>
          </div>
        )}
      </div>
      <div className="pm-row pm-delete-row">
        <span className="pm-row-name">Delete this page</span>
        <Button
          variant="danger"
          size="28"
          className="pm-delete"
          onClick={() => setMock({ deleting: item.id })}
        >
          Delete…
        </Button>
      </div>
    </>
  )
}

const ending = "-saurav.nessa.page"

function Address({ item, closed }: { item: PublishedItem; closed: boolean }) {
  const [name, setName] = useState<string | null>(null)
  if (closed)
    return (
      <LinkRow
        address={privateAddressOf(item.kind, item.address.slice(0, -ending.length))}
        onOpen={() => openPublished(item)}
      />
    )
  if (name === null)
    return (
      <>
        <LinkRow address={item.address} onOpen={() => openPublished(item)} />
        <div className="pm-rows">
          <div className="pm-row">
            <span className="pm-row-name">Address</span>
            <button
              type="button"
              className="pm-text"
              onClick={() => setName(item.address.slice(0, -ending.length))}
            >
              Change
            </button>
          </div>
        </div>
      </>
    )
  return (
    <>
      <label className="pm-address-field">
        <input
          aria-label="Address"
          value={name}
          spellCheck={false}
          onChange={(event) =>
            setName(event.target.value.toLowerCase().replace(/[^a-z0-9-]/g, "-"))
          }
        />
        <span>{ending}</span>
      </label>
      <div className="pm-foot">
        <span>The old link stops working.</span>
        <Button variant="tinted" size="28" onClick={() => setName(null)}>
          Cancel
        </Button>
        <Button
          variant="inverse"
          size="28"
          disabled={name === ""}
          onClick={() => {
            setMock({
              published: mockState().published.map((each) =>
                each.id === item.id ? { ...each, address: name + ending } : each,
              ),
            })
            setName(null)
          }}
        >
          Save
        </Button>
      </div>
    </>
  )
}

const owner = { id: "saurav", name: you, role: "owner", here: true } as const

function JustYou() {
  return (
    <ul className="pm-rows">
      <li className="pm-row">
        <Avatar member={owner} />
        <span className="pm-row-name">{you}</span>
        <span className="pm-owner">Owner</span>
      </li>
    </ul>
  )
}

function People({ item }: { item: PublishedItem }) {
  if (item.id === "trip-planner") return <PeopleTab />
  if (item.id === "lisbon-notes") return <DocPeople />
  return <JustYou />
}

function Builders({ item }: { item: PublishedItem }) {
  return item.id === "trip-planner" ? <BuildersTab /> : <JustYou />
}

function Versions({ item }: { item: PublishedItem }) {
  if (item.id === "trip-planner") return <VersionsTab />
  return (
    <ul className="pm-rows">
      <VersionRow
        version={{ n: 1, what: "First version", by: you, when: item.when }}
        live
      />
    </ul>
  )
}

const opens = [
  3, 5, 4, 2, 6, 8, 5, 4, 7, 9, 6, 5, 8, 11, 7, 6, 9, 12, 10, 8, 14, 19, 12, 11, 16, 23,
  31, 18, 22, 27,
]

type Span = "week" | "month"
const spans: Readonly<Record<Span, string>> = {
  week: "Last 7 days",
  month: "Last 30 days",
}

const dayOf = (ago: number) =>
  new Date(Date.UTC(2026, 11, 22 - ago)).toLocaleDateString("en-GB", {
    day: "numeric",
    month: "short",
    timeZone: "UTC",
  })

function Visits({ item }: { item: PublishedItem }) {
  const [span, setSpan] = useState<Span>("month")
  const share = item.id === "trip-planner" ? 1 : 0.4
  const days = opens
    .slice(span === "week" ? -7 : 0)
    .map((each) => Math.ceil(each * share))
  const total = days.reduce((sum, each) => sum + each, 0)
  const most = Math.max(...days)
  const chat = Math.round(total * 0.31)
  const mail = Math.round(total * 0.12)
  const from: readonly [string, number][] = [
    ["The link, opened directly", total - chat - mail],
    ["WhatsApp", chat],
    ["Email", mail],
  ]
  return (
    <>
      <div className="pm-stats">
        <span>
          <strong>{total}</strong> opens
        </span>
        <span>
          <strong>{Math.round(total * 0.16)}</strong> people
        </span>
        <Pick value={span} names={spans} label="Shown days" onPick={setSpan} />
      </div>
      <div className="pm-bars" role="group" aria-label="Opens per day">
        {days.map((count, at) => {
          const day = dayOf(days.length - 1 - at)
          return (
            <button
              key={day}
              type="button"
              aria-label={`${day}: ${count} opens`}
              style={{ "--tall": `${(count / most) * 100}%` } as CSSProperties}
            >
              <i />
              <span>
                {day} · {count} opens
              </span>
            </button>
          )
        })}
      </div>
      <div className="pm-bar-ends">
        <span>{dayOf(days.length - 1)}</span>
        <span>Today</span>
      </div>
      <ul className="pm-rows">
        {from.map(([name, count]) => (
          <li key={name} className="pm-row">
            <span className="pm-row-name">{name}</span>
            <span className="pm-number">{count}</span>
          </li>
        ))}
      </ul>
    </>
  )
}
