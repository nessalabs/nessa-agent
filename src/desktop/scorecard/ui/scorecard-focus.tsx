import { useCallback, useState } from "react"
import { FocusView } from "@nessa-ui/react/focus-view"
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@nessa-ui/react/tabs"
import {
  everyTool,
  type ChatSpot,
  type ScorecardTab,
  type ToolAsk,
} from "../model/scorecard"
import { OverviewTab } from "./overview-tab"
import { ReadPage } from "./read-page"
import { RulesTab } from "./rules-tab"
import { SteersTab, type SteersProps } from "./steers-tab"
import { ToolsTab } from "./tools-tab"
import { useLatest } from "./use-latest"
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
}

export function ScorecardFocus({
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
  ...steers
}: ScorecardFocusProps) {
  const { source, sessionId } = steers
  const [tab, setTab] = useState(openOn)
  const [ask, setAsk] = useState<ToolAsk>(everyTool)
  const goTo = (next: ScorecardTab, find = "") => {
    setAsk({ ...everyTool, find })
    setTab(next)
  }
  return (
    <Tabs
      value={tab}
      onValueChange={(value) => {
        const next = tabs.find((each) => each === value)
        if (next) goTo(next)
      }}
    >
      <FocusView
        container={container}
        open
        onOpenChange={(next) => {
          if (!next) onClose()
        }}
        onEscapeKeyDown={(event) => {
          const target = event.target
          if (
            target instanceof Element &&
            target.closest("[data-escape-cancels], [data-clearable]")
          )
            event.preventDefault()
        }}
        title="Scorecard"
        description={chatTitle}
        className="scorecard-view"
        toolbar={
          <>
            <TabsList variant="pill" aria-label="Scorecard" className="scorecard-tabs">
              {tabs.map((each) => (
                <TabsTrigger key={each} value={each}>
                  {tabNames[each]}
                </TabsTrigger>
              ))}
            </TabsList>
            <span className="scorecard-chat scorecard-cut">{chatTitle}</span>
          </>
        }
      >
        <TabsContent value="overview" className="scorecard-page">
          <Overview
            {...{ source, sessionId, at, onOpenChanges, onBackToChat }}
            onTab={goTo}
            onFindCalls={(command) => goTo("tools", command)}
          />
        </TabsContent>
        <TabsContent value="tools" className="scorecard-page">
          <ToolsTab {...{ source, sessionId, ask, onShowInChat }} onAsk={setAsk} />
        </TabsContent>
        <TabsContent value="rules" className="scorecard-page">
          <Rules {...{ source, sessionId, projectName, onOpenRules, onShowInChat }} />
        </TabsContent>
        <TabsContent value="steers" className="scorecard-steers">
          <SteersTab {...steers} projectName={projectName} />
        </TabsContent>
      </FocusView>
    </Tabs>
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
