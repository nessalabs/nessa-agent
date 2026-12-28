import { useRef, useState, type ReactNode } from "react"
import { Badge } from "@nessa-ui/react/badge"
import { Button } from "@nessa-ui/react/button"
import { SettingsGroup, SettingsRow } from "@nessa-ui/react/settings-group"
import { Input } from "@nessa-ui/react/input"
import { Switch } from "@nessa-ui/react/switch"
import { DesktopIcon } from "../../../ui/icons"
import { CatalogueModelPicker } from "../../../ui/catalogue-model-picker"
import { ChoiceMenu } from "../../../ui/choice-menu"
import { waitWords } from "../../../settings/model/decision-wait"
import { waitOptions } from "../../../settings/model/decision-wait-choice"
import { agentForProvider, shortModelName } from "../../../model/composer-options"
import { agentChoice } from "../../../../onboarding/model/onboarding"
import { useWorkspaceSelector } from "../../adapters/store/hooks"
import { selectActiveGatewayId, selectChannels } from "../../adapters/store/selectors"
import { useRefreshDecisions } from "../chrome/decisions-source"
import { gatewayModels } from "../../application/workspace-state"
import {
  LOCAL_GATEWAY_ID,
  isDefaultChannel,
  parseQualifiedId,
} from "../../model/gateway-id"
import {
  agreementCount,
  easyChoiceOptions,
  helperFor,
  helperSaveWords,
  inherits,
  latestHelper,
  noteWords,
  suggestsHelperAnswers,
  type DecisionInsights,
  type ForgetAnswer,
  type HelperChange,
  type HelperNote,
  type HelperScopeState,
  type HelperSettingKey,
  type HelperSettings,
  type RuleAnswer,
  type RuleChange,
} from "../../model/decision-insights"
import { useInsightsSource, useProjectRulesRead } from "./decision-ports"
import { nearest, useRemovalFocus } from "./removal-focus"
import { useSaving } from "./use-saving"

const settingWords: Readonly<
  Record<HelperSettingKey, { readonly label: string; readonly detail: string }>
> = {
  screen: {
    label: "Read asks before they reach me",
    detail: "The helper says what it found in the project.",
  },
  sendBack: {
    label: "Send back what the agent can decide itself",
    detail: "Only when a rule or the project already answers it.",
  },
  askWhy: {
    label: "Ask me why, and offer to make it a rule",
    detail: "Only when you go against the recommendation, at most 3 times a chat.",
  },
  ruleQuestions: {
    label: "Ask about rules a project is missing",
    detail: "One question at a time, only after a real decision needed it.",
  },
}

const ruleSaveWords: Readonly<Record<Exclude<RuleAnswer, "done">, string>> = {
  stale: "Not saved: the rule changed meanwhile. The latest is shown.",
  refused: "Not saved. Try fewer words, or check that you may change this project.",
  unavailable: "Could not reach the gateway to save that. Try again.",
}

type Part = "asks" | "easy" | "learning" | "model" | "notes" | "rules"

function asksWords(settings: HelperSettings): string {
  if (!settings.screen) return "Straight to you"
  return settings.sendBack ? "Read first, some sent back" : "Read first"
}

function easyWords(settings: HelperSettings): string {
  if (settings.easyChoices === "you") return "Wait for you"
  if (settings.easyChoices === "helper" && settings.screen) return "Helper answers"
  return `Picked after ${waitWords(settings.easyAfterSeconds)}`
}

function easyDetail(settings: HelperSettings): string {
  switch (settings.easyChoices) {
    case "you":
      return "Nothing is picked for you."
    case "wait":
      return "Picks the agent's recommendation, when the agent allows it."
    case "helper":
      return settings.screen
        ? "The helper may answer at once. If it does not, the wait applies."
        : "The helper has to read asks first. Until then, the wait applies."
  }
}

function learningWords(settings: HelperSettings): string {
  if (settings.askWhy && settings.ruleQuestions) return "Asks why, and about rules"
  if (settings.askWhy) return "Asks why"
  return settings.ruleQuestions ? "Asks about rules" : "Does not ask"
}

function Line({
  part,
  label,
  value,
  open,
  fixed = false,
  onToggle,
  children,
}: {
  part: Part
  label: string
  value: string
  open: boolean
  fixed?: boolean
  onToggle: () => void
  children: ReactNode
}) {
  const id = `decisions-helper-${part}`
  if (fixed)
    return (
      <div className="decisions-helper-line" data-slot="settings-row" data-fixed="">
        <span className="decisions-helper-line-head" data-decisions-helper-line={part}>
          <span>{label}</span>
          <span className="decisions-helper-line-value">{value}</span>
        </span>
      </div>
    )
  return (
    <div
      className="decisions-helper-line"
      data-slot="settings-row"
      data-open={open || undefined}
    >
      <button
        type="button"
        className="decisions-helper-line-head"
        aria-expanded={open}
        aria-controls={id}
        data-decisions-helper-line={part}
        onClick={onToggle}
      >
        <span>{label}</span>
        <span className="decisions-helper-line-value">{value}</span>
        <DesktopIcon name="chevronDown" size={16} />
      </button>
      <div id={id} className="decisions-helper-line-more" inert={!open}>
        <div>
          <div className="decisions-helper-line-in">{children}</div>
        </div>
      </div>
    </div>
  )
}

export function HelperSettingsPage({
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
  const [part, setPart] = useState<Part>()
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
  const line = (each: Part) => ({
    part: each,
    open: part === each && !inherited,
    fixed: inherited,
    onToggle: () => setPart(part === each ? undefined : each),
  })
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
  const toggle = (key: HelperSettingKey) => (
    <SettingsRow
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
  )
  return (
    <div data-decisions-helper="">
      {projectName !== undefined ? (
        <SettingsGroup className="decisions-overview-section">
          <SettingsRow
            label="Settings here"
            control={
              <ChoiceMenu
                label="Settings here"
                value={inherited ? "inherit" : "own"}
                options={[
                  { id: "inherit", label: "Same as all projects" },
                  { id: "own", label: `Just for ${projectName}` },
                ]}
                disabled={saving.busy}
                data-decisions-helper-inherit=""
                onChange={(next) =>
                  set(next === "inherit" ? { kind: "inherit" } : { kind: "own" })
                }
              />
            }
          />
        </SettingsGroup>
      ) : null}
      <SettingsGroup
        className="decisions-overview-section"
        aria-label="Decision helper"
        footnote={
          saving.failure ? (
            <span role="status" data-decisions-helper-failure={saving.failure}>
              {helperSaveWords[saving.failure]}
            </span>
          ) : undefined
        }
      >
        <Line {...line("asks")} label="New asks" value={asksWords(settings)}>
          {toggle("screen")}
          {settings.screen ? toggle("sendBack") : null}
        </Line>
        <Line {...line("easy")} label="Easy-to-undo choices" value={easyWords(settings)}>
          <SettingsRow
            label="Who picks"
            detail={
              suggestsHelperAnswers(settings, insights.totals) ? (
                <>
                  {easyDetail(settings)}{" "}
                  <span data-decisions-helper-suggests="">
                    The helper guessed{" "}
                    {agreementCount(insights.totals.guessed, insights.totals.predicted)}.
                    It could answer these for you.
                  </span>
                </>
              ) : (
                easyDetail(settings)
              )
            }
            control={
              <ChoiceMenu
                label="Who picks"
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
              label="Wait"
              detail="Counted from when the ask is shown."
              control={
                <ChoiceMenu
                  label="Wait"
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
        </Line>
        <Line
          {...line("learning")}
          label="Learning from you"
          value={learningWords(settings)}
        >
          {toggle("askWhy")}
          {toggle("ruleQuestions")}
        </Line>
        {models.length > 0 || settings.model ? (
          <Line {...line("model")} label="Model" value={modelName ?? "Default"}>
            <SettingsRow
              label="Helper model"
              detail={
                modelName ? undefined : "Uses Nessa's default until you choose one."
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
          </Line>
        ) : null}
      </SettingsGroup>
      {projectName === undefined ? <NotesSection insights={insights} /> : null}
      <RulesLine insights={insights} />
    </div>
  )
}

function NotesSection({ insights }: { insights: DecisionInsights }) {
  const source = useInsightsSource()
  const saving = useSaving<Exclude<ForgetAnswer, "done">>()
  const channels = useWorkspaceSelector(selectChannels)
  const line = useRef<HTMLDivElement>(null)
  const [open, setOpen] = useState(false)
  const focus = useRemovalFocus(
    insights.notes.map((note) => note.id),
    (at) =>
      nearest("[data-decisions-note-delete]", at) ??
      line.current?.querySelector<HTMLElement>("button") ??
      line.current,
  )
  if (!source) return null
  const projectOf = (note: HelperNote) =>
    insights.projects.find((each) => each.projectId === note.projectId)?.name ??
    channels.find((each) => each.id === note.projectId)?.name
  const count = insights.notes.length
  return (
    <div ref={line} tabIndex={-1} className="decisions-helper-notes">
      <SettingsGroup>
        <Line
          part="notes"
          label="What it knows about how you decide"
          value={count === 0 ? "Nothing yet" : count === 1 ? "1 note" : `${count} notes`}
          open={open && count > 0}
          fixed={count === 0}
          onToggle={() => setOpen(!open)}
        >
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
          {insights.notesTruncated ? (
            <p className="decisions-overview-faint" data-decisions-notes-truncated="">
              Showing the latest {insights.notes.length} notes.
            </p>
          ) : null}
        </Line>
      </SettingsGroup>
      {saving.failure ? (
        <p className="decisions-overview-quiet" role="status">
          {noteWords[saving.failure]}
        </p>
      ) : null}
    </div>
  )
}

const RULE_LENGTH = 240

function RulesLine({ insights }: { insights: DecisionInsights }) {
  const source = useInsightsSource()
  const saving = useSaving()
  const [open, setOpen] = useState(false)
  const [picked, setPicked] = useState<string>()
  const [text, setText] = useState("")
  const input = useRef<HTMLInputElement>(null)
  const projects = insights.projects.filter((each) => !isDefaultChannel(each.projectId))
  const target = insights.projectId ?? picked
  const { rules, truncated, failed, retry } = useProjectRulesRead(target)
  const focus = useRemovalFocus(
    rules?.map((rule) => rule.id) ?? [],
    (at) => nearest("[data-decisions-helper-rules] li button", at) ?? input.current,
  )
  if (!source || (insights.projectId !== null && isDefaultChannel(insights.projectId)))
    return null
  const count =
    insights.projectId !== null && rules !== undefined && !truncated
      ? rules.length
      : insights.totals.rules
  const change = (next: RuleChange, after?: () => void) => {
    if (target !== undefined) saving.run(source.changeRule(target, next), after)
  }
  const none = insights.projectId === null && projects.length === 0
  return (
    <SettingsGroup>
      <Line
        part="rules"
        label="Rules you want followed"
        value={
          none
            ? "No projects yet"
            : count === 0
              ? "None yet"
              : count === 1
                ? "1 rule"
                : `${count} rules`
        }
        open={open && !none}
        fixed={none}
        onToggle={() => setOpen(!open)}
      >
        <form
          className="decisions-helper-rule-add"
          onSubmit={(event) => {
            event.preventDefault()
            const words = text.trim()
            if (words && !saving.busy)
              change({ kind: "confirm", text: words }, () => {
                setText("")
                input.current?.focus()
              })
          }}
        >
          <Input
            ref={input}
            className="decisions-overview-input"
            aria-label="New rule"
            placeholder="Never ship on Fridays"
            maxLength={RULE_LENGTH}
            value={text}
            readOnly={saving.busy}
            data-decisions-rule-text=""
            onChange={(event) => setText(event.target.value)}
          />
          {insights.projectId === null ? (
            <ChoiceMenu
              label="Project"
              value={picked}
              placeholder="Choose project"
              options={projects.map((each) => ({ id: each.projectId, label: each.name }))}
              disabled={saving.busy}
              data-decisions-rule-project=""
              onChange={setPicked}
            />
          ) : null}
          <Button
            type="submit"
            size="28"
            disabled={saving.busy || target === undefined || !text.trim()}
            data-decisions-rule-add=""
          >
            Add
          </Button>
        </form>
        <p className="decisions-helper-rule-note">
          The helper and every agent in the project read these before asking you.
        </p>
        {saving.failure ? (
          <p
            className="decisions-helper-rule-note"
            role="status"
            data-decisions-rule-failure={saving.failure}
          >
            {ruleSaveWords[saving.failure]}
          </p>
        ) : null}
        {target === undefined ? null : rules === undefined ? (
          <p className="decisions-helper-rule-note" role="status">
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
        ) : (
          <>
            <ul className="decisions-overview-list" data-decisions-helper-rules="">
              {rules.map((rule) => (
                <li key={rule.id} {...focus(rule.id)}>
                  <span className="decisions-overview-item">
                    <span>{rule.text}</span>
                    <span className="decisions-overview-faint">{rule.source}</span>
                  </span>
                  <Button
                    variant="plain"
                    size="28"
                    disabled={saving.busy}
                    aria-label={`Retire: ${rule.text}`}
                    onClick={() =>
                      change({ kind: "retire", ruleId: rule.id, baseRev: rule.rev })
                    }
                  >
                    Retire
                  </Button>
                </li>
              ))}
            </ul>
            {truncated ? (
              <p className="decisions-helper-rule-note">Some rules could not be shown.</p>
            ) : null}
          </>
        )}
      </Line>
    </SettingsGroup>
  )
}
