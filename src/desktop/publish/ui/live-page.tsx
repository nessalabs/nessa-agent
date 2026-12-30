import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Tabs, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import type { PublishSource } from "../application/ports"
import { updateStep } from "../model/building"
import type { PageClash } from "../model/clash"
import type { PublishedPage } from "../model/page"
import type { PagePerson } from "../model/people"
import { accessFixed, openChange, pageAsPressed } from "../model/share"
import { AccessRow, SwitchRow } from "./access-rows"
import { SharingNote, isBusy } from "./change-note"
import type { Asked } from "./mode-ask"
import { PageLinkRow } from "./page-link"
import { AppPeople, PeopleList } from "./page-people"
import { ShareFrame } from "./share-frame"
import { dropRefusal, type Sharing } from "./use-sharing"
import "./publish.css"

export interface LiveProps {
  readonly source: PublishSource
  readonly sharing: Sharing
  readonly page: PublishedPage
  readonly people: readonly PagePerson[] | null
  readonly clash: PageClash | null
  readonly onAsk: (asked: Asked) => void
  readonly onMerge: () => void
}

const tabNames = { link: "Link", people: "People" } as const
type Tab = keyof typeof tabNames

export function LiveApp({
  onClose,
  onSettings,
  ...live
}: LiveProps & { onClose: () => void; onSettings?: () => void }) {
  const { sharing, page, clash } = live
  const [tab, setTab] = useState<Tab>("link")
  const email = useState("")
  return (
    <ShareFrame title={page.name} onClose={onClose}>
      <Tabs
        value={tab}
        onValueChange={(next) => {
          dropRefusal(sharing)
          setTab(next === "people" ? "people" : "link")
        }}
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
          <AppPeople {...live} email={email} />
        ) : (
          <>
            <PageLinkRow {...live} />
            <ReadyVersion {...live} />
            <div className="publish-rows">
              <AppRules {...live} />
            </div>
            <SharingNote sharing={sharing} />
            <div className="publish-foot">
              <span>
                {page.liveVersion !== undefined
                  ? `Version ${page.liveVersion} is live.`
                  : clash
                    ? `${clash.theirs.by}’s version is live.`
                    : "Live."}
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
  const email = useState("")
  return (
    <ShareFrame title={`Share ${page.name}`} onClose={onClose}>
      <AccessRow
        kind="doc"
        access={page.access}
        fixed={accessFixed(page)}
        disabled={isBusy(sharing)}
        onAccess={live.onAsk}
      />
      <PageLinkRow {...live} />
      <div className="publish-rows">
        <DocRules {...live} />
      </div>
      <ReadyVersion {...live} />
      <div className="publish-gap" />
      <PeopleList sharing={sharing} page={page} people={people} email={email} />
      <div className="publish-foot">
        <span>{shareNote(page)}</span>
        <AllSettings onSettings={onSettings} />
      </div>
    </ShareFrame>
  )
}

export function DocRules({ sharing, page }: Pick<LiveProps, "sharing" | "page">) {
  const { together } = pageAsPressed(page, openChange(sharing.change))
  const note = followNote(page)
  return (
    <SwitchRow
      name="Show changes as you make them"
      {...(note === undefined ? {} : { note })}
      on={together.on}
      disabled={isBusy(sharing)}
      onChange={(on) =>
        sharing.send({
          kind: "set_together",
          pageId: page.pageId,
          on,
          overTogether: page.together.change,
        })
      }
    />
  )
}

export function followNote({
  state,
  together,
}: Pick<PublishedPage, "state" | "together">): string | undefined {
  if (state !== "live") return undefined
  if (!together.on) return "Changes wait for Update. Only you can type on the page."
  switch (together.follows) {
    case "following":
      return "The page stays up to date by itself."
    case "waiting":
      return "Nessa is reconnecting. People see your changes once it’s back."
    case "stopped":
      return "Your changes aren’t reaching people right now."
    default:
      return undefined
  }
}

export function shareNote({ access }: PublishedPage): string {
  if (access === "public") return "People sign in to edit."
  if (access === "link") return "Only the link and people you add open it."
  return "Only people you add open it."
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
  onAsk,
}: Pick<LiveProps, "sharing" | "page" | "onAsk">) {
  const busy = isBusy(sharing)
  const { options, together } = pageAsPressed(page, openChange(sharing.change))
  const { pageId, change: over } = page
  return (
    <>
      <AccessRow
        kind="app"
        access={page.access}
        fixed={accessFixed(page)}
        disabled={busy}
        onAccess={onAsk}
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
      {page.access === "link" ? null : (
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
      )}
    </>
  )
}

function ReadyVersion({
  sharing,
  page,
  clash,
  onMerge,
}: Pick<LiveProps, "sharing" | "page" | "clash" | "onMerge">) {
  const { liveVersion } = page
  const step = updateStep({ page, clash })
  if (step.kind === "none") return null
  if (step.kind === "merge")
    return (
      <div className="publish-callout">
        <span>
          <strong>Two versions need merging</strong>
          <small>
            {step.clash.theirs.by} published after your last look. Your version waits
            until both are one.
          </small>
        </span>
        <Button variant="tinted" size="28" onClick={onMerge}>
          Merge…
        </Button>
      </div>
    )
  const updating = openChange(sharing.change)?.kind === "update"
  return (
    <div className="publish-callout">
      <span>
        <strong>Version {step.version} is ready</strong>
        {step.what === undefined ? null : <small>{step.what}</small>}
        <small>
          People still see{" "}
          {liveVersion === undefined ? "the one before" : `version ${liveVersion}`}.
        </small>
      </span>
      <Button
        variant="tinted"
        size="28"
        disabled={isBusy(sharing)}
        onClick={() => sharing.send(step.publish)}
      >
        {updating ? "Updating…" : "Update"}
      </Button>
    </div>
  )
}
