import type { ReactNode } from "react"
import { Button } from "@nessa-ui/react/button"
import { DiffCounts } from "@nessa-ui/react/diff-file"
import { ProportionBar } from "@nessa-ui/react/proportion-bar"
import { wholeLabel as count } from "../../model/counts"
import { durationWords as span } from "../../model/duration"
import { dollars } from "../../usage/model/cost"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { tooltip } from "../../ui/tooltip"
import type {
  ScorecardOverview,
  ScorecardTab,
  TestsStand,
  TimeSpent,
} from "../model/scorecard"
import {
  correctedWords,
  standingWords,
  testsWords,
  timeWords,
  waitWords,
} from "../model/words"

function Line({
  icon,
  name,
  children,
  onOpen,
}: {
  icon: DesktopIconRole
  name: string
  children: ReactNode
  onOpen?: () => void
}) {
  const parts = (
    <>
      <DesktopIcon name={icon} size={16} aria-hidden="true" />
      <span>{name}</span>
      <span className="scorecard-value">{children}</span>
      {onOpen ? (
        <DesktopIcon name="chevronRight" size={14} aria-hidden="true" />
      ) : (
        <span aria-hidden="true" />
      )}
    </>
  )
  return (
    <li>
      {onOpen ? (
        <button type="button" className="scorecard-line" onClick={onOpen}>
          {parts}
        </button>
      ) : (
        <div className="scorecard-line">{parts}</div>
      )}
    </li>
  )
}

function TimeBar({ time }: { time: TimeSpent }) {
  const worked = Math.max(0, time.totalMs - time.waitedOnYouMs)
  const words = [
    `Agent worked ${span(worked)}`,
    ...(time.waitedOnYouMs > 0 ? [waitWords(time)] : []),
  ].join(". ")
  return (
    <div className="scorecard-bar" {...tooltip(words)}>
      <ProportionBar
        size="sm"
        aria-label="Where the time went"
        summary={words}
        formatValue={span}
        segments={[
          { id: "agent", label: "Agent worked", value: worked, tone: "series-1" },
          {
            id: "you",
            label: "Waited for you",
            value: time.waitedOnYouMs,
            tone: "series-2",
          },
        ]}
      />
    </div>
  )
}

const testIcons: Readonly<Record<TestsStand["state"], DesktopIconRole>> = {
  passed: "passed",
  failing: "failed",
  not_run: "notUsed",
}

export function OverviewTab({
  overview,
  onTab,
  onFindCalls,
  onOpenChanges,
  onBackToChat,
}: {
  overview: ScorecardOverview
  onTab: (tab: ScorecardTab) => void
  onFindCalls: (command: string) => void
  onOpenChanges: () => void
  onBackToChat: () => void
}) {
  const { standing, tests, changes, rules, steers, toolCalls, costMicros, time } =
    overview
  const words = standingWords(standing)
  return (
    <>
      <header className="scorecard-standing">
        <div>
          <h3>{words.title}</h3>
          {words.line ? <p>{words.line}</p> : null}
        </div>
        {words.act ? (
          <Button type="button" size="sm" onClick={onBackToChat}>
            {words.act}
          </Button>
        ) : null}
      </header>
      <ul className="scorecard-list" aria-label="Overview">
        {tests ? (
          <Line
            icon={testIcons[tests.state]}
            name="Tests"
            {...(tests.state === "not_run"
              ? {}
              : { onOpen: () => onFindCalls(tests.command) })}
          >
            <span
              className="scorecard-tests"
              data-bad={tests.state === "failing" || undefined}
            >
              {tests.state === "not_run" ? null : (
                <span className="scorecard-cut" title={tests.command}>
                  {tests.command}
                </span>
              )}{" "}
              <span>{testsWords[tests.state]}</span>
            </span>
          </Line>
        ) : null}
        {changes ? (
          <Line icon="branch" name="Changes" onOpen={onOpenChanges}>
            <DiffCounts {...changes} />
          </Line>
        ) : null}
        {rules ? (
          <Line icon="steps" name="Rules" onOpen={() => onTab("rules")}>
            {correctedWords(rules.corrected)}
          </Line>
        ) : null}
        {steers !== null ? (
          <Line icon="steer" name="Steers" onOpen={() => onTab("steers")}>
            {count(steers)}
          </Line>
        ) : null}
        {toolCalls !== null ? (
          <Line icon="toolCalls" name="Tool calls" onOpen={() => onTab("tools")}>
            {count(toolCalls)}
          </Line>
        ) : null}
        {costMicros !== null ? (
          <Line icon="cost" name="Cost">
            {dollars(costMicros)}
          </Line>
        ) : null}
        {time ? (
          <Line icon="timer" name="Time">
            {timeWords(time)}
          </Line>
        ) : null}
      </ul>
      {time && time.totalMs > 0 ? <TimeBar time={time} /> : null}
    </>
  )
}
