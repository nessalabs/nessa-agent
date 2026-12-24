import type { AgentDescription, AgentsListDetailsResult } from "@nessa/client/internal"
import type { LingerView } from "./linger"

/** First-run setup: which agent runs a conversation, and how far setup has got.
 *
 * This is the panel's own chrome state, not product state: it decides what the
 * window shows before a conversation exists. The choice made here is what the
 * panel later starts conversations on — the host records it on the way out of
 * setup and the panel reads it back — so this module decides which agent runs,
 * and says nothing about whether that agent is working. Readiness is the
 * gateway's answer, asked for separately and never inferred from a choice.
 */

/** An agent Nessa can be set up against: a name the gateway described. */
export type AgentId = string

/**
 * What stands between an agent and running, as its runtime reports it.
 *
 * Only `ready` may be chosen. The rest are shown rather than hidden, because an
 * agent missing from the list is a question — "where is Claude?" — and an agent
 * listed with a reason is an answer. That only holds while the reasons stay
 * distinct: "Nessa has no adapter for this" and "nobody answered" are different
 * facts and a person can act on only one of them.
 */
export type AgentReadiness =
  /** Installed, signed in, and able to start. */
  | "ready"
  /** Installed, but nothing here is signed in to it. */
  | "needs-authentication"
  /** Nothing to sign in to: the agent's own runtime is not on this machine. */
  | "not-installed"
  /** The agent is one Nessa supports, and this installation of Nessa was not
   * set up to run it. Apart from `not-installed` because installing the agent
   * would change nothing: it may already be on the machine. */
  | "not-configured"
  | "unverified"
  /** Nessa has no adapter for this agent at all. The one reason that will not
   * change by doing anything on this machine. */
  | "not-supported"
  /** Nobody has answered for it — it has not been asked yet, the gateway could
   * not be reached, or it said something this build cannot read. Never a
   * negative answer about the agent itself. */
  | "unknown"

/** Why nothing is known about any agent, when the ask itself failed. */
export type AgentReadinessFailure =
  /** Nothing usable came back: the gateway is not running, or refused. */
  | "unreachable"
  /** Something came back in a shape this build cannot read. */
  | "unreadable"

/** What each agent's runtime reports. Absent for an agent not yet asked about. */
export type AgentReadinessReport = Readonly<Partial<Record<AgentId, AgentReadiness>>>

/** What the panel knows about one listed agent. */
export interface AgentChoice {
  id: AgentId
  /** Product name, as a person would say it. */
  name: string
  /** Every agent the gateway describes has an adapter in its build. An id
   * nobody described has no choice at all, which `agentReadiness` reports as
   * `not-supported`. */
  supported: boolean
  /** Whether first-run setup offers it. An agent can run here and still not be
   * one setup puts in front of somebody new. */
  offeredAtSetup: boolean
  /** Every fact the gateway gave for it. */
  description: AgentDescription
}

export interface DescribedStamp {
  readonly gatewayEpoch: string
  readonly snapshotId: number
}

export function supersedes(
  held: DescribedStamp | undefined,
  next: DescribedStamp,
): boolean {
  return (
    held === undefined ||
    next.gatewayEpoch !== held.gatewayEpoch ||
    next.snapshotId >= held.snapshotId
  )
}

/**
 * Keep the gateway's description of every agent its build knows, in its order.
 *
 * The gateway is the one authority for which agents exist and what each one
 * needs; the panel keeps only the newest answer it was given.
 */
export interface AgentDescriptions {
  learn(answer: AgentsListDetailsResult): void
  choices(): readonly AgentChoice[]
  stamp(): DescribedStamp | undefined
  atOrAfter(stamp: DescribedStamp): boolean
  subscribe(watcher: () => void): () => void
  subscribeStamp(watcher: () => void): () => void
}

export function createAgentDescriptions(): AgentDescriptions {
  let described: readonly AgentChoice[] = Object.freeze([])
  let describedAt: DescribedStamp | undefined
  const watchers = new Set<() => void>()
  const stampWatchers = new Set<() => void>()
  const watch = (all: Set<() => void>) => (watcher: () => void) => {
    all.add(watcher)
    return () => {
      all.delete(watcher)
    }
  }
  return {
    learn(answer) {
      if (!supersedes(describedAt, answer)) return
      describedAt = { gatewayEpoch: answer.gatewayEpoch, snapshotId: answer.snapshotId }
      if (!sameDescriptions(described, answer)) {
        described = choicesFrom(answer)
        for (const watcher of watchers) watcher()
      }
      for (const watcher of stampWatchers) watcher()
    },
    choices: () => described,
    stamp: () => describedAt,
    atOrAfter: (stamp) =>
      describedAt !== undefined &&
      describedAt.gatewayEpoch === stamp.gatewayEpoch &&
      supersedes(stamp, describedAt),
    subscribe: watch(watchers),
    subscribeStamp: watch(stampWatchers),
  }
}

function choicesFrom(answer: AgentsListDetailsResult): readonly AgentChoice[] {
  return Object.freeze(
    answer.items.map((description) =>
      Object.freeze({
        id: description.name,
        name: description.displayName,
        supported: true,
        offeredAtSetup: description.offeredAtSetup,
        description,
      }),
    ),
  )
}

function sameDescriptions(
  held: readonly AgentChoice[],
  answer: AgentsListDetailsResult,
): boolean {
  return (
    held.length === answer.items.length &&
    JSON.stringify(held.map((choice) => choice.description)) ===
      JSON.stringify(answer.items)
  )
}

export const windowAgents: AgentDescriptions = createAgentDescriptions()

export const learnAgents = windowAgents.learn

/** Be told each time the description changes. Returns the way to stop. */
export const subscribeAgents = windowAgents.subscribe

/** The described agents, in the gateway's order. Empty until it answered. */
export const agentChoices = windowAgents.choices

/** The agents first-run setup lists, in the same order. */
export function setupAgents(): readonly AgentChoice[] {
  return agentChoices().filter((choice) => choice.offeredAtSetup)
}

export function teamProfileAgents(): readonly AgentId[] {
  return agentChoices()
    .filter((choice) => choice.description.runsTeamProfiles)
    .map((choice) => choice.id)
}

/** The agent whose models the catalog lists under `provider`. */
export function agentForCatalogProvider(provider: string): AgentId | undefined {
  return agentChoices().find((choice) => choice.description.catalogProvider === provider)
    ?.id
}

/** Ordered first-run steps. `done` means the panel shows the conversation.
 *
 * Linux may ask about linger after the shortcut. That question is a host read,
 * not a second lesson: a host that answers `not-applicable` never shows it, and
 * finishing from the shortcut is still a completed setup. */
export type OnboardingStep = "welcome" | "agent" | "summon" | "linger" | "done"

/**
 * How setup stopped being on screen.
 *
 * Both ways of leaving land on `done`, and they are not the same act: one is
 * somebody having chosen, the other is somebody having left — Escape, the
 * corner mark, or a click on the dimmed screen behind a window that covers the
 * whole display. Everything downstream that treats "done forever" differently
 * from "done for now" reads this, rather than inferring it from which callback
 * a surface happened to run.
 */
export type OnboardingOutcome =
  /** Setup was finished from the last step. */
  | "completed"
  /** Setup was left without finishing it. */
  | "dismissed"

/** What the panel is showing during first run. */
export interface OnboardingState {
  step: OnboardingStep
  /**
   * How `done` was reached. Absent on every other step, and absent on a `done`
   * state that predates this record — which is read as "not a completion",
   * because the one thing this decides is whether to write setup off for good.
   */
  outcome?: OnboardingOutcome
  /** The agent picked so far, if any. Never an unavailable one. */
  agent?: AgentId
  /**
   * What the panel is doing now, as the host reported it — not a count of
   * presses. The two can disagree: the panel may already be on screen when the
   * step is reached, and then the first press hides it. A model that counted
   * would say "shown" while the sound, the panel and the copy all said
   * otherwise. Undefined means nothing has been reported yet.
   */
  summon?: "shown" | "hidden"
  /**
   * Whether the shortcut has been seen to put the panel away.
   *
   * That is the half of the toggle the step exists to teach: someone who only
   * ever sees it summon has been taught how to put Nessa on screen and not how
   * to get rid of it. Once taught it stays taught — a later press must not take
   * the way on back off the screen.
   */
  summonTaught?: boolean
  /**
   * What each agent's runtime reported when it was asked. Absent until it has
   * been: nothing is choosable before the answer arrives, because offering an
   * agent and then finding out it cannot run is the failure this exists to
   * avoid.
   */
  readiness?: AgentReadinessReport
  /**
   * Why the ask failed, when it did. Kept apart from the report so "we could
   * not find out" is never shown as a fact about an agent.
   */
  readinessFailure?: AgentReadinessFailure
  /**
   * What the host last reported about linger. Present only on the linger step.
   * The screen says this and does not derive a claim of its own.
   */
  linger?: LingerView
}

/** The state a panel with no completed setup starts from. */
export function beginOnboarding(): OnboardingState {
  return { step: "welcome" }
}

/** Look up a listed agent. Unknown identities have no choice to return. */
export function agentChoice(id: AgentId): AgentChoice | undefined {
  return agentChoices().find((choice) => choice.id === id)
}

/**
 * Apply a newly arrived answer, and drop a selection it has just invalidated.
 *
 * The runtimes can be asked more than once — the picker offers it, and reaching
 * the picker does it — so an answer can arrive that contradicts the one a choice
 * was made against. While the picker is still up, a choice the newest answer
 * says cannot run is not kept: leaving it ticked, with Continue still lit, is
 * the panel promising an agent it has just been told is not there.
 *
 * Welcome holds the choice too once somebody has gone back to it, and the
 * picker is the next thing it shows, so the same rule applies there.
 *
 * Past the picker the choice is not silently unmade. Setup has moved on, and
 * quietly emptying a decision behind someone on a step that says nothing about
 * agents would be a worse lie than the stale tick.
 */
function withAnswer(
  state: OnboardingState,
  readiness: AgentReadinessReport | undefined,
  readinessFailure: AgentReadinessFailure | undefined,
): OnboardingState {
  return keepChoosable({ ...state, readiness, readinessFailure })
}

/** On welcome and the picker, a held agent is one that can run, or none: the
 * picker must never come up with an agent ticked and Continue lit that the
 * newest answer says is not there. */
function keepChoosable(state: OnboardingState): OnboardingState {
  if ((state.step !== "agent" && state.step !== "welcome") || !state.agent) return state
  return isChoosable(state, state.agent) ? state : { ...state, agent: undefined }
}

/** Record what the runtimes reported. A report also clears any earlier failure:
 * the question has now been answered. */
export function recordReadiness(
  state: OnboardingState,
  readiness: AgentReadinessReport,
): OnboardingState {
  return withAnswer(state, readiness, undefined)
}

/** Record that nobody answered, and why. The report is dropped rather than
 * kept: a stale "ready" from an earlier ask is not evidence that an agent whose
 * gateway has since gone away can still start. */
export function recordReadinessFailure(
  state: OnboardingState,
  reason: AgentReadinessFailure,
): OnboardingState {
  return withAnswer(state, undefined, reason)
}

/** Forget an answer while the managed gateway is not ready to stand behind it. */
export function clearReadiness(state: OnboardingState): OnboardingState {
  return withAnswer(state, undefined, undefined)
}

/** What an agent's runtime reported.
 *
 * `not-supported` is a real negative answer and belongs to the listing, not to
 * any runtime. `unknown` is the absence of an answer — not asked yet, or asked
 * and not answered — and an agent is never offered on the strength of it. */
export function agentReadiness(state: OnboardingState, id: AgentId): AgentReadiness {
  if (!agentChoice(id)?.supported) return "not-supported"
  return state.readiness?.[id] ?? "unknown"
}

/** Whether an agent may be picked: its adapter exists, it is installed, and
 * something here is signed in to it. */
export function isChoosable(state: OnboardingState, id: AgentId): boolean {
  return agentReadiness(state, id) === "ready"
}

/** Move from the welcome step to the agent picker. Other steps do not move. */
export function startAgentChoice(state: OnboardingState): OnboardingState {
  return state.step === "welcome" ? { ...state, step: "agent" } : state
}

/** Record a selected agent. An unavailable or unknown agent, or one setup does
 * not offer, is not selectable, so the state is returned unchanged rather than
 * storing a choice the runtime cannot honour. */
export function chooseAgent(state: OnboardingState, id: AgentId): OnboardingState {
  if (state.step !== "agent" || !agentChoice(id)?.offeredAtSetup) return state
  return isChoosable(state, id) ? { ...state, agent: id } : state
}

/** Move from the picker to the summon step. Only a recorded agent moves on;
 * without one the picker stays on screen. */
export function confirmAgent(state: OnboardingState): OnboardingState {
  if (state.step !== "agent") return state
  return state.agent ? { ...state, step: "summon" } : state
}

/**
 * Record what the summon shortcut just did, as the host reports it.
 *
 * `showing` is the panel's actual visibility after the press, not a count of
 * presses. Counting was wrong in a way nobody could recover from: a panel
 * already on screen when the step is reached is *hidden* by the first press,
 * and the copy, the cue and the keycaps would then each be describing a
 * different panel.
 *
 * Seeing it put the panel away is what the step is for, so that is what is
 * remembered; a later press moves `summon` but cannot un-teach it.
 *
 * Presses outside that step are somebody using their shortcut, not setup, and
 * change nothing.
 */
export function pressSummon(state: OnboardingState, showing: boolean): OnboardingState {
  if (state.step !== "summon") return state
  const summon = showing ? "shown" : "hidden"
  const summonTaught = state.summonTaught === true || !showing
  if (state.summon === summon && state.summonTaught === summonTaught) return state
  return { ...state, summon, summonTaught }
}

/**
 * The step a Back press returns to, or nothing where there is no earlier step.
 *
 * The welcome screen has nothing before it, and `done` is not on screen.
 */
function previousStep(step: OnboardingStep): OnboardingStep | undefined {
  if (step === "agent") return "welcome"
  if (step === "summon") return "agent"
  if (step === "linger") return "summon"
  return undefined
}

/** Whether a Back press would move setup. */
export function canGoBack(state: OnboardingState): boolean {
  return previousStep(state.step) !== undefined
}

/**
 * Go back one step, keeping what was chosen on the way.
 *
 * The agent and the readiness answer stay, so the picker comes back as it was
 * left — the agent only while that answer says it can run, the same rule a new
 * answer is held to. The shortcut lesson starts again from the picker, because coming back
 * to it is asking to see it again. From linger the lesson was already learned
 * — linger is only reached past it — so the way on is there at once. The host's
 * linger report is dropped: it belongs to the step being left, and the step is
 * asked again on the way forward.
 */
export function goBack(state: OnboardingState): OnboardingState {
  const step = previousStep(state.step)
  if (!step) return state
  const { summon: _summon, summonTaught: _taught, linger: _linger, ...kept } = state
  return step === "summon"
    ? { ...kept, step, summonTaught: true }
    : keepChoosable({ ...kept, step })
}

/** Leave setup without finishing it, from any step. Nothing is recorded: an
 * agent chosen on the way out is not a completed setup, and the next run starts
 * over. */
export function dismissOnboarding(state: OnboardingState): OnboardingState {
  return state.step === "done" ? state : { step: "done", outcome: "dismissed" }
}

/**
 * Show the linger step from the shortcut, when the host has something to say.
 *
 * `not-applicable` is a host with no logind API. It stays on the shortcut so
 * finishing there completes setup, the way it does everywhere else.
 */
export function showLinger(state: OnboardingState, view: LingerView): OnboardingState {
  if (state.step !== "summon" || view.shown === "not-applicable") return state
  return {
    step: "linger",
    agent: state.agent,
    readiness: state.readiness,
    readinessFailure: state.readinessFailure,
    linger: view,
  }
}

/** Replace the linger report. A step that is not asking, and a host that says
 * this question does not apply, leave the state as it was. */
export function recordLinger(state: OnboardingState, view: LingerView): OnboardingState {
  if (state.step !== "linger" || view.shown === "not-applicable") return state
  return { ...state, linger: view }
}

/**
 * Finish setup from the shortcut, or from the linger step, keeping the agent.
 *
 * The shortcut lesson is what that step is for; it is not what setup is for.
 * Requiring it to finish made setup impossible to complete for a configuration
 * that registers no summon accelerator, and for anyone who cannot hold a chord
 * — with no way out but abandoning setup, which records nothing and starts over
 * next launch. Whether the lesson landed is in `summonTaught`, and the surface
 * decides what to offer on the strength of it; refusing to finish is not that
 * decision. The lesson does not travel into the finished state — it was about
 * the step, not the setup. Linger, when the host offered it, finishes the same
 * way: the agent is kept and the report is not.
 *
 * The finish is recorded in the state itself. Which of the two ways out was
 * taken decides whether setup is written off for good, and that is a fact about
 * the setup rather than about the order a surface's callbacks ran in.
 */
export function completeOnboarding(state: OnboardingState): OnboardingState {
  if (state.step !== "summon" && state.step !== "linger") return state
  return { step: "done", outcome: "completed", agent: state.agent }
}

/** Whether the panel should show setup instead of the conversation. */
export function isOnboarding(state: OnboardingState): boolean {
  return state.step !== "done"
}

/**
 * Whether setup was finished rather than left.
 *
 * False for every step that is still on screen, and false for a `done` that
 * carries no outcome: without a recorded completion there is nothing to say
 * somebody chose anything, and the cost of guessing wrong is first-run setup
 * buried on a machine where nobody did.
 */
export function isOnboardingCompleted(state: OnboardingState): boolean {
  return state.step === "done" && state.outcome === "completed"
}
