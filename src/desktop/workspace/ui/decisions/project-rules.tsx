import { useRef, useState, type ReactNode } from "react"
import { Badge } from "@nessa-ui/react/badge"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { DesktopIcon } from "../../../ui/icons"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import type { ProjectRule, RuleAnswer, RuleChange } from "../../model/decision-insights"
import { useInsightsSource, useProjectRulesRead } from "./decision-ports"
import { nearest, useRemovalFocus } from "./removal-focus"
import { useSaving } from "./use-saving"

export const ruleSaveWords: Readonly<Record<Exclude<RuleAnswer, "done">, string>> = {
  stale:
    "That did not save: the rule changed meanwhile. The latest is shown; edit it again to change it.",
  refused:
    "That did not save. A rule has to be short, and a project holds a limited number of them.",
  unavailable: "That did not save. Try again.",
}

export function focusLater(selector: string) {
  window.requestAnimationFrame(() => {
    document.querySelector<HTMLElement>(selector)?.focus()
  })
}

export function EditRule({
  text,
  busy,
  onText,
  onSave,
  onCancel,
  children,
}: {
  text: string
  busy: boolean
  onText: (text: string) => void
  onSave: (text: string) => void
  onCancel: () => void
  children?: ReactNode
}) {
  return (
    <form
      className="decisions-overview-edit"
      onKeyDown={(event) => {
        if (event.key === "Escape") {
          event.preventDefault()
          event.stopPropagation()
          onCancel()
        }
      }}
      onSubmit={(event) => {
        event.preventDefault()
        if (text.trim()) onSave(text.trim())
      }}
    >
      <Input
        className="decisions-overview-input"
        aria-label="Rule"
        autoFocus
        value={text}
        disabled={busy}
        onChange={(event) => onText(event.target.value)}
      />
      {children}
      <Button type="submit" size="sm" disabled={busy || !text.trim()}>
        Save
      </Button>
      <Button type="button" variant="plain" size="sm" onClick={onCancel}>
        Cancel
      </Button>
    </form>
  )
}

export function ProjectRules({
  projectId,
  adding,
}: {
  projectId: string | null | undefined
  adding?: { readonly picker?: (busy: boolean) => ReactNode }
}) {
  const source = useInsightsSource()
  const saving = useSaving()
  const [savedIn, setSavedIn] = useState<string | null>()
  const [text, setText] = useState("")
  const [editing, setEditing] = useState<{
    readonly id: string
    readonly text: string
    readonly baseRev: number
  }>()
  const form = useRef<HTMLFormElement>(null)
  const { rules, truncated, failed, retry } = useProjectRulesRead(projectId)
  const focus = useRemovalFocus(
    rules?.map((rule) => rule.id) ?? [],
    (at) =>
      nearest("[data-decisions-rule-menu]", at) ??
      form.current?.querySelector<HTMLElement>("input"),
  )
  if (!source) return null
  const change = (next: RuleChange, after?: () => void, rule?: ProjectRule) => {
    if (projectId === undefined || saving.busy) return
    setSavedIn(projectId)
    saving.run(source.changeRule(rule?.allProjectsId ?? projectId, next), after, () =>
      setEditing(undefined),
    )
  }
  const failure = savedIn === projectId ? saving.failure : undefined
  const everywhere = (rule: ProjectRule) =>
    projectId !== null && rule.allProjectsId ? (
      <Badge
        variant="secondary"
        className="decisions-overview-tag"
        data-decisions-rule-everywhere=""
      >
        All projects
      </Badge>
    ) : null
  const row = (rule: ProjectRule) =>
    editing?.id === rule.id ? (
      <EditRule
        text={editing.text}
        busy={saving.busy}
        onText={(next) => setEditing({ ...editing, text: next })}
        onSave={(next) =>
          change(
            { kind: "edit", ruleId: rule.id, baseRev: editing.baseRev, text: next },
            () => setEditing(undefined),
            rule,
          )
        }
        onCancel={() => {
          setEditing(undefined)
          focusLater(`[data-decisions-rule-menu="${rule.id}"]`)
        }}
      >
        {everywhere(rule)}
      </EditRule>
    ) : (
      <>
        <span className="decisions-overview-item">
          <span>{rule.text}</span>
          <span className="decisions-overview-faint">{rule.source}</span>
        </span>
        {everywhere(rule)}
        <DropdownMenu>
          <DropdownMenuTrigger asChild>
            <Button
              variant="plain"
              size="icon-sm"
              className="decisions-overview-more"
              disabled={saving.busy}
              aria-label={`More for: ${rule.text}`}
              data-decisions-rule-menu={rule.id}
            >
              <DesktopIcon name="moreHorizontal" size={15} />
            </Button>
          </DropdownMenuTrigger>
          <DropdownMenuContent align="end">
            <MenuItem
              onSelect={() =>
                setEditing({ id: rule.id, text: rule.text, baseRev: rule.rev })
              }
            >
              <span>Edit</span>
            </MenuItem>
            <MenuItem
              data-decisions-rule-retire={rule.id}
              onSelect={() =>
                change(
                  { kind: "retire", ruleId: rule.id, baseRev: rule.rev },
                  undefined,
                  rule,
                )
              }
            >
              <span>Retire</span>
            </MenuItem>
          </DropdownMenuContent>
        </DropdownMenu>
      </>
    )
  return (
    <>
      {adding ? (
        <form
          ref={form}
          className="decisions-rule-add"
          data-typed={text ? "" : undefined}
          onKeyDown={(event) => {
            if (event.key !== "Escape" || !text || saving.busy) return
            event.preventDefault()
            event.stopPropagation()
            setText("")
          }}
          onSubmit={(event) => {
            event.preventDefault()
            const words = text.trim()
            if (words) change({ kind: "confirm", text: words }, () => setText(""))
          }}
        >
          <Input
            className="decisions-overview-input"
            aria-label="New rule"
            placeholder="Never ship on Fridays"
            value={text}
            readOnly={saving.busy}
            data-decisions-rule-text=""
            onChange={(event) => setText(event.target.value)}
          />
          {adding.picker?.(saving.busy)}
          <Button
            type="submit"
            size="sm"
            aria-disabled={saving.busy || undefined}
            disabled={projectId === undefined || !text.trim()}
            data-decisions-rule-add=""
          >
            Add
          </Button>
        </form>
      ) : null}
      {projectId === undefined ? (
        <p className="decisions-overview-quiet">Choose a project to see its rules.</p>
      ) : rules === undefined ? (
        <p className="decisions-overview-quiet" role="status">
          {failed ? (
            <>
              Could not read the rules.{" "}
              <Button variant="plain" size="28" onClick={retry}>
                Try again
              </Button>
            </>
          ) : (
            "Reading the rules…"
          )}
        </p>
      ) : rules.length === 0 && !truncated ? (
        <p className="decisions-overview-quiet" data-decisions-rules-empty="">
          {projectId === null ? "No rules for all projects yet." : "No rules yet."}
        </p>
      ) : (
        <>
          {rules.length > 0 ? (
            <ul className="decisions-overview-list" data-decisions-rules="">
              {rules.map((rule) => (
                <li key={rule.id} data-decisions-rule={rule.id} {...focus(rule.id)}>
                  {row(rule)}
                </li>
              ))}
            </ul>
          ) : null}
          {truncated ? (
            <p className="decisions-overview-faint" data-decisions-rules-truncated="">
              {rules.length === 0
                ? "Some rules could not be shown."
                : `Showing the first ${rules.length} ${rules.length === 1 ? "rule" : "rules"}.`}
            </p>
          ) : null}
        </>
      )}
      {failure ? (
        <p
          className="decisions-overview-quiet"
          role="status"
          data-decisions-rule-failure={failure}
        >
          {ruleSaveWords[failure]}
        </p>
      ) : null}
    </>
  )
}
