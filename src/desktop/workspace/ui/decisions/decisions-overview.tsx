import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react"
import { Button } from "@nessa-ui/react/button"
import { SearchableListbox } from "@nessa-ui/react/searchable-listbox"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Stat } from "@nessa-ui/react/stat"
import { Switch } from "@nessa-ui/react/switch"
import { DesktopIcon } from "../../../ui/icons"
import {
  byYou,
  chartTop,
  dayTotal,
  helperFor,
  helperSettingKeys,
  inherits,
  percent,
  type DecisionDay,
  type DecisionInsights,
  type HelperSettingKey,
  type HelperSettings,
  type ProjectRow,
  type ProjectRule,
  type RuleAnswer,
  type RuleChange,
} from "../../model/decision-insights"
import { useInsights, useInsightsSource } from "./decision-ports"

const settingWords: Readonly<
  Record<
    HelperSettingKey,
    { readonly label: string; readonly detail: string; readonly short: string }
  >
> = {
  screen: {
    label: "Screen asks before they reach me",
    detail: "The helper reads each ask and the project first, and says what it found.",
    short: "Screens asks",
  },
  sendBack: {
    label: "Send back asks the agent can decide itself",
    detail:
      "When a rule or the project already answers it, the agent gets it back with why.",
    short: "Sends asks back",
  },
  answer: {
    label: "Answer for me when the choice is easy to undo",
    detail: "Only easy-to-undo choices, and you can change any answer it gives.",
    short: "Answers for you",
  },
  askWhy: {
    label: "Ask me why, and offer to make it a rule",
    detail: "Only when you go against the recommendation, at most 3 times a session.",
    short: "Asks you why",
  },
  ruleQuestions: {
    label: "Ask rule questions where a project has none",
    detail: "One question at a time, only after a real decision needed it.",
    short: "Rule questions",
  },
}

const monthNames = [
  "Jan",
  "Feb",
  "Mar",
  "Apr",
  "May",
  "Jun",
  "Jul",
  "Aug",
  "Sep",
  "Oct",
  "Nov",
  "Dec",
]

function dayName(dayMs: number): string {
  const date = new Date(dayMs)
  return `${monthNames[date.getUTCMonth()]} ${date.getUTCDate()}`
}

function decisionsWord(count: number): string {
  return `${count} decision${count === 1 ? "" : "s"}`
}

export function DecisionsOverview({
  projectId,
  onProject,
  onAnswer,
}: {
  projectId: string | null
  onProject: (projectId: string | null) => void
  onAnswer: (askId: string) => void
}) {
  const { read, retry } = useInsights(projectId)
  const insights = read.insights
  if (!insights)
    return (
      <section
        className="decisions-view-page decisions-overview"
        data-decisions-overview=""
      >
        {read.state === "failed" ? (
          <p className="decisions-overview-quiet" role="status">
            Could not read your decisions.{" "}
            <Button variant="plain" size="28" onClick={retry}>
              Try again
            </Button>
          </p>
        ) : (
          <p className="decisions-overview-quiet" role="status">
            Reading your decisions…
          </p>
        )}
      </section>
    )
  const project = insights.projects.find((each) => each.projectId === insights.projectId)
  return (
    <section
      className="decisions-view-page decisions-overview"
      data-decisions-overview={project ? project.projectId : "all"}
      aria-busy={read.state === "reading" || undefined}
    >
      <ProjectFilter projects={insights.projects} value={projectId} onValue={onProject} />
      <h3 className="decisions-view-question decisions-overview-title">
        {project ? `#${project.name}` : "All projects"}
      </h3>
      <p className="decisions-overview-sub">
        {project
          ? project.vision
            ? "Last 14 days. Agents here read the project's vision doc and its rules."
            : "Last 14 days. No vision doc yet, so rules are how agents here learn what you want."
          : `Last 14 days, across ${insights.projects.length} projects.`}
      </p>
      {read.state === "failed" ? (
        <p className="decisions-overview-quiet" role="status">
          Showing what was read last.{" "}
          <Button variant="plain" size="28" onClick={retry}>
            Read again
          </Button>
        </p>
      ) : null}
      <Tiles insights={insights} />
      <DayChart days={insights.days} />
      {project ? (
        <ProjectParts insights={insights} project={project} onAnswer={onAnswer} />
      ) : (
        <AllParts insights={insights} onProject={onProject} />
      )}
    </section>
  )
}

function ProjectFilter({
  projects,
  value,
  onValue,
}: {
  projects: readonly ProjectRow[]
  value: string | null
  onValue: (projectId: string | null) => void
}) {
  const [open, setOpen] = useState(false)
  const holder = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const panelId = useId()
  const all = {
    projectId: "",
    name: "All projects",
    decided: undefined as number | undefined,
  }
  const items = [
    all,
    ...projects.map((each) => ({
      projectId: each.projectId,
      name: `#${each.name}`,
      decided: each.totals.decided as number | undefined,
    })),
  ]
  const current = items.find((each) => each.projectId === (value ?? "")) ?? all
  useEffect(() => {
    if (!open) return
    holder.current?.querySelector<HTMLInputElement>("input")?.focus()
  }, [open])
  const close = (refocus: boolean) => {
    setOpen(false)
    if (refocus) trigger.current?.focus()
  }
  return (
    <div
      ref={holder}
      className="decisions-overview-filter"
      data-decisions-project-filter={open ? "open" : ""}
      onBlur={(event) => {
        if (open && !holder.current?.contains(event.relatedTarget as Node | null))
          close(false)
      }}
      onKeyDown={(event: KeyboardEvent) => {
        if (event.key === "Escape" && open) {
          event.preventDefault()
          event.stopPropagation()
          close(true)
        }
      }}
    >
      <Button
        ref={trigger}
        variant="plain"
        size="28"
        className="decisions-overview-filter-button"
        aria-haspopup="dialog"
        aria-expanded={open}
        aria-controls={open ? panelId : undefined}
        data-decisions-project-button=""
        onClick={() => setOpen(!open)}
      >
        <span>{current.name}</span>
        <DesktopIcon name="chevronDown" />
      </Button>
      {open ? (
        <div
          id={panelId}
          role="dialog"
          aria-label="Choose a project"
          className="decisions-overview-filter-panel"
        >
          <SearchableListbox
            items={items}
            getItemId={(item) => item.projectId || "all"}
            getItemKeywords={(item) => [item.name]}
            value={current.projectId || "all"}
            listLabel="Projects"
            searchPlaceholder="Find a project"
            emptyMessage="No project matches"
            onValueChange={(_id, item) => {
              onValue(item.projectId || null)
              close(true)
            }}
            renderItem={(item) => (
              <span className="decisions-overview-filter-row">
                <span>{item.name}</span>
                {item.decided !== undefined ? (
                  <span className="decisions-overview-faint">{item.decided} decided</span>
                ) : null}
              </span>
            )}
          />
        </div>
      ) : null}
    </div>
  )
}

function Tiles({ insights }: { insights: DecisionInsights }) {
  const { totals } = insights
  const mine = byYou(totals)
  const against = percent(totals.against, mine)
  const guessed = percent(totals.guessed, totals.predicted)
  const project = insights.projectId !== null
  return (
    <div className="decisions-overview-tiles" data-decisions-tiles="">
      <Stat
        size="md"
        className="decisions-overview-tile"
        caption="Decided"
        value={totals.decided}
      >
        <span className="decisions-overview-faint">
          {mine} by you · {totals.byHelper} by the helper
        </span>
      </Stat>
      <Stat
        size="md"
        className="decisions-overview-tile"
        caption="Against the recommendation"
        value={against === undefined ? "–" : `${against}%`}
      >
        <span className="decisions-overview-faint">of your decisions</span>
      </Stat>
      <Stat
        size="md"
        className="decisions-overview-tile"
        caption="Helper guessed your pick"
        value={guessed === undefined ? "–" : `${guessed}%`}
      >
        <span className="decisions-overview-faint">
          {totals.guessed} of {totals.predicted}, before you decided
        </span>
      </Stat>
      <Stat
        size="md"
        className="decisions-overview-tile"
        caption={project ? "Rules" : "Sent back to agents"}
        value={project ? totals.rules : totals.sentBack}
      >
        <span className="decisions-overview-faint">
          {project ? "every agent here reads them" : "asks they could decide themselves"}
        </span>
      </Stat>
    </div>
  )
}

function DayChart({ days }: { days: readonly DecisionDay[] }) {
  const top = chartTop(days)
  const [focus, setFocus] = useState(days.length - 1)
  const bars = useRef<(HTMLButtonElement | null)[]>([])
  const move = (to: number) => {
    const next = Math.max(0, Math.min(days.length - 1, to))
    setFocus(next)
    bars.current[next]?.focus()
  }
  const shown = days[focus]
  return (
    <section className="decisions-overview-section" aria-labelledby="decisions-per-day">
      <h4 id="decisions-per-day">Decisions per day</h4>
      <div className="decisions-overview-legend" aria-hidden="true">
        <span data-series="you">By you</span>
        <span data-series="helper">By the helper</span>
      </div>
      <div
        className="decisions-overview-chart"
        role="group"
        aria-label="Decisions per day"
      >
        <div className="decisions-overview-axis" aria-hidden="true">
          <span>{top}</span>
          <span>{Number.isInteger(top / 2) ? top / 2 : ""}</span>
          <span>0</span>
        </div>
        <div className="decisions-overview-bars">
          {days.map((day, at) => {
            const total = dayTotal(day)
            return (
              <button
                key={day.dayMs}
                ref={(element) => {
                  bars.current[at] = element
                }}
                type="button"
                className="decisions-overview-bar"
                tabIndex={at === focus ? 0 : -1}
                aria-label={`${dayName(day.dayMs)}: ${total} decided, ${day.byYou} by you, ${day.byHelper} by the helper`}
                aria-pressed={at === focus}
                data-decisions-day={at}
                onClick={() => setFocus(at)}
                onKeyDown={(event) => {
                  if (event.key === "ArrowRight") {
                    event.preventDefault()
                    move(at + 1)
                  } else if (event.key === "ArrowLeft") {
                    event.preventDefault()
                    move(at - 1)
                  } else if (event.key === "Home") {
                    event.preventDefault()
                    move(0)
                  } else if (event.key === "End") {
                    event.preventDefault()
                    move(days.length - 1)
                  }
                }}
              >
                <span className="decisions-overview-stack" aria-hidden="true">
                  <span
                    data-series="helper"
                    style={{ height: `${(day.byHelper / top) * 100}%` }}
                  />
                  <span
                    data-series="you"
                    style={{ height: `${(day.byYou / top) * 100}%` }}
                  />
                </span>
              </button>
            )
          })}
        </div>
      </div>
      <p
        className="decisions-overview-day"
        aria-live="polite"
        data-decisions-day-shown=""
      >
        {shown
          ? `${dayName(shown.dayMs)}: ${decisionsWord(dayTotal(shown))}, ${shown.byYou} by you, ${shown.byHelper} by the helper`
          : ""}
      </p>
    </section>
  )
}

function AllParts({
  insights,
  onProject,
}: {
  insights: DecisionInsights
  onProject: (projectId: string) => void
}) {
  return (
    <>
      <section
        className="decisions-overview-section"
        aria-labelledby="decisions-by-project"
      >
        <h4 id="decisions-by-project">By project</h4>
        <table className="decisions-overview-table" data-decisions-projects="">
          <thead>
            <tr>
              <th scope="col">Project</th>
              <th scope="col">Decided</th>
              <th scope="col">By the helper</th>
              <th scope="col">Against</th>
              <th scope="col">Rules</th>
              <th scope="col">Waiting now</th>
            </tr>
          </thead>
          <tbody>
            {insights.projects.map((project) => {
              const against = percent(project.totals.against, byYou(project.totals))
              return (
                <tr
                  key={project.projectId}
                  data-decisions-project-row={project.projectId}
                >
                  <th scope="row">
                    <button
                      type="button"
                      className="decisions-overview-link"
                      onClick={() => onProject(project.projectId)}
                    >
                      #{project.name}
                    </button>
                  </th>
                  <td>{project.totals.decided}</td>
                  <td>{project.totals.byHelper}</td>
                  <td>{against === undefined ? "–" : `${against}%`}</td>
                  <td>{project.totals.rules}</td>
                  <td>{project.waiting}</td>
                </tr>
              )
            })}
          </tbody>
        </table>
      </section>
      <HelperSection insights={insights} projectName={undefined} />
      <NotesSection insights={insights} />
    </>
  )
}

function useSaving() {
  const [failed, setFailed] = useState(false)
  const [busy, setBusy] = useState(false)
  const run = (promise: Promise<RuleAnswer>, after?: () => void) => {
    setBusy(true)
    setFailed(false)
    promise.then(
      (answer) => {
        setBusy(false)
        if (answer === "done") after?.()
        else setFailed(true)
      },
      () => {
        setBusy(false)
        setFailed(true)
      },
    )
  }
  return { busy, failed, run }
}

function HelperSection({
  insights,
  projectName,
}: {
  insights: DecisionInsights
  projectName: string | undefined
}) {
  const source = useInsightsSource()
  const saving = useSaving()
  if (!source) return null
  const settings = helperFor(insights)
  const inherited = projectName !== undefined && inherits(insights)
  const set = (next: HelperSettings | null) =>
    saving.run(source.setHelper(insights.projectId, next))
  const flip = (key: HelperSettingKey, on: boolean) => set({ ...settings, [key]: on })
  return (
    <section
      className="decisions-overview-section"
      aria-labelledby="decisions-helper"
      data-decisions-helper=""
    >
      <h4 id="decisions-helper">
        {projectName ? `Decision helper in #${projectName}` : "Decision helper"}
      </h4>
      <SettingsGroup
        footnote={
          saving.failed
            ? "That did not save. Try again."
            : projectName
              ? undefined
              : "A hidden helper per project reads each ask and the project before it reaches you, and learns from your answers."
        }
      >
        {projectName !== undefined ? (
          <SettingsRow
            label="Use the defaults from All projects"
            control={
              <Switch
                checked={inherited}
                disabled={saving.busy}
                data-decisions-helper-inherit=""
                onCheckedChange={(on) => set(on ? null : insights.helper.defaults)}
              />
            }
          />
        ) : null}
        {inherited ? (
          <SettingsRow
            label="Inherited from All projects"
            detail="Turn off the defaults above to set this project's own."
          >
            <dl
              className="decisions-overview-inherited"
              data-decisions-helper-inherited=""
            >
              {helperSettingKeys.map((key) => (
                <div key={key}>
                  <dt>{settingWords[key].short}</dt>
                  <dd>{settings[key] ? "On" : "Off"}</dd>
                </div>
              ))}
            </dl>
          </SettingsRow>
        ) : (
          helperSettingKeys.map((key) => (
            <SettingsRow
              key={key}
              label={settingWords[key].label}
              detail={settingWords[key].detail}
              control={
                <Switch
                  checked={settings[key]}
                  disabled={saving.busy}
                  data-decisions-helper-setting={key}
                  onCheckedChange={(on) => flip(key, on)}
                />
              }
            />
          ))
        )}
      </SettingsGroup>
    </section>
  )
}

function NotesSection({ insights }: { insights: DecisionInsights }) {
  const source = useInsightsSource()
  const saving = useSaving()
  if (!source) return null
  return (
    <section className="decisions-overview-section" aria-labelledby="decisions-notes">
      <h4 id="decisions-notes">How you decide, in its notes</h4>
      {insights.notes.length === 0 ? (
        <p className="decisions-overview-quiet">
          No notes yet. They come from your decisions.
        </p>
      ) : (
        <ul className="decisions-overview-list" data-decisions-notes="">
          {insights.notes.map((note) => (
            <li key={note.id}>
              <span className="decisions-overview-item">
                <span>{note.text}</span>
                <span className="decisions-overview-faint">{note.source}</span>
              </span>
              <Button
                variant="plain"
                size="28"
                disabled={saving.busy}
                aria-label={`Delete: ${note.text}`}
                data-decisions-note-delete={note.id}
                onClick={() => saving.run(source.forgetNote(note.id))}
              >
                Delete
              </Button>
            </li>
          ))}
        </ul>
      )}
      {saving.failed ? (
        <p className="decisions-overview-quiet" role="status">
          That did not save. Try again.
        </p>
      ) : null}
    </section>
  )
}

function ProjectParts({
  insights,
  project,
  onAnswer,
}: {
  insights: DecisionInsights
  project: ProjectRow
  onAnswer: (askId: string) => void
}) {
  return (
    <>
      <RulesSection insights={insights} project={project} />
      <GuessesSection insights={insights} project={project} onAnswer={onAnswer} />
      <section className="decisions-overview-section" aria-labelledby="decisions-recent">
        <h4 id="decisions-recent">Recent decisions</h4>
        {insights.recent.length === 0 ? (
          <p className="decisions-overview-quiet">Nothing decided here yet.</p>
        ) : (
          <ul className="decisions-overview-list" data-decisions-recent="">
            {insights.recent.map((each) => (
              <li key={each.askId}>
                <span className="decisions-overview-item">
                  <span>{each.question}</span>
                  <span className="decisions-overview-faint">
                    {each.answer}
                    {each.taught ? ` · ${each.taught}` : ""}
                  </span>
                </span>
                <span className="decisions-overview-tag" data-by={each.by}>
                  {each.by === "helper"
                    ? "By the helper"
                    : each.by === "sent-back"
                      ? "Sent back"
                      : each.against
                        ? "Against the recommendation"
                        : "By you"}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>
      <HelperSection insights={insights} projectName={project.name} />
    </>
  )
}

function RulesSection({
  insights,
  project,
}: {
  insights: DecisionInsights
  project: ProjectRow
}) {
  const source = useInsightsSource()
  const saving = useSaving()
  const [editing, setEditing] = useState<{ readonly id: string; readonly text: string }>()
  if (!source) return null
  const change = (next: RuleChange) =>
    saving.run(source.changeRule(project.projectId, next), () => setEditing(undefined))
  const editRow = (id: string, save: (text: string) => void) =>
    editing && editing.id === id ? (
      <form
        className="decisions-overview-edit"
        onSubmit={(event) => {
          event.preventDefault()
          if (editing.text.trim()) save(editing.text.trim())
        }}
      >
        <input
          className="decisions-overview-input"
          aria-label="Rule"
          autoFocus
          value={editing.text}
          disabled={saving.busy}
          onChange={(event) => setEditing({ id, text: event.target.value })}
          onKeyDown={(event) => {
            if (event.key === "Escape") {
              event.preventDefault()
              event.stopPropagation()
              setEditing(undefined)
            }
          }}
        />
        <Button type="submit" size="28" disabled={saving.busy || !editing.text.trim()}>
          Save
        </Button>
        <Button
          type="button"
          variant="plain"
          size="28"
          onClick={() => setEditing(undefined)}
        >
          Cancel
        </Button>
      </form>
    ) : null
  const ruleRow = (rule: ProjectRule) =>
    editRow(rule.id, (text) =>
      change({ kind: "edit", ruleId: rule.id, baseRev: rule.rev, text }),
    ) ?? (
      <>
        <span className="decisions-overview-item">
          <span>{rule.text}</span>
          <span className="decisions-overview-faint">{rule.source}</span>
        </span>
        <span className="decisions-overview-actions">
          <Button
            variant="plain"
            size="28"
            disabled={saving.busy}
            aria-label={`Edit: ${rule.text}`}
            onClick={() => setEditing({ id: rule.id, text: rule.text })}
          >
            Edit
          </Button>
          <Button
            variant="plain"
            size="28"
            disabled={saving.busy}
            aria-label={`Retire: ${rule.text}`}
            data-decisions-rule-retire={rule.id}
            onClick={() => change({ kind: "retire", ruleId: rule.id, baseRev: rule.rev })}
          >
            Retire
          </Button>
        </span>
      </>
    )
  return (
    <>
      <section className="decisions-overview-section" aria-labelledby="decisions-rules">
        <h4 id="decisions-rules">Rules</h4>
        <p className="decisions-overview-quiet">
          Every agent in #{project.name} reads these before it asks you.
        </p>
        {insights.rules.length === 0 ? (
          <p className="decisions-overview-quiet" data-decisions-rules-empty="">
            No rules yet.
          </p>
        ) : (
          <ul className="decisions-overview-list" data-decisions-rules="">
            {insights.rules.map((rule) => (
              <li key={rule.id} data-decisions-rule={rule.id}>
                {ruleRow(rule)}
              </li>
            ))}
          </ul>
        )}
        {saving.failed ? (
          <p className="decisions-overview-quiet" role="status">
            That did not save: the rule may have changed. Read it again and retry.
          </p>
        ) : null}
      </section>
      {insights.proposals.length ? (
        <section
          className="decisions-overview-section"
          aria-labelledby="decisions-proposed"
        >
          <h4 id="decisions-proposed">Proposed from your decisions</h4>
          <ul className="decisions-overview-list" data-decisions-proposals="">
            {insights.proposals.map((proposal) => (
              <li key={proposal.id} data-decisions-proposal={proposal.id}>
                {editRow(proposal.id, (text) =>
                  change({ kind: "accept", proposalId: proposal.id, text }),
                ) ?? (
                  <>
                    <span className="decisions-overview-item">
                      <span>{proposal.text}</span>
                      <span className="decisions-overview-faint">{proposal.source}</span>
                    </span>
                    <span className="decisions-overview-actions">
                      <Button
                        size="28"
                        className="decisions-rule-make"
                        disabled={saving.busy}
                        data-decisions-proposal-accept={proposal.id}
                        onClick={() =>
                          change({
                            kind: "accept",
                            proposalId: proposal.id,
                            text: proposal.text,
                          })
                        }
                      >
                        Make it a rule
                      </Button>
                      <Button
                        variant="plain"
                        size="28"
                        disabled={saving.busy}
                        onClick={() =>
                          setEditing({ id: proposal.id, text: proposal.text })
                        }
                      >
                        Edit
                      </Button>
                      <Button
                        variant="plain"
                        size="28"
                        disabled={saving.busy}
                        data-decisions-proposal-reject={proposal.id}
                        onClick={() =>
                          change({ kind: "reject", proposalId: proposal.id })
                        }
                      >
                        Not a rule
                      </Button>
                    </span>
                  </>
                )}
              </li>
            ))}
          </ul>
        </section>
      ) : null}
    </>
  )
}

function GuessesSection({
  insights,
  project,
  onAnswer,
}: {
  insights: DecisionInsights
  project: ProjectRow
  onAnswer: (askId: string) => void
}) {
  const next = insights.nextQuestion
  return (
    <section className="decisions-overview-section" aria-labelledby="decisions-guesses">
      <h4 id="decisions-guesses">Where agents still guess</h4>
      {insights.guesses.length === 0 ? (
        <p className="decisions-overview-quiet">Covered well. No guesses this month.</p>
      ) : (
        <ul className="decisions-overview-list" data-decisions-guesses="">
          {insights.guesses.map((guess) => (
            <li key={guess.text}>
              <span className="decisions-overview-item">
                <span>{guess.text}</span>
              </span>
              <span className="decisions-overview-faint">
                guessed {guess.count} time{guess.count === 1 ? "" : "s"}
              </span>
            </li>
          ))}
        </ul>
      )}
      {next ? (
        <div
          className="decisions-overview-next"
          data-decisions-next-question={next.askId}
        >
          <span className="decisions-overview-item">
            <span className="decisions-overview-faint">
              Next rule question, in your queue
            </span>
            <span>{next.question}</span>
          </span>
          <Button
            size="28"
            className="decisions-rule-make"
            onClick={() => onAnswer(next.askId)}
          >
            Answer
          </Button>
        </div>
      ) : !project.vision && insights.rules.length === 0 ? (
        <p className="decisions-overview-quiet">
          The helper asks one rule question at a time, only after a real decision needed
          it.
        </p>
      ) : null}
    </section>
  )
}
