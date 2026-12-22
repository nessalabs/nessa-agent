import { useState, type CSSProperties, type ReactNode } from "react"
import { RandomAvatar } from "@nessa-ui/react/random-avatar"
import { Switch } from "@nessa-ui/react/switch"
import { writeClipboardText } from "../../host"
import { Thumb } from "../library/ui/library-gallery"
import { DesktopIcon } from "../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
  MenuSeparator,
} from "../ui/menu"
import { showScene } from "./driver"
import {
  hoursLimit,
  megabytesLimit,
  mockState,
  publishLimit,
  setMock,
  liveApps,
  useMock,
  type ArtifactTab,
  type CloudShelf,
  type PublishedItem,
} from "./model"
import { openTab } from "./artifact-tabs"
import { notesTab, tripTab } from "./own-tabs"
import "./publish.css"

const shelfScenes: Readonly<Record<CloudShelf, string>> = {
  published: "library-published",
  live: "library-live",
  copies: "library-copies",
}

const sum = (all: readonly number[]) => all.reduce((total, each) => total + each, 0)

export function CloudUsage({
  current,
  onChoose = (shelf) => showScene(shelfScenes[shelf]),
}: {
  current?: CloudShelf
  onChoose?: (shelf: CloudShelf) => void
}) {
  const published = useMock((state) => state.published.length)
  const copied = useMock((state) => sum(state.cloudCopies.map((each) => each.megabytes)))
  const hours = sum(liveApps.map((each) => each.hours))
  const meters: readonly [CloudShelf, string, number, number, string][] = [
    ["published", "Published", published, publishLimit, ""],
    ["live", "Live time", hours, hoursLimit, " hours"],
    ["copies", "Copies", copied, megabytesLimit, " MB"],
  ]
  return (
    <div className="pm-meters" data-choosing={current !== undefined || undefined}>
      {meters.map(([shelf, label, used, limit, unit]) => (
        <button
          key={shelf}
          type="button"
          className="pm-meter"
          data-cloud-shelf={shelf}
          aria-pressed={current === undefined ? undefined : current === shelf}
          onClick={() => onChoose(shelf)}
        >
          <span>
            {label}
            {current === undefined ? <DesktopIcon name="chevronRight" size={12} /> : null}
          </span>
          <strong>
            {used}{" "}
            <small>
              of {limit}
              {unit}
            </small>
          </strong>
          <i style={{ "--used": `${(used / limit) * 100}%` } as CSSProperties} />
        </button>
      ))}
    </div>
  )
}

export function CloudLibrary({ query }: { query: string }) {
  const shelf = useMock((state) => state.cloud) ?? "published"
  const wanted = query.trim().toLocaleLowerCase()
  const matches = (name: string) => name.toLocaleLowerCase().includes(wanted)
  return (
    <div className="pm-cloud-library">
      <CloudUsage
        current={shelf}
        onChoose={(next) =>
          mockState().browser === null
            ? showScene(shelfScenes[next])
            : setMock({ cloud: next })
        }
      />
      {shelf === "published" ? <Published matches={matches} /> : null}
      {shelf === "live" ? <LiveApps matches={matches} /> : null}
      {shelf === "copies" ? <Copies matches={matches} /> : null}
    </div>
  )
}

type Matches = (name: string) => boolean

const ownTabs: Readonly<Record<string, ArtifactTab>> = {
  "trip-planner": tripTab,
  "lisbon-notes": notesTab,
}

function open(item: PublishedItem) {
  const tab = Object.hasOwn(ownTabs, item.id) ? ownTabs[item.id] : undefined
  if (tab && mockState().browser === null) openTab(tab)
  else setMock({ browser: "sample", sample: item })
}

function Published({ matches }: { matches: Matches }) {
  const published = useMock((state) => state.published)
  const shown = published.filter((each) => matches(each.name))
  if (shown.length === 0)
    return (
      <p className="library-empty">
        {published.length === 0 ? "Nothing published yet." : "Nothing matches."}
      </p>
    )
  return (
    <ul role="list" className="library-grid">
      {shown.map((each) => (
        <li key={each.id}>
          <Card
            name={each.name}
            meta={each.address}
            kind={each.kind === "app" ? "page" : "document"}
            onOpen={() => open(each)}
          >
            <PublishedMenu item={each} />
          </Card>
        </li>
      ))}
    </ul>
  )
}

function PublishedMenu({ item }: { item: PublishedItem }) {
  const settings =
    item.id === "trip-planner"
      ? "publish-live"
      : item.id === "lisbon-notes"
        ? "doc-share"
        : undefined
  return (
    <>
      <MenuItem onSelect={() => open(item)}>Open</MenuItem>
      <MenuItem onSelect={() => void writeClipboardText(`https://${item.address}`)}>
        Copy link
      </MenuItem>
      {settings ? (
        <MenuItem onSelect={() => showScene(settings)}>Share settings</MenuItem>
      ) : null}
      <MenuSeparator />
      <MenuItem
        onSelect={() =>
          setMock({
            published: mockState().published.filter((each) => each.id !== item.id),
          })
        }
      >
        Take down
      </MenuItem>
    </>
  )
}

function LiveApps({ matches }: { matches: Matches }) {
  const published = useMock((state) => state.published)
  const shown = liveApps.flatMap((app) => {
    const item = published.find((each) => each.id === app.id)
    return item && matches(item.name) ? [{ ...app, item }] : []
  })
  if (shown.length === 0) return <p className="library-empty">Nothing matches.</p>
  return (
    <ul role="list" className="pm-rows">
      {shown.map(({ item, when, people, hours }) => (
        <li key={item.id}>
          <button type="button" className="pm-row" onClick={() => open(item)}>
            <span className="pm-row-text">
              <span className="pm-row-name">{item.name}</span>
              <small>{when}</small>
            </span>
            <span className="pm-pile">
              {people.map((name) => (
                <RandomAvatar
                  key={name}
                  className="pm-avatar"
                  seed={name.toLowerCase()}
                  name={name}
                />
              ))}
            </span>
            <span className="pm-hours">{hours} hours</span>
          </button>
        </li>
      ))}
    </ul>
  )
}

function Copies({ matches }: { matches: Matches }) {
  const copies = useMock((state) => state.cloudCopies)
  const keep = useMock((state) => state.keepCopies)
  const shown = copies.filter((each) => matches(each.name))
  return (
    <>
      <label className="pm-keep">
        <span className="pm-row-text">
          <span className="pm-row-name">Keep copies of my artifacts</span>
          <small>Encrypted, so you can read them while this computer is off.</small>
        </span>
        <Switch
          aria-label="Keep copies of my artifacts"
          checked={keep}
          onCheckedChange={(next) =>
            setMock(
              next ? { dialog: "password" } : { keepCopies: false, cloudCopies: [] },
            )
          }
        />
      </label>
      {keep && shown.length === 0 ? (
        <p className="library-empty">
          {copies.length > 0 ? "Nothing matches." : "No copies yet."}
        </p>
      ) : null}
      <ul role="list" className="library-grid">
        {shown.map((each) => (
          <li key={each.id}>
            <Card
              name={each.name}
              meta={`${each.from} · ${each.megabytes} MB`}
              kind={each.kind}
              onOpen={() => showScene("library-copy")}
              still={each.id !== "lisbon-notes"}
            >
              <MenuItem
                onSelect={() =>
                  setMock({
                    cloudCopies: mockState().cloudCopies.filter(
                      (one) => one.id !== each.id,
                    ),
                  })
                }
              >
                Delete copy
              </MenuItem>
            </Card>
          </li>
        ))}
      </ul>
    </>
  )
}

function Card({
  name,
  meta,
  kind,
  onOpen,
  still = false,
  children,
}: {
  name: string
  meta: string
  kind: Parameters<typeof Thumb>[0]["kind"]
  onOpen: () => void
  still?: boolean
  children: ReactNode
}) {
  const [menu, setMenu] = useState(false)
  return (
    <div className="library-card">
      <button
        type="button"
        className="library-card-open"
        aria-label={`Open ${name}`}
        disabled={still}
        onClick={onOpen}
      >
        <span className="library-thumb">
          <Thumb kind={kind} title={name} />
        </span>
        <span className="library-card-text">
          <span className="library-card-title">{name}</span>
          <span className="library-card-meta">{meta}</span>
        </span>
      </button>
      <DropdownMenu open={menu} onOpenChange={setMenu}>
        <DropdownMenuTrigger asChild>
          <button
            type="button"
            className="library-card-more"
            aria-label={`More for ${name}`}
          >
            <DesktopIcon name="moreHorizontal" size={15} />
          </button>
        </DropdownMenuTrigger>
        <DropdownMenuContent align="end">{children}</DropdownMenuContent>
      </DropdownMenu>
    </div>
  )
}
