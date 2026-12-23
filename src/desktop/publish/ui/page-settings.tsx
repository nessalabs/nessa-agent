import { hasNativeHost } from "../../../host"
import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { useNow } from "../../../clock"
import { refusalOf, useCloudSources, useHeld } from "../../cloud"
import { DesktopIcon } from "../../ui/icons"
import { ago } from "../../workspace/model/decisions"
import { openInBrowser } from "../../settings/adapters/boat-gateway"
import { everyRow } from "../application/every-row"
import type { PublishSource } from "../application/ports"
import type { PageAccess, PageRelease } from "../model/page"
import { accessFixed, openChange, pageAsPressed } from "../model/share"
import { AccessRow, SettingRow } from "./access-rows"
import { SharingNote, isBusy } from "./change-note"
import { PageBuilders, PageClash } from "./builders"
import { DeletePage } from "./delete-page"
import { LinkRow } from "./link-row"
import { AppRules, type LiveProps } from "./live-page"
import { GoPrivate, GoPublic } from "./mode-ask"
import { AppPeople, PeopleList } from "./page-people"
import { PageVisits } from "./page-visits"
import { Pick as Choose } from "./pick"
import { ReadShown } from "./read-shown"
import { dropRefusal, useSharing } from "./use-sharing"
import "../../library/ui/library.css"
import "./publish.css"
import "./share-action.css"

const tabNames = {
  general: "General",
  people: "People",
  visits: "Visits",
  versions: "Versions",
  builders: "Builders",
} as const
type Tab = keyof typeof tabNames

interface PageSettingsProps {
  readonly pageId: string
  readonly onBack: () => void
  readonly onArtifacts: () => void
}

export function PageSettings(props: PageSettingsProps) {
  const { publish } = useCloudSources()
  return publish ? <Settings key={props.pageId} source={publish} {...props} /> : null
}

function Settings({
  source,
  pageId,
  onBack,
  onArtifacts,
}: PageSettingsProps & { source: PublishSource }) {
  const sharing = useSharing(source, { pageId })
  const [tab, setTab] = useState<Tab>("general")
  const email = useState("")
  const [asked, setAsked] = useState<PageAccess | null>(null)
  const [deleting, setDeleting] = useState(false)
  const [merging, setMerging] = useState(false)
  const settled = useCallback(() => setMerging(false), [])
  const merge = () => {
    dropRefusal(sharing)
    setMerging(true)
  }
  const answered = useCallback(() => setAsked(null), [])
  const { read } = sharing
  const value = read.kind === "read" ? read.value : undefined
  const page = value?.standing.kind === "page" ? value.standing.page : undefined
  const people = value?.people ?? null
  const gone = read.kind === "failed" && refusalOf(read.error).kind === "gone"
  const tabs = (Object.keys(tabNames) as Tab[]).filter(
    (each) =>
      (each !== "visits" || page?.access !== "private") &&
      (each !== "builders" || page?.kind === "app"),
  )
  const shownTab = tabs.includes(tab) ? tab : "general"
  const live: LiveProps | undefined = page && {
    source,
    sharing,
    page,
    people,
    clash: value?.clash ?? null,
    onMerge: merge,
    onAccess: (access) => {
      dropRefusal(sharing)
      setAsked(access)
    },
  }
  return (
    <div className="library-page publish-page" data-page-settings={pageId}>
      <div className="library-head">
        <nav className="library-crumb" aria-label="Library">
          <button type="button" className="library-crumb-back" onClick={onBack}>
            Library
          </button>
          <DesktopIcon name="chevronRight" size={14} />
        </nav>
        <h1 className="library-title">
          {page?.name ?? (gone ? "Deleted page" : "Page")}
        </h1>
      </div>
      {gone ? (
        <p className="publish-lead publish-page-body">
          This page was deleted. Its link no longer works.
        </p>
      ) : live ? (
        <>
          <Tabs
            value={shownTab}
            onValueChange={(next) => {
              dropRefusal(sharing)
              setTab(tabs.find((each) => each === next) ?? "general")
            }}
          >
            <TabsList aria-label={live.page.name} className="library-tabs">
              {tabs.map((each) => (
                <TabsTrigger key={each} value={each} className="library-tab">
                  {tabNames[each]}
                </TabsTrigger>
              ))}
            </TabsList>
          </Tabs>
          <div className="publish-page-body">
            {shownTab === "general" ? (
              <General
                {...live}
                onDelete={() => {
                  dropRefusal(sharing)
                  setDeleting(true)
                }}
              />
            ) : null}
            {shownTab === "people" ? (
              live.page.kind === "app" ? (
                <AppPeople {...live} email={email} />
              ) : (
                <PeopleList {...live} email={email} />
              )
            ) : null}
            {shownTab === "visits" ? (
              <PageVisits source={source} pageId={pageId} />
            ) : null}
            {shownTab === "versions" ? (
              <Versions source={source} sharing={sharing} page={live.page} />
            ) : null}
            {shownTab === "builders" ? (
              <PageBuilders
                sharing={sharing}
                page={live.page}
                onMerge={merge}
                onOpenLink={openInBrowser(hasNativeHost())}
                onOpenArtifact={onArtifacts}
              />
            ) : null}
          </div>
          {merging ? (
            <PageClash
              sharing={sharing}
              name={live.page.name}
              onClose={settled}
              onSettled={settled}
            />
          ) : null}
          {asked === "public" ? (
            <GoPublic sharing={sharing} page={live.page} onDone={answered} />
          ) : null}
          {asked === "private" ? (
            <GoPrivate
              sharing={sharing}
              page={live.page}
              people={people}
              onDone={answered}
            />
          ) : null}
        </>
      ) : (
        <div className="publish-page-body">
          <ReadShown read={read}>{() => null}</ReadShown>
        </div>
      )}
      {deleting ? (
        <DeletePage
          sharing={sharing}
          pageId={pageId}
          onClose={() => setDeleting(false)}
          onDeleted={onBack}
        />
      ) : null}
    </div>
  )
}

const offlineWords = {
  stopped: "Nessa stopped this page, so nobody can open it.",
  down: "This page is taken down, so nobody can open it.",
  unpublished: "This page has no version online yet, so nobody can open it.",
} as const

const unlockNames = {
  mine: "Only me and people I share with",
  servers: "Nessa’s servers too",
} as const

function General({ onDelete, ...live }: LiveProps & { onDelete: () => void }) {
  const { sharing, page } = live
  const busy = isBusy(sharing)
  const { serversCanRead } = pageAsPressed(page, openChange(sharing.change))
  return (
    <>
      <LinkRow url={page.url} mayOpen={page.state === "live"} />
      {page.state === "live" ? null : (
        <p className="publish-note">{offlineWords[page.state]}</p>
      )}
      <div className="publish-rows">
        {page.kind === "app" ? (
          <AppRules {...live} />
        ) : (
          <AccessRow
            kind="doc"
            access={page.access}
            fixed={accessFixed(page)}
            disabled={busy}
            onAccess={live.onAccess}
          />
        )}
        {page.access === "private" ? (
          <SettingRow
            name="Who can unlock it"
            note="Agents in Nessa’s cloud can read it only if its servers can."
            wide
          >
            <Choose
              value={serversCanRead ? "servers" : "mine"}
              names={unlockNames}
              label="Who can unlock it"
              disabled={busy}
              onPick={(next) =>
                sharing.send({
                  kind: "let_servers_read",
                  pageId: page.pageId,
                  on: next === "servers",
                  understood: true,
                })
              }
            />
          </SettingRow>
        ) : null}
        {page.badge ? (
          <SettingRow name="Made with Nessa badge">
            <span className="publish-quiet">Free plan only</span>
          </SettingRow>
        ) : null}
      </div>
      <SharingNote sharing={sharing} />
      <div className="publish-row publish-delete-row">
        <span className="publish-row-name">Delete this page</span>
        <Button variant="destructive" size="28" disabled={busy} onClick={onDelete}>
          Delete…
        </Button>
      </div>
    </>
  )
}

function Versions({
  source,
  sharing,
  page,
}: Pick<LiveProps, "source" | "sharing" | "page">) {
  const { pageId } = page
  const now = useNow(60_000)
  const { read } = useHeld<{
    readonly releases: readonly PageRelease[]
    readonly over: number
    readonly isLive: boolean
  }>(`releases:${pageId}`, {
    read: async () => {
      const { change: over, state } = await source.page(pageId)
      const releases = await everyRow(async (after) => {
        const { releases: rows, next } = await source.releases(pageId, after)
        return { rows, next }
      })
      return { releases, over, isLive: state === "live" }
    },
    follow: (changed) => source.follow(changed),
  })
  return (
    <ReadShown read={read}>
      {({ releases, over, isLive }) => (
        <>
          <ul className="publish-rows">
            {releases.map(({ releaseId, version, what, by, at, live }) => (
              <li key={releaseId} className="publish-row">
                <span className="publish-row-text">
                  <span className="publish-row-name">{what ?? "Published"}</span>
                  <small>
                    {version === undefined ? "" : `Version ${version} · `}
                    {by} · {ago(at, now)}
                  </small>
                </span>
                {live && isLive ? (
                  <span className="publish-live">Live</span>
                ) : (
                  <Button
                    variant="tinted"
                    size="28"
                    disabled={isBusy(sharing)}
                    onClick={() =>
                      sharing.send({ kind: "make_live", pageId, releaseId, over })
                    }
                  >
                    {live ? "Publish again" : "Go back to this"}
                  </Button>
                )}
              </li>
            ))}
          </ul>
          <SharingNote
            sharing={sharing}
            staleShown={read.kind === "read" && read.stale !== undefined}
          />
        </>
      )}
    </ReadShown>
  )
}
