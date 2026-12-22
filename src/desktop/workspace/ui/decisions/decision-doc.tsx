import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { ReplyMarkdown } from "@nessa-ui/react/reply-markdown"
import { useNow } from "../../../../clock"
import { undoLabels } from "../../../../conversation"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import { ago } from "../../model/decisions"
import {
  optionFacts,
  suggested,
  type WaitingDecision,
} from "../../model/waiting-decisions"
import type { OwnerAskChoice } from "../../model/workspace-index"
import { optionLetter } from "./decision-pill"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectChannel } from "../../adapters/store/selectors"
import { ruleState } from "../../model/decision-insights"
import { useInsightsSource, useProjectRules } from "./decision-ports"

const effortWords = {
  small: "Small",
  medium: "Medium",
  large: "Large",
}

export function optionId(askId: string, index: number): string {
  return `decision-${askId}-option-${index}`
}

export function DecisionDoc({
  decision,
  picked,
  fromCall,
  onNotTrue,
  onOpenChat,
}: {
  decision: WaitingDecision
  picked: readonly number[]
  fromCall: number | undefined
  onNotTrue?: (assumption: string) => void
  onOpenChat?: () => void
}) {
  const { ask, page } = decision
  const recommended = suggested(ask)
  const order = ask.choices
    .map((choice, at) => ({ choice, at }))
    .sort((a, b) => Number(b.at === ask.recommended) - Number(a.at === ask.recommended))
  const others = recommended ? order.slice(1) : order
  const facts = optionFacts(ask)
  const compared = facts.includes("effort") || facts.includes("undo")
  const now = useNow(30_000)
  const sections = [
    ...(ask.background ? [{ id: "context", label: "Context" }] : []),
    ...(recommended ? [{ id: "recommended", label: "Recommended" }] : []),
    ...(others.length
      ? [{ id: "options", label: recommended ? "Alternatives" : "Options" }]
      : []),
    ...(compared ? [{ id: "compare", label: "Side by side" }] : []),
  ]
  const sectionId = (id: string) => `${ask.askId}-${id}`

  return (
    <article className="decision-doc" data-decisions-brief={ask.askId}>
      {page && page.of > 1 ? (
        <p className="decisions-view-part">
          {page.at + 1} of {page.of}
          {page.field.header ? ` · ${page.field.header}` : ""}
        </p>
      ) : null}
      <p className="decision-doc-meta">
        <span>
          {decision.title} · {ago(decision.askedAtMs, now)}
        </span>
        {ask.kind === "rule" ? (
          <span className="decision-doc-kind" data-decisions-kind="rule">
            Rule question
          </span>
        ) : null}
        {onOpenChat ? (
          <Button
            variant="plain"
            size="24"
            className="decision-doc-jump"
            data-decisions-open-chat=""
            onClick={onOpenChat}
          >
            Open chat
          </Button>
        ) : null}
      </p>
      <h3 className="decisions-view-question" data-decisions-question="">
        {ask.question}
      </h3>
      {ask.summary ? <p className="decision-doc-lede">{ask.summary}</p> : null}
      {ask.whyYou || ask.stakes ? (
        <p
          className="decision-doc-lede"
          data-decisions-why-you=""
          data-decisions-stakes={ask.stakes}
        >
          {ask.stakes
            ? `${ask.stakes === "high" ? "High" : ask.stakes === "medium" ? "Medium" : "Low"} stakes`
            : null}
          {ask.stakes && ask.whyYou ? " · " : null}
          {ask.whyYou ?? null}
        </p>
      ) : null}
      {recommended ? (
        <div className="decision-doc-recommendation" data-decisions-reason="">
          <b>Recommendation</b>
          <p>
            <strong>{recommended.label}</strong>
            {ask.reason ? `. ${ask.reason}` : null}
          </p>
          <Assumptions decision={decision} onNotTrue={onNotTrue} />
        </div>
      ) : (
        <Assumptions decision={decision} onNotTrue={onNotTrue} />
      )}
      {sections.length > 1 ? (
        <nav className="decision-doc-nav" aria-label="Sections">
          {sections.map((each) => (
            <button
              key={each.id}
              type="button"
              onClick={() =>
                document
                  .getElementById(sectionId(each.id))
                  ?.scrollIntoView({ block: "start", behavior: "smooth" })
              }
            >
              {each.label}
            </button>
          ))}
        </nav>
      ) : null}
      {ask.background ? (
        <section
          id={sectionId("context")}
          className="decision-doc-section"
          data-decisions-description=""
        >
          <h4>Context</h4>
          <div className="decision-doc-prose">
            <ReplyMarkdown>{ask.background}</ReplyMarkdown>
          </div>
        </section>
      ) : null}
      {recommended ? (
        <section
          id={sectionId("recommended")}
          className="decision-doc-section decision-doc-section-recommended"
        >
          <h4>Recommended</h4>
          <Option
            askId={ask.askId}
            choice={recommended}
            at={ask.recommended}
            recommended
            picked={picked.includes(ask.recommended)}
            fromCall={fromCall === ask.recommended}
          />
        </section>
      ) : null}
      {others.length ? (
        <section id={sectionId("options")} className="decision-doc-section">
          <h4>{recommended ? "Alternatives" : "Options"}</h4>
          {others.map(({ choice, at }) => (
            <Option
              key={`${at}-${choice.label}`}
              askId={ask.askId}
              choice={choice}
              at={at}
              recommended={false}
              picked={picked.includes(at)}
              fromCall={fromCall === at}
            />
          ))}
        </section>
      ) : null}
      {compared ? <SideBySide id={sectionId("compare")} decision={decision} /> : null}
      {ask.steps?.length ? (
        <details className="decisions-view-block">
          <summary>
            <DesktopIcon name="chevronRight" />
            What {decision.agent} did
            <span className="decisions-view-block-count">{ask.steps.length}</span>
          </summary>
          <ol className="decisions-view-steps">
            {ask.steps.map((step, at) => (
              <li key={at}>{step}</li>
            ))}
          </ol>
        </details>
      ) : null}
    </article>
  )
}

function Option({
  askId,
  choice,
  at,
  recommended,
  picked,
  fromCall,
}: {
  askId: string
  choice: OwnerAskChoice
  at: number
  recommended: boolean
  picked: boolean
  fromCall: boolean
}) {
  const gains = choice.pros ?? []
  const costs = choice.cons ?? []
  const notes = [
    ...(choice.effort ? [`${effortWords[choice.effort]} effort`] : []),
    ...(choice.undo && choice.undo !== "easy" ? [undoLabels[choice.undo]] : []),
  ]
  return (
    <div
      id={optionId(askId, at)}
      className="decision-doc-option"
      data-picked={picked || undefined}
      data-decisions-option={choice.label}
    >
      <div className="decision-doc-option-head">
        <span className="decision-doc-key" aria-hidden="true">
          {optionLetter(at)}
        </span>
        <h5>{choice.label}</h5>
        {recommended ? (
          <span className="decision-doc-tag" data-decisions-suggested="">
            Recommended
          </span>
        ) : null}
        {fromCall ? (
          <span className="decision-doc-tag" data-decisions-from-call="">
            Picked on the call
          </span>
        ) : null}
      </div>
      <p className="decision-doc-then">{choice.consequence}</p>
      {choice.detail ? (
        <div className="decision-doc-prose">
          <ReplyMarkdown>{choice.detail}</ReplyMarkdown>
        </div>
      ) : null}
      {gains.length || costs.length || notes.length ? (
        <div className="decision-doc-facts" data-decisions-facts="">
          {gains.length ? (
            <div>
              <b>Gains</b>
              <ul>
                {gains.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {costs.length ? (
            <div>
              <b>Costs</b>
              <ul>
                {costs.map((line) => (
                  <li key={line}>{line}</li>
                ))}
              </ul>
            </div>
          ) : null}
          {notes.length ? (
            <p className="decision-doc-notes">{notes.join(" · ")}</p>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}

function SideBySide({ id, decision }: { id: string; decision: WaitingDecision }) {
  const { ask } = decision
  const rows: readonly {
    readonly name: string
    readonly value: (choice: OwnerAskChoice) => string
  }[] = [
    { name: "What happens", value: (choice) => choice.consequence },
    {
      name: "Effort",
      value: (choice) => (choice.effort ? effortWords[choice.effort] : "Not said"),
    },
    {
      name: "Undo",
      value: (choice) => (choice.undo ? undoLabels[choice.undo] : "Not said"),
    },
  ]
  return (
    <section id={id} className="decision-doc-section" data-decisions-compare="">
      <h4>Side by side</h4>
      <div className="decision-doc-table">
        <table>
          <thead>
            <tr>
              <th scope="col">
                <span className="sr-only">Fact</span>
              </th>
              {ask.choices.map((choice, at) => (
                <th
                  key={`${at}-${choice.label}`}
                  scope="col"
                  data-recommended={at === ask.recommended || undefined}
                >
                  {optionLetter(at)} · {choice.label}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {rows.map((row) => (
              <tr key={row.name}>
                <th scope="row">{row.name}</th>
                {ask.choices.map((choice, at) => (
                  <td
                    key={`${at}-${choice.label}`}
                    data-recommended={at === ask.recommended || undefined}
                  >
                    {row.value(choice)}
                  </td>
                ))}
              </tr>
            ))}
          </tbody>
        </table>
      </div>
    </section>
  )
}

function Assumptions({
  decision,
  onNotTrue,
}: {
  decision: WaitingDecision
  onNotTrue: ((assumption: string) => void) | undefined
}) {
  const assumptions = decision.ask.assumptions ?? []
  const project = useWorkspaceSelector(
    (state) => selectChannel(state, decision.channelId)?.name ?? decision.channelId,
  )
  const insights = useInsightsSource()
  const ruleList = useProjectRules(
    insights && assumptions.length ? decision.channelId : undefined,
  )
  const rules = ruleList?.rules
  const truncated = ruleList?.truncated ?? false
  const [saving, setSaving] = useState<ReadonlySet<string>>(new Set())
  const [failed, setFailed] = useState<ReadonlySet<string>>(new Set())
  if (!assumptions.length) return null
  const rowKey = (at: number) => `${decision.ask.askId}:${at}`
  const mark = (set: ReadonlySet<string>, key: string, on: boolean) => {
    const next = new Set(set)
    if (on) next.add(key)
    else next.delete(key)
    return next
  }
  const makeRule = (text: string, assumption: number) => {
    if (!insights) return
    const key = rowKey(assumption)
    if (saving.has(key)) return
    setFailed((was) => mark(was, key, false))
    setSaving((was) => mark(was, key, true))
    void insights
      .changeRule(decision.channelId, {
        kind: "confirm",
        text,
        from: { askId: decision.ask.askId, assumption },
      })
      .then(
        (answer) => {
          setSaving((was) => mark(was, key, false))
          if (answer !== "done") setFailed((was) => mark(was, key, true))
        },
        () => {
          setSaving((was) => mark(was, key, false))
          setFailed((was) => mark(was, key, true))
        },
      )
  }
  return (
    <div className="decision-doc-assumptions" data-decisions-assumptions="">
      <b id={`${decision.ask.askId}-assumes`}>It assumes</b>
      <ul aria-labelledby={`${decision.ask.askId}-assumes`}>
        {assumptions.map((assumption, at) => {
          const now =
            assumption.basis === "guess" &&
            (rules?.some(
              (each) =>
                each.from?.askId === decision.ask.askId && each.from.assumption === at,
            ) ??
              false)
          const state =
            assumption.basis === "rule" && rules
              ? ruleState(rules, assumption.rule, truncated)
              : undefined
          const rule =
            assumption.basis === "rule"
              ? rules?.find((each) => each.id === assumption.rule.id)
              : undefined
          return (
            <li
              key={`${at}-${assumption.text}`}
              data-decisions-assumption={assumption.basis}
              data-rule-state={state}
            >
              <span>
                {assumption.text}
                <span
                  className="decision-doc-basis"
                  data-basis={now ? "made" : assumption.basis}
                >
                  {now
                    ? "Now a rule"
                    : assumption.basis === "guess"
                      ? "A guess: no rule covers this"
                      : assumption.basis === "fact"
                        ? "Found by the agent"
                        : state === "current" && rule
                          ? `From the #${project} rule “${rule.text}”`
                          : state === "changed" || state === "retired"
                            ? "Rule changed since this was asked"
                            : `From a #${project} rule`}
                </span>
                {failed.has(rowKey(at)) ? (
                  <span className="decision-doc-basis" role="status">
                    That did not save. Try again.
                  </span>
                ) : null}
              </span>
              <span className="decision-doc-assumption-actions">
                {assumption.basis === "guess" && insights && !now ? (
                  <DropdownMenu>
                    <DropdownMenuTrigger asChild>
                      <Button
                        variant="plain"
                        size="icon-sm"
                        className="decision-doc-assumption-more"
                        disabled={saving.has(rowKey(at))}
                        aria-label={`More for: ${assumption.text}`}
                        data-decisions-assumption-menu=""
                      >
                        <DesktopIcon name="moreHorizontal" size={15} />
                      </Button>
                    </DropdownMenuTrigger>
                    <DropdownMenuContent align="end">
                      <MenuItem
                        data-decisions-assumption-rule=""
                        onSelect={() => makeRule(assumption.text, at)}
                      >
                        <span>Make it a rule</span>
                      </MenuItem>
                      {onNotTrue ? (
                        <MenuItem
                          data-decisions-not-true=""
                          onSelect={() => onNotTrue(assumption.text)}
                        >
                          <span>Not true</span>
                        </MenuItem>
                      ) : null}
                    </DropdownMenuContent>
                  </DropdownMenu>
                ) : onNotTrue ? (
                  <Button
                    variant="plain"
                    size="28"
                    className="decision-doc-not-true"
                    aria-label={`Not true: ${assumption.text}`}
                    data-decisions-not-true=""
                    onClick={() => onNotTrue(assumption.text)}
                  >
                    Not true
                  </Button>
                ) : null}
              </span>
            </li>
          )
        })}
      </ul>
    </div>
  )
}
