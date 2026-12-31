import { useState } from "react"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { ChoiceMenu } from "../../ui/choice-menu"
import { DesktopIcon } from "../../ui/icons"
import { composing } from "../../../dom/composing"
import type { Column, Filter, Query, Test } from "../model/database"
import { filterWords, takesValue, testLabels } from "../model/database-words"

const tests = Object.entries(testLabels).map(([id, label]) => ({ id: id as Test, label }))

export function DatabaseFilters({
  columns,
  filters,
  settled,
  onChange,
}: {
  columns: readonly Column[]
  filters: readonly Filter[]
  settled: Query | undefined
  onChange: (change: (filters: readonly Filter[]) => readonly Filter[]) => void
}) {
  const [draft, setDraft] = useState<Filter>()
  const [sent, setSent] = useState<Filter>()
  const [wasOpen, setWasOpen] = useState(false)
  const first = columns[0]
  const isIn = settled?.by === "table" && sent && settled.filters.includes(sent)
  const close = () => {
    setDraft(undefined)
    setSent(undefined)
    setWasOpen(true)
  }
  if (isIn) close()
  const add = () => {
    if (!draft) return
    const { value, ...rest } = draft
    const next = takesValue(rest.test) ? { ...rest, value: value ?? "" } : rest
    setSent(next)
    onChange((all) => [...all, next])
  }
  return (
    <div className="database-filters">
      {filters.map((filter, at) => (
        <span key={`${at} ${filterWords(filter)}`} className="database-filter">
          <span title={filterWords(filter)}>{filterWords(filter)}</span>
          <button
            type="button"
            aria-label={`Remove ${filterWords(filter)}`}
            onClick={() => onChange((all) => all.filter((one) => one !== filter))}
          >
            <DesktopIcon name="close" />
          </button>
        </span>
      ))}
      {draft ? (
        <form
          className="database-filter-form"
          aria-label="New filter"
          data-escape-cancels=""
          onSubmit={(event) => {
            event.preventDefault()
            add()
          }}
          onKeyDown={(event) => {
            const isInside = event.currentTarget.contains(event.target as Node)
            if (event.key === "Escape" && isInside && !composing(event)) close()
          }}
        >
          <ChoiceMenu
            label="Column"
            value={draft.column}
            options={columns.map(({ name }) => ({ id: name, label: name }))}
            onChange={(column) => setDraft({ ...draft, column })}
          />
          <ChoiceMenu
            label="Test"
            value={draft.test}
            options={tests}
            onChange={(test) => setDraft({ ...draft, test })}
          />
          {takesValue(draft.test) ? (
            <Input
              aria-label="Value"
              placeholder="Value"
              autoFocus
              spellCheck={false}
              value={draft.value ?? ""}
              onChange={(event) => setDraft({ ...draft, value: event.target.value })}
            />
          ) : null}
          <span className="database-filter-acts">
            <Button type="button" variant="ghost" size="30" onClick={close}>
              Cancel
            </Button>
            <Button type="submit" size="30">
              Filter
            </Button>
          </span>
        </form>
      ) : first ? (
        <Button
          type="button"
          variant="ghost"
          size="28"
          className="database-add-filter"
          autoFocus={wasOpen}
          onClick={() => setDraft({ column: first.name, test: "contains" })}
        >
          <DesktopIcon name="add" />
          Filter
        </Button>
      ) : null}
    </div>
  )
}
