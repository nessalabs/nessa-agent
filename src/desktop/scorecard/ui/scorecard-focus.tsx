import { useCallback, useState } from "react"
import { FocusView } from "@nessa-ui/react/focus-view"
import {
  SegmentedControl,
  SegmentedControlOption,
} from "@nessa-ui/react/segmented-control"
import {
  chatSteers,
  everyTool,
  type ChatSpot,
  type ScorecardTab,
  type SteerAsk,
  type ToolAsk,
} from "../model/scorecard"
import { placeNames } from "../model/words"
import { OverviewTab } from "./overview-tab"
import { ReadPage } from "./read-page"
import { RulesTab } from "./rules-tab"
import { SteersTab, type SteersProps } from "./steers-tab"
import { ToolsTab } from "./tools-tab"
import { useLatest } from "./use-latest"
import { useSteerDraft } from "./use-steer-draft"
import "./scorecard.css"

const tabNames: Readonly<Record<ScorecardTab, string>> = {
  overview: "Overview",
  tools: "Tool calls",
  rules: "Rules",
  steers: "Steers",
}
const tabs = Object.keys(tabNames) as readonly ScorecardTab[]

export interface ScorecardFocusProps extends SteersProps {
  readonly chatTitle: string
  readonly projectName: string
  readonly at: string | undefined
  readonly container: HTMLElement | null
  readonly openOn?: ScorecardTab
  readonly onClose: () => void
  readonly onBackToChat: () => void
  readonly onShowInChat: (spot: ChatSpot) => void
  readonly onOpenChanges: () => void
  readonly onOpenRules: () => void
  readonly onOpenChat: (sessionId: string) => void
}

export function ScorecardFocus(props: ScorecardFocusProps) {
  return <ScorecardOf key={props.sessionId} {...props} />
}

function ScorecardOf({
  chatTitle,
  projectName,
  at,
  container,
  openOn = "overview",
  onClose,
  onBackToChat,
  onShowInChat,
  onOpenChanges,
  onOpenRules,
  onOpenChat,
  ...steers
}: ScorecardFocusProps) {
  const { source, sessionId } = steers
  const [tab, setTab] = useState(openOn)
  const [hasSteers, setHasSteers] = useState(openOn === "steers")
  const [ask, setAsk] = useState<ToolAsk>(everyTool)
  const [steerAsk, setSteerAsk] = useState<SteerAsk>(chatSteers)
  const draft = useSteerDraft(source, sessionId, onOpenChat)
  const { state } = draft.sender
  const about =
    tab === "steers" ? placeNames(projectName, chatTitle)[steerAsk.place] : chatTitle
  const goTo = (next: ScorecardTab, find = "") => {
    setAsk({ ...everyTool, find })
    setTab(next)
    if (next === "steers") setHasSteers(true)
  }
  return (
    <FocusView
      container={container}
      open
      onOpenChange={(next) => {
        if (!next) onClose()
      }}
      onEscapeKeyDown={(event) => {
        const { target } = event
        if (target instanceof Element && target.closest("[data-clearable]"))
          event.preventDefault()
        else if (state === "sending" || (tab === "steers" && state === "writing")) {
          event.preventDefault()
          draft.sender.cancel()
        }
      }}
      title="Scorecard"
      description={chatTitle}
      className="scorecard-view"
      toolbar={
        <>
          <SegmentedControl
            aria-label="Scorecard"
            variant="glass"
            className="scorecard-tabs"
            value={tab}
            onValueChange={(value) => {
              const next = tabs.find((each) => each === value)
              if (next) goTo(next)
            }}
          >
            {tabs.map((each) => (
              <SegmentedControlOption key={each} value={each}>
                {tabNames[each]}
              </SegmentedControlOption>
            ))}
          </SegmentedControl>
          <span className="scorecard-chat scorecard-cut">{about}</span>
        </>
      }
    >
      {hasSteers ? (
        <div className="scorecard-steers" hidden={tab !== "steers"}>
          <SteersTab
            {...steers}
            projectName={projectName}
            ask={steerAsk}
            onAsk={setSteerAsk}
            draft={draft}
          />
        </div>
      ) : null}
      {tab === "steers" ? null : (
        <div key={tab} className="scorecard-page">
          {tab === "overview" ? (
            <Overview
              {...{ source, sessionId, at, onOpenChanges, onBackToChat }}
              onTab={goTo}
              onFindCalls={(command) => goTo("tools", command)}
            />
          ) : tab === "tools" ? (
            <ToolsTab {...{ source, sessionId, ask, onShowInChat }} onAsk={setAsk} />
          ) : (
            <Rules {...{ source, sessionId, projectName, onOpenRules, onShowInChat }} />
          )}
        </div>
      )}
    </FocusView>
  )
}

function Overview({
  source,
  sessionId,
  at,
  ...does
}: Pick<ScorecardFocusProps, "source" | "sessionId" | "at"> &
  Omit<Parameters<typeof OverviewTab>[0], "overview">) {
  const read = useLatest(
    sessionId,
    useCallback(() => source.overview(sessionId), [source, sessionId]),
    at,
  )
  return (
    <ReadPage read={read}>
      {(overview) => <OverviewTab overview={overview} {...does} />}
    </ReadPage>
  )
}

function Rules({
  source,
  sessionId,
  ...does
}: Pick<ScorecardFocusProps, "source" | "sessionId"> &
  Omit<Parameters<typeof RulesTab>[0], "rules">) {
  const read = useLatest(
    sessionId,
    useCallback(() => source.rules(sessionId), [source, sessionId]),
  )
  return (
    <ReadPage read={read}>{(rules) => <RulesTab rules={rules} {...does} />}</ReadPage>
  )
}
