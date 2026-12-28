import type {
  WorkflowForm,
  WorkflowMissing,
  WorkflowRunStep,
  WorkflowRunSummary,
  WorkflowStep,
  WorkflowStepFailure,
} from "@nessa/client"

import { stepOf } from "./form"
import { inOrder } from "./map"
import type { Writing } from "./writing"

export interface Part {
  readonly text: string
  readonly stepId?: string
}

function tidy(text: string): string {
  return text
    .trim()
    .replace(/^if\s+/i, "")
    .replace(/[.?!]+$/, "")
}

function lowered(text: string): string {
  return /^(I\b|[A-Z]{2})/.test(text)
    ? text
    : text.charAt(0).toLowerCase() + text.slice(1)
}

function capital(text: string): string {
  return text.charAt(0).toUpperCase() + text.slice(1)
}

export function label(step: WorkflowStep): string {
  if (step.kind !== "if") return step.name
  const says = tidy(step.text ?? "")
  if (says) return `${capital(says)}?`
  return step.code?.trim() ? "Your script says yes?" : "If…"
}

function said(step: WorkflowStep): string {
  if (step.kind === "if") {
    const says = lowered(tidy(step.text ?? ""))
    return says || (step.code?.trim() ? "your script says yes" : "something is true")
  }
  if (step.kind === "ask") return `ask me: ${tidy(step.text ?? "") || step.name}?`
  return lowered(step.name)
}

function leadIn(form: WorkflowForm, step: WorkflowStep): string {
  const [link, ...others] = form.links.filter(({ to }) => to === step.stepId)
  const from = link && stepOf(form, link.from)
  if (link && others.length > 0) {
    const reasons = [link, ...others].map(({ from, when }) => {
      const before = stepOf(form, from)
      if (before?.kind === "ask" && when) return `I say ${when}`
      return before?.kind === "if" && when === "yes" ? said(before) : undefined
    })
    return reasons.includes(undefined) ? "Then " : `If ${reasons.join(" or ")}, `
  }
  if (!from) return "Not connected yet: "
  if (link.when === undefined) return from.kind === "start" ? "First, " : "Then "
  if (from.kind === "ask") return `If I say ${link.when}, `
  return link.when === "yes" ? `If ${said(from)}, ` : "If not, "
}

export function sentences(
  form: WorkflowForm,
  itself?: string,
): readonly (readonly Part[])[] {
  return inOrder(form).flatMap((stepId) => {
    const step = stepOf(form, stepId)
    if (!step) return []
    if (step.kind === "start")
      return [
        itself === undefined
          ? [
              { text: "When " },
              { text: "you press Run", stepId },
              { text: ", begin here." },
            ]
          : [{ text: itself, stepId }, { text: ", begin here." }],
      ]
    const does = step.kind === "if" ? "check if " : ""
    const end = step.kind === "ask" ? "" : "."
    return [
      [{ text: leadIn(form, step) + does }, { text: said(step), stepId }, { text: end }],
    ]
  })
}

const missing: Readonly<Record<WorkflowMissing, string>> = {
  nothing_after_start: "Nothing happens after the start",
  nothing_leads_here: "Nothing leads here",
  no_script: "The script isn't written yet",
  no_words: "It doesn't say what to do",
  yes_leads_nowhere: "Yes doesn't lead anywhere yet",
  no_leads_nowhere: "No doesn't lead anywhere yet",
}

export function missingWords(what: WorkflowMissing): string {
  return missing[what]
}

const failures: Readonly<Record<WorkflowStepFailure, string>> = {
  script_threw: "The script stopped with an error.",
  script_too_slow: "The script took too long.",
  script_too_big: "The script needed too much memory.",
  not_json: "The script gave something that can't be passed on.",
  not_yes_or_no: "The check has to say true or false.",
  gave_too_much: "It gave back more than the next steps can take.",
  scripts_unavailable: "Scripts can't run right now.",
  agent_unavailable: "The agent couldn't start.",
  agent_failed: "The agent didn't finish.",
  broken: "Something went wrong inside Nessa.",
}

const reasons: Readonly<Record<string, string>> = {
  session_deleted: "Its chat was deleted while the agent worked.",
  message_too_large: "What it should do is too long for one message to an agent.",
}

export function failureWords(step: WorkflowRunStep): string {
  const { reason } = step
  if (reason !== undefined && Object.hasOwn(reasons, reason)) return reasons[reason] ?? ""
  return step.failure ? failures[step.failure] : "It didn't work."
}

function shown(value: unknown): string {
  if (value === null || value === undefined) return "Nothing"
  if (typeof value === "string") return value
  if (typeof value === "boolean") return value ? "Yes" : "No"
  if (Array.isArray(value)) return value.map(shown).join(", ") || "Nothing"
  if (typeof value === "object")
    return Object.entries(value)
      .map(([name, each]) => `${name}: ${shown(each)}`)
      .join(", ")
  return String(value)
}

function mended(json: string): unknown {
  let closers = ""
  let inText = false
  let isValue = false
  let whole: string | undefined
  for (let at = 0; at < json.length; at += 1) {
    const letter = json[at] ?? ""
    if (inText) {
      if (letter === "\\") at += 1
      else if (letter === '"') inText = false
      continue
    }
    if (letter === '"') inText = true
    else if (letter === ":") isValue = true
    else if (letter === "{" || letter === "[") {
      closers = (letter === "{" ? "}" : "]") + closers
      whole = json.slice(0, at + 1) + closers
      isValue = letter === "["
    } else if (letter === "}" || letter === "]") {
      closers = closers.slice(1)
      whole = json.slice(0, at + 1) + closers
    } else if (letter === ",") {
      whole = json.slice(0, at) + closers
      isValue = closers.startsWith("]")
    }
  }
  if (inText && isValue) whole = `${json.replace(/\\(u[0-9a-f]{0,3})?$/i, "")}"${closers}`
  return whole === undefined ? undefined : JSON.parse(whole)
}

function cutWords(json: string): string {
  try {
    const value = mended(json)
    if (value !== undefined) return `${shown(value)}…`
  } catch {
    return "…"
  }
  return `${json}…`
}

export function gaveRows(
  json: string | undefined,
): readonly (readonly [string, string])[] | undefined {
  try {
    const value: unknown = JSON.parse(json ?? "null")
    if (typeof value !== "object" || value === null || Array.isArray(value))
      return undefined
    const rows = Object.entries(value).map(([name, each]) => [name, shown(each)] as const)
    return rows.length > 0 ? rows : undefined
  } catch {
    return undefined
  }
}

const doing: Readonly<Record<WorkflowRunStep["standing"], string>> = {
  next: "not yet",
  now: "working",
  asking: "your turn",
  done: "done",
  passed_by: "not needed",
  failed: "didn't work",
  cut_off: "stopped",
}

export function spoken(
  step: WorkflowStep,
  seen: WorkflowRunStep | undefined,
  name = label(step),
): string {
  return seen ? `${name}, ${doing[seen.standing]}` : name
}

export function gaveWords(json: string | undefined): string {
  if (json === undefined) return ""
  try {
    return shown(JSON.parse(json))
  } catch {
    if (!json.startsWith('"')) return cutWords(json)
    const cut = json
      .replace(/\\?$/, "")
      .replace(/^"/, "")
      .replace(/\\n/g, "\n")
      .replace(/\\"/g, '"')
    return `${cut}…`
  }
}

export function stepNote(step: WorkflowStep, seen: WorkflowRunStep | undefined): string {
  switch (seen?.standing) {
    case "asking":
      return "Your turn"
    case "failed":
      return "Didn't work"
    case "cut_off":
      return "Stopped"
    case "done":
      if (step.kind === "ask") return seen.way === "yes" ? "You said yes" : "You said no"
      if (step.kind === "if") return seen.way === "yes" ? "Yes" : "No"
      return step.kind === "start" || step.kind === "stop"
        ? ""
        : gaveWords(seen.gave).replace(/\s+/g, " ")
    default:
      return ""
  }
}

const standings: Readonly<Record<WorkflowRunSummary["standing"], string>> = {
  running: "Running",
  stopping: "Stopping",
  done: "All done",
  failed: "Didn't finish",
  stopped: "Stopped",
}

export function runWords(run: Pick<WorkflowRunSummary, "standing">): string {
  return standings[run.standing]
}

const writings: Readonly<Record<Writing["standing"], string>> = {
  asking: "Asking an agent",
  writing: "An agent is writing this. The steps appear as it saves them.",
  waiting: "The agent needs you in its chat.",
  done: "The agent is done.",
  stopped: "The agent stopped before it was done.",
  earlier: "An agent worked on this before.",
}

export function writingWords({ standing, said }: Writing): string {
  return said || writings[standing]
}

const refusals: Readonly<Record<string, string>> = {
  not_allowed: "Workflows isn't allowed to do this. Turn it on in Settings › Plugins.",
  workflow_session_refused:
    "A step asks in a chat that Workflows can't write in. Undo this, or ask for it in that chat.",
  workflow_not_found: "This workflow was deleted.",
  workflow_run_not_found: "This run was deleted.",
  workflow_invalid:
    "This change can't be saved. A text in it is too long, or there are too many steps.",
  workflow_unfinished: "A few things are missing before this can run.",
  workflow_running: "Stop its run before you delete it.",
  workflow_limit_reached:
    "There is no room for more workflows. Delete one you don't need.",
  workflow_run_limit_reached: "Too many runs are going. Try again when one ends.",
  workflow_run_ended: "This run has already ended.",
  workflow_run_not_failed: "Only a run that didn't finish can be tried again.",
  workflow_not_asked: "It isn't your turn yet.",
  workflow_answered: "This was already answered.",
  revision_moved: "This was changed in another window. You now see the newest.",
  message_too_long: "That is too long for one message. Make it shorter.",
  unavailable: "Nessa isn't ready. Try again.",
}

export function refusalWords(code: string | undefined): string {
  const words = code !== undefined && Object.hasOwn(refusals, code) && refusals[code]
  return words || "Something went wrong. Try again."
}
