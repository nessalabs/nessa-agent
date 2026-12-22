import { useCallback, useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import { useNow } from "../../../clock"
import { refusalOf, useCloudSources, useHeld } from "../../cloud"
import { DesktopIcon } from "../../ui/icons"
import { ago } from "../../workspace/model/decisions"
import type { PublishSource } from "../application/ports"
import type { PageAccess, PageRelease, PublishedPage } from "../model/page"
import type { PageChange } from "../model/page-change"
import { openChange, pageAsPressed } from "../model/share"
import { AccessRow, SettingRow } from "./access-rows"
import { ChangeNote, isBusy } from "./change-note"
import { DeletePage } from "./delete-page"
import { LinkRow } from "./link-row"
import { AppRules, type LiveProps } from "./live-page"
import { GoPrivate, GoPublic } from "./mode-ask"
import { AppPeople, PeopleList } from "./page-people"
import { PageVisits } from "./page-visits"
import { Pick } from "./pick"
import { ReadShown } from "./read-shown"
import { everyRow, useSharing } from "./use-sharing"
import "../../library/ui/library.css"
import "./publish.css"

const tabNames = {
  general: "General",
  people: "People",
  visits: "Visits",
  versions: "Versions",
} as const
type Tab = keyof typeof tabNames

export function PageSettings({ pageId, onBack }: { pageId: string; onBack: () => void }) {
  const { publish } = useCloudSources()
  return publish ? (
    <Settings key={pageId} source={publish} pageId={pageId} onBack={onBack} />
  ) : null
}

function Settings({
  source,
  pageId,
  onBack,
}: {
  source: PublishSource
  pageId: string
  onBack: () => void
}) {
  const sharing = useSharing(source, { pageId })
  const [tab, setTab] = useState<Tab>("general")
  const [asked, setAsked] = useState<PageAccess | null>(null)
  const answered = useCallback(() => setAsked(null), [])
  const { read } = sharing
  const value = read.kind === "read" ? read.value : undefined
  const page = value?.standing.kind === "page" ? value.standing.page : undefined
  const people = value?.people ?? []
  const gone = read.kind === "failed" && refusalOf(read.error).kind === "gone"
  const tabs = (Object.keys(tabNames) as Tab[]).filter(
    (each) => each !== "visits" || page?.access !== "private",
  )
  const shownTab = tabs.includes(tab) ? tab : "general"
  const live: LiveProps | undefined = page && {
    source,
    sharing,
    page,
    people,
    onAccess: setAsked,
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
            onValueChange={(next) =>
              setTab(tabs.find((each) => each === next) ?? "general")
            }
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
            {shownTab === "general" ? <General {...live} onDeleted={onBack} /> : null}
            {shownTab === "people" ? (
              live.page.kind === "app" ? (
                <AppPeople {...live} />
              ) : (
                <PeopleList {...live} />
              )
            ) : null}
            {shownTab === "visits" ? (
              <PageVisits source={source} pageId={pageId} />
            ) : null}
            {shownTab === "versions" ? (
              <Versions source={source} page={live.page} />
            ) : null}
          </div>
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
    </div>
  )
}

const unlockNames = {
  mine: "Only me and people I share with",
  servers: "Nessa’s servers too",
} as const

function General({ onDeleted, ...live }: LiveProps & { onDeleted: () => void }) {
  const { source, sharing, page } = live
  const [deleting, setDeleting] = useState(false)
  const busy = isBusy(sharing)
  const { serversCanRead } = pageAsPressed(page, openChange(sharing.change))
  return (
    <>
      <LinkRow url={page.url} mayOpen={page.state === "live"} />
      {page.state === "live" ? null : (
        <p className="publish-note">
          {page.state === "stopped"
            ? "Nessa stopped this page, so nobody can open it."
            : "This page is taken down, so nobody can open it."}
        </p>
      )}
      <div className="publish-rows">
        {page.kind === "app" ? (
          <AppRules {...live} />
        ) : (
          <AccessRow
            kind="doc"
            access={page.access}
            disabled={busy}
            onAccess={live.onAccess}
          />
        )}
        {page.access === "private" ? (
          <SettingRow name="Who can unlock it" wide>
            <Pick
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
      <ChangeNote
        change={sharing.change}
        onRetry={sharing.retry}
        onAside={sharing.dismiss}
      />
      <div className="publish-row publish-delete-row">
        <span className="publish-row-name">Delete this page</span>
        <Button
          variant="danger"
          size="28"
          className="publish-delete"
          onClick={() => setDeleting(true)}
        >
          Delete…
        </Button>
      </div>
      {deleting ? (
        <DeletePage
          source={source}
          pageId={page.pageId}
          onClose={() => setDeleting(false)}
          onDeleted={onDeleted}
        />
      ) : null}
    </>
  )
}

function Versions({ source, page }: { source: PublishSource; page: PublishedPage }) {
  const { pageId } = page
  const now = useNow(60_000)
  const held = useHeld<
    { readonly releases: readonly PageRelease[]; readonly over: number },
    PageChange
  >(`releases:${pageId}`, {
    read: async () => {
      const { change: over } = await source.page(pageId)
      const releases = await everyRow(async (after) => {
        const { releases: rows, next } = await source.releases(pageId, after)
        return { rows, ...(next === undefined ? {} : { next }) }
      })
      return { releases, over }
    },
    change: (requestId, change) => source.change(requestId, change),
    follow: (changed) => source.follow(changed),
  })
  return (
    <ReadShown read={held.read}>
      {({ releases, over }) => (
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
                {live && page.state === "live" ? (
                  <span className="publish-live">Live</span>
                ) : (
                  <Button
                    variant="tinted"
                    size="28"
                    disabled={isBusy(held)}
                    onClick={() =>
                      held.send({ kind: "make_live", pageId, releaseId, over })
                    }
                  >
                    {live ? "Publish again" : "Go back to this"}
                  </Button>
                )}
              </li>
            ))}
          </ul>
          <ChangeNote change={held.change} onRetry={held.retry} onAside={held.dismiss} />
        </>
      )}
    </ReadShown>
  )
}
