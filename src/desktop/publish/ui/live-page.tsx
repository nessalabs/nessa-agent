import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import type { PublishSource } from "../application/ports"
import type { PageAccess, PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import { openChange, pageAsPressed } from "../model/share"
import { AccessRow, SwitchRow } from "./access-rows"
import { ChangeNote, isBusy } from "./change-note"
import { LinkRow } from "./link-row"
import { AppPeople, PeopleList } from "./page-people"
import { ShareFrame } from "./share-frame"
import type { Sharing } from "./use-sharing"
import "./publish.css"

export interface LiveProps {
  readonly source: PublishSource
  readonly sharing: Sharing
  readonly page: PublishedPage
  readonly people: readonly PagePerson[]
  readonly onAccess: (access: PageAccess) => void
}

const tabNames = { link: "Link", people: "People" } as const
type Tab = keyof typeof tabNames

export function LiveApp({
  onClose,
  onSettings,
  ...live
}: LiveProps & { onClose: () => void; onSettings?: () => void }) {
  const { sharing, page } = live
  const [tab, setTab] = useState<Tab>("link")
  return (
    <ShareFrame title={page.name} onClose={onClose}>
      <Tabs
        value={tab}
        onValueChange={(next) => setTab(next === "people" ? "people" : "link")}
      >
        <TabsList aria-label={page.name} className="publish-tabs">
          {(Object.keys(tabNames) as Tab[]).map((each) => (
            <TabsTrigger key={each} value={each}>
              {tabNames[each]}
            </TabsTrigger>
          ))}
        </TabsList>
      </Tabs>
      <div className="publish-panel">
        {tab === "people" ? (
          <AppPeople {...live} />
        ) : (
          <>
            <LinkRow url={page.url} />
            <ReadyVersion sharing={sharing} page={page} />
            <div className="publish-rows">
              <AppRules {...live} />
            </div>
            <ChangeNote
              change={sharing.change}
              onRetry={sharing.retry}
              onAside={sharing.dismiss}
            />
            <div className="publish-foot">
              <span>
                {page.liveVersion === undefined
                  ? "Live."
                  : `Version ${page.liveVersion} is live.`}
              </span>
              <AllSettings onSettings={onSettings} />
            </div>
          </>
        )}
      </div>
    </ShareFrame>
  )
}

export function LiveDoc({
  onClose,
  onSettings,
  ...live
}: LiveProps & { onClose: () => void; onSettings?: () => void }) {
  const { sharing, page, people } = live
  return (
    <ShareFrame title={`Share ${page.name}`} onClose={onClose}>
      <AccessRow
        kind="doc"
        access={page.access}
        disabled={isBusy(sharing)}
        onAccess={live.onAccess}
      />
      <LinkRow url={page.url} />
      <ReadyVersion sharing={sharing} page={page} />
      <div className="publish-gap" />
      <PeopleList sharing={sharing} page={page} people={people} />
      <div className="publish-foot">
        <span>{unlockNote(page)}</span>
        <AllSettings onSettings={onSettings} />
      </div>
    </ShareFrame>
  )
}

export function unlockNote(page: PublishedPage): string {
  if (page.access === "public") return "People sign in to edit."
  return page.serversCanRead
    ? "Nessa’s servers can unlock this."
    : "End-to-end encrypted."
}

function AllSettings({ onSettings }: { onSettings: (() => void) | undefined }) {
  return onSettings ? (
    <button type="button" className="publish-text" onClick={onSettings}>
      All settings
    </button>
  ) : null
}

export function AppRules({
  sharing,
  page,
  onAccess,
}: Pick<LiveProps, "sharing" | "page" | "onAccess">) {
  const busy = isBusy(sharing)
  const { options, together } = pageAsPressed(page, openChange(sharing.change))
  const { pageId, change: over } = page
  return (
    <>
      <AccessRow
        kind="app"
        access={page.access}
        fixed={page.accessFixed !== undefined}
        disabled={busy}
        onAccess={onAccess}
      />
      <SwitchRow
        name="Use it together, live"
        on={together.on}
        disabled={busy}
        onChange={(on) =>
          sharing.send({
            kind: "set_together",
            pageId,
            on,
            overTogether: page.together.change,
          })
        }
      />
      <SwitchRow
        name="Let others make their own copy"
        on={options.copies}
        disabled={busy}
        onChange={(copies) =>
          sharing.send({
            kind: "set_options",
            pageId,
            options: { ...page.options, copies },
            over,
          })
        }
      />
    </>
  )
}

function ReadyVersion({ sharing, page }: Pick<LiveProps, "sharing" | "page">) {
  const { ready, pageId, change: over, liveVersion } = page
  if (!ready) return null
  const updating = openChange(sharing.change)?.kind === "update"
  return (
    <div className="publish-callout">
      <span>
        <strong>Version {ready.version} is ready</strong>
        {ready.what === undefined ? null : <small>{ready.what}</small>}
        <small>
          People still see{" "}
          {liveVersion === undefined ? "the one before" : `version ${liveVersion}`}.
        </small>
      </span>
      <Button
        variant="tinted"
        size="28"
        disabled={isBusy(sharing)}
        onClick={() =>
          sharing.send({ kind: "update", pageId, version: ready.version, over })
        }
      >
        {updating ? "Updating…" : "Update"}
      </Button>
    </div>
  )
}
