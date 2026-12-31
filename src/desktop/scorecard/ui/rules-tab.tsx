import { useId, useState } from "react"
import { DesktopIcon, type DesktopIconRole } from "../../ui/icons"
import { tooltip } from "../../ui/tooltip"
import { wholeLabel as count } from "../../model/counts"
import type { ChatSpot, RuleState, ScorecardRule } from "../model/scorecard"
import { ruleWords } from "../model/words"

const ruleIcons: Readonly<Record<RuleState, DesktopIconRole>> = {
  corrected: "steer",
  followed: "passed",
  not_used: "notUsed",
  told: "steps",
}

export function RulesTab({
  rules,
  projectName,
  onOpenRules,
  onShowInChat,
}: {
  rules: readonly ScorecardRule[]
  projectName: string
  onOpenRules: () => void
  onShowInChat: (spot: ChatSpot) => void
}) {
  const [open, setOpen] = useState<string>()
  return (
    <>
      {rules.length === 0 ? (
        <p className="scorecard-note" role="status">
          This chat was told no rules.
        </p>
      ) : (
        <ul className="scorecard-list" aria-label="Rules">
          {rules.map((rule) => (
            <RuleRow
              key={rule.id}
              rule={rule}
              isOpen={open === rule.id}
              onOpen={(isOpen) => setOpen(isOpen ? rule.id : undefined)}
              onShowInChat={onShowInChat}
            />
          ))}
        </ul>
      )}
      <button
        type="button"
        className="scorecard-line scorecard-all-rules"
        onClick={onOpenRules}
      >
        <span className="scorecard-cut">All rules for {projectName}</span>
        <DesktopIcon name="chevronRight" size={14} aria-hidden="true" />
      </button>
    </>
  )
}

function RuleRow({
  rule: { text, state, uses },
  isOpen,
  onOpen,
  onShowInChat,
}: {
  rule: ScorecardRule
  isOpen: boolean
  onOpen: (isOpen: boolean) => void
  onShowInChat: (spot: ChatSpot) => void
}) {
  const places = useId()
  const parts = (
    <>
      <span
        className="scorecard-mark"
        role="img"
        aria-label={ruleWords[state]}
        {...tooltip(ruleWords[state])}
      >
        <DesktopIcon name={ruleIcons[state]} size={16} aria-hidden="true" />
      </span>
      <span className="scorecard-cut" title={text}>
        {text}
      </span>
    </>
  )
  if (uses.length === 0)
    return (
      <li data-rule={state}>
        <div className="scorecard-line">{parts}</div>
      </li>
    )
  return (
    <li data-rule={state}>
      <button
        type="button"
        className="scorecard-line"
        aria-expanded={isOpen}
        aria-controls={isOpen ? places : undefined}
        onClick={() => onOpen(!isOpen)}
      >
        {parts}
        <DesktopIcon name="chevronRight" size={14} aria-hidden="true" />
      </button>
      {isOpen ? (
        <ul id={places} className="scorecard-list scorecard-inner" aria-label={text}>
          {uses.map(({ id, turn, note, spot }) => (
            <li key={id}>
              <button
                type="button"
                className="scorecard-use"
                onClick={() => onShowInChat(spot)}
              >
                <span>Turn {count(turn)}</span>
                <span>{note}</span>
              </button>
            </li>
          ))}
        </ul>
      ) : null}
    </li>
  )
}
