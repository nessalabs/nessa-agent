import { useEffect, useId, useRef, useState, type KeyboardEvent } from "react"
import { Badge } from "@nessa-ui/react/badge"
import { Button } from "@nessa-ui/react/button"
import { Input } from "@nessa-ui/react/input"
import { SearchableListbox } from "@nessa-ui/react/searchable-listbox"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Stat } from "@nessa-ui/react/stat"
import { Switch } from "@nessa-ui/react/switch"
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@nessa-ui/react/table"
import { DesktopIcon } from "../../../ui/icons"
import { CatalogueModelPicker } from "../../../ui/catalogue-model-picker"
import { ChoiceMenu } from "../../../ui/choice-menu"
import { waitWords } from "../../../settings/model/decision-wait"
import { waitOptions } from "../../../settings/model/decision-wait-choice"
import { agentForProvider, shortModelName } from "../../../model/composer-options"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuTrigger,
  MenuItem,
} from "../../../ui/menu"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import {
  selectActiveGatewayId,
  selectChannels,
  selectWaitingDecisions,
} from "../../adapters/store/selectors"
import { useRefreshDecisions } from "../chrome/decisions-source"
import { gatewayModels } from "../../application/workspace-state"
import { inProjectWords } from "../../model/project-words"
import {
  LOCAL_GATEWAY_ID,
  isDefaultChannel,
  parseQualifiedId,
} from "../../model/gateway-id"
import { sentBackByHelper } from "../../model/decisions"
import { questionsWaitingIn } from "../../model/waiting-decisions"
import {
  agreementCopy,
  agreementCount,
  chartTop,
  dayTotal,
  helperFor,
  helperSaveWords,
  helperSettingKeys,
  inherits,
  easyChoiceOptions,
  suggestsHelperAnswers,
  latestHelper,
  noteWords,
  percent,
  proposalStale,
  type DecisionDay,
  type DecisionInsights,
  type ForgetAnswer,
  type HelperSettingKey,
  type HelperSettings,
  type HelperChange,
  type HelperNote,
  type HelperScopeState,
  type ProjectRow,
  type ProjectRule,
  type RecentDecision,
  type RuleAnswer,
  type RuleChange,
} from "../../model/decision-insights"
import {
  useInsights,
  useInsightsSource,
  useProjectRules,
  useProjectRulesRead,
} from "./decision-ports"
import { nearest, useRemovalFocus, type RemovalFocus } from "./removal-focus"
import { ShowAnywayButton, ShowAnywayStatus, useShowAnyway } from "./show-anyway"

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
  askWhy: {
    label: "Ask me why, and offer to make it a rule",
    detail: "Only when you go against the recommendation, at most 3 times a chat.",
    short: "Asks you why",
  },
  ruleQuestions: {
    label: "Ask rule questions where a project has none",
    detail: "One question at a time, only after a real decision needed it.",
    short: "Rule questions",
  },
}

const easyWords = { label: "Easy-to-undo choices", short: "Easy choices" }
const afterWords = { label: "Pick after", detail: "Counted from when the ask is shown." }

function easyDetail(settings: HelperSettings): string {
  const wait = waitWords(settings.easyAfterSeconds)
  switch (settings.easyChoices) {
    case "you":
      return "Nothing is picked for you."
    case "wait":
      return `When the agent allows it, picks its recommendation after ${wait}.`
    case "helper":
      return settings.screen
        ? `The helper may answer at once. If it does not, the pick comes after ${wait}.`
        : `Turn on screening for the helper to answer. Until then, picks after ${wait}.`
  }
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
  onAnswer: (askId: string) => boolean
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
  const project: ProjectRow | undefined =
    insights.projectId === null
      ? undefined
      : (insights.projects.find((each) => each.projectId === insights.projectId) ?? {
          projectId: insights.projectId,
          name: insights.projectId,
          totals: insights.totals,
          vision: false,
        })
  const made = insights.projects.filter(
    (each) => !isDefaultChannel(each.projectId),
  ).length
  return (
    <section
      className="decisions-view-page decisions-overview"
      data-decisions-overview={project ? project.projectId : "all"}
      aria-busy={read.state === "reading" || undefined}
    >
      <div className="decisions-overview-head">
        <h3 className="decisions-view-question decisions-overview-title">
          {project ? project.name : "All projects"}
        </h3>
        <ProjectFilter
          projects={insights.projects}
          value={projectId}
          onValue={onProject}
        />
      </div>
      <p className="decisions-overview-sub">
        {`Last ${insights.days.length} days`}
        {project
          ? project.vision
            ? ". Agents here read the project's vision doc and its rules."
            : ". No vision doc yet, so rules are how agents here learn what you want."
          : `, across ${made === 1 ? "1 project" : `${made} projects`}.`}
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
      name: each.name,
      decided: each.totals.decided as number | undefined,
    })),
  ]
  const current =
    items.find((each) => each.projectId === (value ?? "")) ??
    (value ? { projectId: value, name: value, decided: undefined } : all)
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
  const mine = totals.byYou
  const against = percent(totals.against, mine)
  const guessed = percent(totals.guessed, totals.predicted)
  const project = insights.projectId !== null
  const ruleList = useProjectRules(insights.projectId ?? undefined)
  const rulesCount =
    ruleList === undefined
      ? "–"
      : ruleList.truncated
        ? Math.max(totals.rules, ruleList.rules.length)
        : ruleList.rules.length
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
        caption="Picked otherwise"
        value={against === undefined ? "–" : `${against}%`}
      >
        <span className="decisions-overview-faint">than recommended</span>
      </Stat>
      <Stat
        size="md"
        className="decisions-overview-tile"
        caption="Helper guessed right"
        value={guessed === undefined ? "–" : `${guessed}%`}
      >
        <span className="decisions-overview-faint" aria-hidden="true">
          {agreementCount(totals.guessed, totals.predicted)}
        </span>
        <span className="sr-only" data-decisions-agreement="">
          {agreementCopy(totals.guessed, totals.predicted)}
        </span>
      </Stat>
      <Stat
        size="md"
        className="decisions-overview-tile"
        caption={project ? "Rules" : "Sent back to agents"}
        value={project ? rulesCount : totals.sentBack}
      >
        <span className="decisions-overview-faint">
          {project ? "agents here read them" : "the agent could decide"}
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
    <section
      className="decisions-overview-section decisions-overview-card"
      aria-labelledby="decisions-per-day"
    >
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
      <div className="decisions-overview-ticks" aria-hidden="true">
        {days.length
          ? [0, Math.floor((days.length - 1) / 2), days.length - 1].map((at) => (
              <span key={at}>{dayName(days[at].dayMs)}</span>
            ))
          : null}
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
  const listed = useWorkspaceSelector(selectWaitingDecisions)
  const waiting = (projectId: string) => questionsWaitingIn(listed, projectId)
  return (
    <>
      <section
        className="decisions-overview-section"
        aria-labelledby="decisions-by-project"
      >
        <h4 id="decisions-by-project">By project</h4>
        <Table className="decisions-overview-table" data-decisions-projects="">
          <TableHeader>
            <TableRow>
              <TableHead scope="col">Project</TableHead>
              <TableHead scope="col">Decided</TableHead>
              <TableHead scope="col">By the helper</TableHead>
              <TableHead scope="col">Against</TableHead>
              <TableHead scope="col">Rules</TableHead>
              <TableHead scope="col">Waiting now</TableHead>
            </TableRow>
          </TableHeader>
          <TableBody>
            {insights.projects.map((project) => {
              const against = percent(project.totals.against, project.totals.byYou)
              return (
                <TableRow
                  key={project.projectId}
                  data-decisions-project-row={project.projectId}
                >
                  <TableCell>
                    <button
                      type="button"
                      className="decisions-overview-link"
                      onClick={() => onProject(project.projectId)}
                    >
                      {project.name}
                    </button>
                  </TableCell>
                  <TableCell>{project.totals.decided}</TableCell>
                  <TableCell>{project.totals.byHelper}</TableCell>
                  <TableCell>{against === undefined ? "–" : `${against}%`}</TableCell>
                  <TableCell>{project.totals.rules}</TableCell>
                  <TableCell>{waiting(project.projectId)}</TableCell>
                </TableRow>
              )
            })}
          </TableBody>
        </Table>
        {insights.truncated && (
          <p className="decisions-overview-faint" data-decisions-projects-truncated="">
            Showing the top {insights.projects.length} projects.
          </p>
        )}
      </section>
      <HelperSection insights={insights} projectName={undefined} />
      <NotesSection insights={insights} />
    </>
  )
}

function useSaving<Failure extends string = Exclude<RuleAnswer, "done">>() {
  const [failure, setFailure] = useState<Failure | "unavailable">()
  const [busy, setBusy] = useState(false)
  const run = (
    promise: Promise<Failure | "done">,
    after?: () => void,
    stale?: () => void,
  ) => {
    setBusy(true)
    setFailure(undefined)
    promise.then(
      (answer) => {
        setBusy(false)
        if (answer === "done") after?.()
        else {
          setFailure(answer)
          if (answer === "stale") stale?.()
        }
      },
      () => {
        setBusy(false)
        setFailure("unavailable")
      },
    )
  }
  return { busy, failed: failure !== undefined, failure, run }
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
  const refreshDecisions = useRefreshDecisions()
  const [saved, setSaved] = useState<HelperScopeState>()
  const activeGatewayId = useWorkspaceSelector(selectActiveGatewayId)
  const targetGatewayId =
    insights.projectId === null
      ? (activeGatewayId ?? LOCAL_GATEWAY_ID)
      : parseQualifiedId(insights.projectId).gatewayId
  const models = useWorkspaceSelector((state) =>
    gatewayModels(state.workspace, targetGatewayId),
  )
  if (!source) return null
  const helper = latestHelper(insights.helper, saved)
  const settings = helperFor({ helper })
  const inherited = projectName !== undefined && inherits({ helper })
  const set = (change: HelperChange) =>
    saving.run(
      source.setHelper(insights.projectId, change, helper.rev).then((answer) => {
        refreshDecisions()
        if (answer.status === "done") setSaved(answer.helper)
        return answer.status
      }),
    )
  const flip = (key: HelperSettingKey, on: boolean) => set({ kind: "set", key, on })
  const fallbackProvider =
    settings.agent === undefined
      ? undefined
      : agentChoice(settings.agent)?.description.catalogProvider
  const listedModel =
    settings.model === undefined
      ? undefined
      : models.find(
          (each) =>
            each.modelId === settings.model &&
            (settings.agent === undefined ||
              agentForProvider(each.provider) === settings.agent),
        )
  const modelName = listedModel ? shortModelName(listedModel, models) : settings.model
  const selectedModel =
    settings.model === undefined
      ? undefined
      : (listedModel ??
        (fallbackProvider === undefined
          ? undefined
          : {
              provider: fallbackProvider,
              modelId: settings.model,
            }))
  return (
    <section
      className="decisions-overview-section"
      aria-labelledby="decisions-helper"
      data-decisions-helper=""
    >
      <h4 id="decisions-helper">
        {projectName ? `Decision helper in ${projectName}` : "Decision helper"}
      </h4>
      <SettingsGroup
        footnote={
          saving.failure ? (
            <span role="status" data-decisions-helper-failure={saving.failure}>
              {helperSaveWords[saving.failure]}
            </span>
          ) : projectName ? undefined : (
            "A hidden helper per project reads each ask and the project before it reaches you, and learns from your answers."
          )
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
                onCheckedChange={(on) => set(on ? { kind: "inherit" } : { kind: "own" })}
              />
            }
          />
        ) : null}
        {inherited ? (
          <SettingsRow
            label="Inherited from All projects"
            detail="Turn off the defaults above to choose separately here."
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
              <div>
                <dt>{easyWords.short}</dt>
                <dd>
                  {
                    easyChoiceOptions.find((each) => each.id === settings.easyChoices)
                      ?.short
                  }
                </dd>
              </div>
              {settings.easyChoices !== "you" ? (
                <div>
                  <dt>{afterWords.label}</dt>
                  <dd>{waitWords(settings.easyAfterSeconds)}</dd>
                </div>
              ) : null}
              {modelName ? (
                <div>
                  <dt>Model</dt>
                  <dd>{modelName}</dd>
                </div>
              ) : null}
            </dl>
          </SettingsRow>
        ) : (
          <>
            {helperSettingKeys.map((key) => (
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
            ))}
            <SettingsRow
              label={easyWords.label}
              detail={
                suggestsHelperAnswers(settings, insights.totals) ? (
                  <>
                    {easyDetail(settings)}{" "}
                    <span data-decisions-helper-suggests="">
                      The helper guessed{" "}
                      {agreementCount(insights.totals.guessed, insights.totals.predicted)}
                      . It could answer these for you.
                    </span>
                  </>
                ) : (
                  easyDetail(settings)
                )
              }
              control={
                <ChoiceMenu
                  label={easyWords.label}
                  value={settings.easyChoices}
                  options={easyChoiceOptions}
                  disabled={saving.busy}
                  data-decisions-helper-easy={settings.easyChoices}
                  onChange={(easyChoices) =>
                    set({
                      kind: "setEasyChoices",
                      easyChoices,
                      easyAfterSeconds: settings.easyAfterSeconds,
                    })
                  }
                />
              }
            />
            {settings.easyChoices !== "you" ? (
              <SettingsRow
                label={afterWords.label}
                detail={afterWords.detail}
                control={
                  <ChoiceMenu
                    label={afterWords.label}
                    value={String(settings.easyAfterSeconds)}
                    options={waitOptions(settings.easyAfterSeconds)}
                    disabled={saving.busy}
                    data-decisions-helper-after={String(settings.easyAfterSeconds)}
                    onChange={(seconds) =>
                      set({
                        kind: "setEasyChoices",
                        easyChoices: settings.easyChoices,
                        easyAfterSeconds: Number(seconds),
                      })
                    }
                  />
                }
              />
            ) : null}
            {models.length > 0 || settings.model ? (
              <SettingsRow
                label="Helper model"
                detail={
                  modelName ? `Uses ${modelName}.` : "Uses the gateway default model."
                }
                control={
                  <div
                    className="decisions-overview-model-control"
                    data-decisions-helper-model=""
                  >
                    <CatalogueModelPicker
                      models={models}
                      value={selectedModel}
                      disabled={saving.busy}
                      className="choice-menu-model"
                      onChange={(model) => {
                        const agent = agentForProvider(model.provider)
                        if (agent) {
                          set({ kind: "setModel", agent, model: model.modelId })
                        }
                      }}
                    />
                    {settings.model ? (
                      <Button
                        variant="plain"
                        size="24"
                        disabled={saving.busy}
                        data-decisions-helper-model-reset=""
                        onClick={() => set({ kind: "clearModel" })}
                      >
                        Reset
                      </Button>
                    ) : null}
                  </div>
                }
              />
            ) : null}
          </>
        )}
      </SettingsGroup>
    </section>
  )
}

function NotesSection({ insights }: { insights: DecisionInsights }) {
  const source = useInsightsSource()
  const saving = useSaving<Exclude<ForgetAnswer, "done">>()
  const channels = useWorkspaceSelector(selectChannels)
  const heading = useRef<HTMLHeadingElement>(null)
  const focus = useRemovalFocus(
    insights.notes.map((note) => note.id),
    (at) => nearest("[data-decisions-note-delete]", at) ?? heading.current,
  )
  if (!source) return null
  const projectOf = (note: HelperNote) =>
    insights.projects.find((each) => each.projectId === note.projectId)?.name ??
    channels.find((each) => each.id === note.projectId)?.name
  return (
    <section className="decisions-overview-section" aria-labelledby="decisions-notes">
      <h4 id="decisions-notes" ref={heading} tabIndex={-1}>
        How you decide, in its notes
      </h4>
      {insights.notes.length === 0 ? (
        <p className="decisions-overview-quiet">
          No notes yet. They come from your decisions.
        </p>
      ) : (
        <ul className="decisions-overview-list" data-decisions-notes="">
          {insights.notes.map((note) => {
            const project = projectOf(note)
            return (
              <li key={note.id} {...focus(note.id)}>
                <span className="decisions-overview-item">
                  <span>{note.text}</span>
                  <span className="decisions-overview-faint">
                    {project === undefined ? "" : `${project} · `}
                    {note.source}
                  </span>
                </span>
                {note.ruleId === undefined ? null : (
                  <Badge
                    variant="secondary"
                    className="decisions-overview-tag"
                    data-decisions-note-rule={note.ruleId}
                  >
                    Points to a rule
                  </Badge>
                )}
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
            )
          })}
        </ul>
      )}
      {insights.notesTruncated ? (
        <p className="decisions-overview-faint" data-decisions-notes-truncated="">
          Showing the latest {insights.notes.length} notes.
        </p>
      ) : null}
      {saving.failure ? (
        <p className="decisions-overview-quiet" role="status">
          {noteWords[saving.failure]}
        </p>
      ) : null}
    </section>
  )
}

function RecentDecisionItem({
  each,
  focus,
}: {
  each: RecentDecision
  focus: RemovalFocus
}) {
  const control = useShowAnyway(each.sessionId, each.askId)
  return (
    <li data-decisions-recent-row={each.askId} {...focus}>
      <span className="decisions-overview-item">
        <span>{each.question}</span>
        <span className="decisions-overview-faint">
          {each.answer}
          {each.taught ? ` · ${each.taught}` : ""}
        </span>
        <ShowAnywayStatus control={control} className="decisions-overview-faint" />
      </span>
      {canShowAgain(each) ? (
        <ShowAnywayButton
          control={control}
          question={each.question}
          className="decisions-overview-recent-action"
          data-decisions-recent-show-anyway={each.askId}
        />
      ) : null}
      <Badge variant="secondary" className="decisions-overview-tag" data-by={each.by}>
        {recentLabel(each)}
      </Badge>
    </li>
  )
}

function canShowAgain(each: RecentDecision): boolean {
  return each.canShowAnyway === true && each.sessionId !== undefined
}

function recentLabel(each: RecentDecision): string {
  switch (each.by) {
    case "helper":
      return "By the helper"
    case "sent-back":
      return each.canShowAnyway ? sentBackByHelper : "Sent back"
    case "you":
      return each.against ? "Against the recommendation" : "By you"
  }
}

function RecentList({ recent }: { recent: readonly RecentDecision[] }) {
  const again = recent.filter(canShowAgain).map((each) => each.askId)
  const focus = useRemovalFocus(
    again,
    (at) =>
      nearest("[data-decisions-recent] [data-show-anyway-answer]", 0) ??
      nearest("[data-decisions-recent-show-anyway]", at) ??
      nearest("#decisions-recent", 0),
  )
  return (
    <ul className="decisions-overview-list" data-decisions-recent="">
      {recent.map((each) => (
        <RecentDecisionItem key={each.askId} each={each} focus={focus(each.askId)} />
      ))}
    </ul>
  )
}

function ProjectParts({
  insights,
  project,
  onAnswer,
}: {
  insights: DecisionInsights
  project: ProjectRow
  onAnswer: (askId: string) => boolean
}) {
  return (
    <>
      <RulesSection insights={insights} project={project} />
      <GuessesSection insights={insights} project={project} onAnswer={onAnswer} />
      <section className="decisions-overview-section" aria-labelledby="decisions-recent">
        <h4 id="decisions-recent" tabIndex={-1}>
          Recent decisions
        </h4>
        {insights.recent.length === 0 ? (
          <p className="decisions-overview-quiet">Nothing decided here yet.</p>
        ) : (
          <>
            <RecentList recent={insights.recent} />
            {insights.truncated && (
              <p className="decisions-overview-faint" data-decisions-recent-truncated="">
                Showing the latest {insights.recent.length} decisions.
              </p>
            )}
          </>
        )}
      </section>
      <HelperSection
        key={project.projectId}
        insights={insights}
        projectName={inProjectWords(project.projectId, project.name)}
      />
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
  const [editing, setEditing] = useState<{
    readonly id: string
    readonly text: string
    readonly baseRev?: number
  }>()
  const { rules, truncated, failed, retry } = useProjectRulesRead(project.projectId)
  if (!source) return null
  const change = (next: RuleChange) =>
    saving.run(
      source.changeRule(project.projectId, next),
      () => setEditing(undefined),
      () => setEditing(undefined),
    )
  const cancelEdit = (id: string) => {
    setEditing(undefined)
    window.requestAnimationFrame(() => {
      document
        .querySelector<HTMLElement>(
          `[data-decisions-rule-menu="${id}"], [data-decisions-proposal-menu="${id}"]`,
        )
        ?.focus()
    })
  }
  const editRow = (id: string, save: (text: string, baseRev?: number) => void) =>
    editing && editing.id === id ? (
      <form
        className="decisions-overview-edit"
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            event.preventDefault()
            event.stopPropagation()
            cancelEdit(id)
          }
        }}
        onSubmit={(event) => {
          event.preventDefault()
          if (editing.text.trim()) save(editing.text.trim(), editing.baseRev)
        }}
      >
        <Input
          className="decisions-overview-input"
          aria-label="Rule"
          autoFocus
          value={editing.text}
          disabled={saving.busy}
          onChange={(event) => setEditing({ ...editing, text: event.target.value })}
        />
        <Button type="submit" size="28" disabled={saving.busy || !editing.text.trim()}>
          Save
        </Button>
        <Button type="button" variant="plain" size="28" onClick={() => cancelEdit(id)}>
          Cancel
        </Button>
      </form>
    ) : null
  const ruleRow = (rule: ProjectRule) =>
    editRow(rule.id, (text, baseRev) =>
      change({ kind: "edit", ruleId: rule.id, baseRev: baseRev ?? rule.rev, text }),
    ) ?? (
      <>
        <span className="decisions-overview-item">
          <span>{rule.text}</span>
          <span className="decisions-overview-faint">{rule.source}</span>
        </span>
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
                change({ kind: "retire", ruleId: rule.id, baseRev: rule.rev })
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
      <section className="decisions-overview-section" aria-labelledby="decisions-rules">
        <h4 id="decisions-rules">Rules</h4>
        <p className="decisions-overview-quiet">
          Agents working in {inProjectWords(project.projectId, project.name)} read these
          before they ask you.
        </p>
        {rules === undefined ? (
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
            No rules yet.
          </p>
        ) : (
          <>
            {rules.length > 0 ? (
              <ul className="decisions-overview-list" data-decisions-rules="">
                {rules.map((rule) => (
                  <li key={rule.id} data-decisions-rule={rule.id}>
                    {ruleRow(rule)}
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
        {saving.failure === "stale" ? (
          <p className="decisions-overview-quiet" role="status">
            That did not save: the rule changed meanwhile. The latest is shown; edit it
            again to change it.
          </p>
        ) : saving.failed ? (
          <p className="decisions-overview-quiet" role="status">
            That did not save. Try again.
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
            {insights.proposals.map((proposal) => {
              const isStale = proposalStale(proposal, rules, truncated)
              const acceptProposal = (text: string) =>
                change({
                  kind: "accept",
                  proposalId: proposal.id,
                  text,
                  ...(proposal.ruleId === undefined ? {} : { ruleId: proposal.ruleId }),
                  ...(proposal.baseRev === undefined
                    ? {}
                    : { baseRev: proposal.baseRev }),
                })
              return (
                <li
                  key={proposal.id}
                  data-decisions-proposal={proposal.id}
                  data-proposal-stale={isStale ? "" : undefined}
                >
                  {!isStale ? (
                    (editRow(proposal.id, acceptProposal) ?? (
                      <>
                        <span className="decisions-overview-item">
                          <span>{proposal.text}</span>
                          <span className="decisions-overview-faint">
                            {proposal.source}
                          </span>
                        </span>
                        <DropdownMenu>
                          <DropdownMenuTrigger asChild>
                            <Button
                              variant="plain"
                              size="icon-sm"
                              className="decisions-overview-more"
                              disabled={saving.busy}
                              aria-label={`More for: ${proposal.text}`}
                              data-decisions-proposal-menu={proposal.id}
                            >
                              <DesktopIcon name="moreHorizontal" size={15} />
                            </Button>
                          </DropdownMenuTrigger>
                          <DropdownMenuContent align="end">
                            <MenuItem
                              data-decisions-proposal-accept={proposal.id}
                              onSelect={() => acceptProposal(proposal.text)}
                            >
                              <span>Make it a rule</span>
                            </MenuItem>
                            <MenuItem
                              onSelect={() =>
                                setEditing({ id: proposal.id, text: proposal.text })
                              }
                            >
                              <span>Edit</span>
                            </MenuItem>
                            <MenuItem
                              data-decisions-proposal-reject={proposal.id}
                              onSelect={() =>
                                change({ kind: "reject", proposalId: proposal.id })
                              }
                            >
                              <span>Not a rule</span>
                            </MenuItem>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </>
                    ))
                  ) : (
                    <>
                      <span className="decisions-overview-item">
                        <span>{proposal.text}</span>
                        <span className="decisions-overview-faint" role="status">
                          Out of date — the rule changed since this was proposed
                        </span>
                      </span>
                      <Button
                        variant="plain"
                        size="28"
                        disabled={saving.busy}
                        data-decisions-proposal-reject={proposal.id}
                        onClick={() =>
                          change({ kind: "reject", proposalId: proposal.id })
                        }
                      >
                        Dismiss
                      </Button>
                    </>
                  )}
                </li>
              )
            })}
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
  onAnswer: (askId: string) => boolean
}) {
  const next = insights.nextQuestion
  const ruleList = useProjectRules(project.projectId)
  const [gone, setGone] = useState<string>()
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
            <span className="decisions-overview-faint" role="status">
              {gone === next.askId
                ? "That question is no longer waiting"
                : "Next rule question, in your queue"}
            </span>
            <span>{next.question}</span>
          </span>
          <Button
            size="28"
            className="decisions-rule-make"
            disabled={gone === next.askId}
            onClick={() => {
              if (!onAnswer(next.askId)) setGone(next.askId)
            }}
          >
            Answer
          </Button>
        </div>
      ) : !project.vision &&
        ruleList !== undefined &&
        !ruleList.truncated &&
        ruleList.rules.length === 0 ? (
        <p className="decisions-overview-quiet">
          The helper asks one rule question at a time, only after a real decision needed
          it.
        </p>
      ) : null}
    </section>
  )
}
