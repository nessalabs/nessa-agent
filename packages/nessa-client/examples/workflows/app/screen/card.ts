import type { WorkflowRunSummary, WorkflowStep } from "@nessa/client"

import type { Desk } from "../desk"
import { START, stepOf, withStep, withoutStep } from "../model/form"
import { askingStep, givenTo, seenStep } from "../model/run"
import { failureWords, gaveRows, gaveWords, label, runWords } from "../model/words"
import { startsMark } from "../model/when"
import { button, icon, iconButton, make } from "./make"
import { aheadPart, here, startsPart, stays } from "./starts"

export interface CardParts {
  readonly desk: Desk
  readonly close: () => void
  readonly input: Map<string, string>
  readonly dropped: () => void
  readonly openChat: (sessionId: string) => Promise<unknown>
}

const hasChat = (seen: ReturnType<typeof seenStep>) =>
  seen?.sessionId !== undefined && seen.reason !== "session_deleted"

const asks = {
  agent: "Say what it should do, in your own words",
  ask: "What do you want to be asked?",
} as const

function gaveNode(json: string | undefined): HTMLElement {
  const rows = gaveRows(json)
  if (!rows) return make("blockquote", {}, gaveWords(json))
  const lines = rows.map(([name, value]) =>
    make("div", {}, make("dt", {}, name), make("dd", {}, value)),
  )
  return make("dl", {}, ...lines)
}

function runTime({ startedAtMs, dueAtMs }: WorkflowRunSummary): string {
  const time = new Date(startedAtMs).toLocaleString(undefined, {
    weekday: "short",
    hour: "numeric",
    minute: "2-digit",
  })
  return dueAtMs === undefined ? time : `${time}, by itself`
}

function field(
  desk: Desk,
  step: WorkflowStep,
  part: "name" | "text",
  {
    multiline,
    hint,
    title,
  }: {
    readonly multiline: boolean
    readonly hint: string
    readonly title: (text: string) => void
  },
): HTMLElement {
  const made = multiline ? make("textarea", { rows: 3 }) : make("input", { type: "text" })
  made.value = step[part] ?? ""
  made.placeholder = hint
  made.maxLength = part === "name" ? 80 : 4000
  made.setAttribute("aria-label", part === "name" ? "Name" : hint)
  made.addEventListener("input", () => {
    const { opened } = desk.state()
    if (!opened) return
    const text = part === "name" ? made.value.trim() || "Step" : made.value
    desk.edit(
      withStep(opened.form, step.stepId, { [part]: text }),
      `${step.stepId} ${part}`,
    )
    title(text)
  })
  made.addEventListener("blur", () => desk.endEdit())
  return made
}

function clamped(text: string) {
  const words = make("p", { className: "clamped" }, text)
  const more = button(
    "Show all",
    () => {
      const isShort = words.classList.toggle("clamped")
      more.textContent = isShort ? "Show all" : "Show less"
    },
    "more",
  )
  new ResizeObserver(() => {
    if (!words.classList.contains("clamped")) return
    more.hidden = words.scrollHeight <= words.clientHeight
  }).observe(words)
  return [words, more]
}

function twice(text: string, sure: string, act: () => void): HTMLButtonElement {
  let ready = false
  const made = button(text, () => {
    if (ready) return act()
    ready = true
    made.textContent = sure
  })
  made.addEventListener("blur", () => {
    ready = false
    made.textContent = text
  })
  return made
}

export function fillCard(card: HTMLElement, stepId: string, parts: CardParts): void {
  const { desk } = parts
  const { opened, watched, mode, runs } = desk.state()
  const form = mode === "watch" && watched ? watched.form : opened?.form
  const step = form && stepOf(form, stepId)
  if (!opened || !step) return parts.close()
  const run = mode === "watch" ? watched?.run : undefined
  const seen = seenStep(run, stepId)
  const asksThis = mode === "watch" && step.kind === "ask" ? step.text?.trim() : ""
  const heading = make("h2", { textContent: asksThis || label(step) })
  const picture = make("span", { className: `picture ${step.kind}` }, icon(step.kind))
  if (step.kind === "start")
    stays(heading, desk, () => {
      const starts = desk.state().opened?.form.starts
      heading.textContent = starts ? startsMark(starts, here()).title : label(step)
      picture.replaceChildren(icon(starts ? "clock" : "start"))
    })
  const put: Node[] = [
    make(
      "div",
      { className: "head" },
      picture,
      heading,
      iconButton("close", "Close", parts.close),
    ),
  ]
  const says = (text: string) => put.push(make("p", {}, text))
  const actions = (...made: readonly HTMLElement[]) =>
    put.push(make("div", { className: "actions" }, ...made))

  if (step.kind === "start") {
    if (mode === "build") {
      const name = make("input", {
        value: opened.form.name,
        maxLength: 80,
        label: "Name of this workflow",
      })
      name.addEventListener("input", () => {
        const now = desk.state().opened
        if (now)
          desk.edit(
            { ...now.form, name: name.value.trim() || "Workflow" },
            "workflow name",
          )
      })
      name.addEventListener("blur", () => desk.endEdit())
      put.push(startsPart(desk), aheadPart(desk))
      put.push(make("p", { className: "part" }, "The workflow's name"), name)
      actions(
        twice("Delete this workflow", "Press again to delete it", () => {
          parts.close()
          void desk.remove()
        }),
      )
    } else {
      put.push(aheadPart(desk))
      const input = make("textarea", {
        rows: 2,
        value: parts.input.get(opened.workflowId) ?? "",
        placeholder: "Leave it empty, or write what this run is about",
        label: "What the next run starts with",
        maxLength: 4000,
      })
      input.addEventListener("input", () => {
        parts.input.set(opened.workflowId, input.value)
      })
      if (seen?.gave !== undefined && seen.gave !== "null") put.push(gaveNode(seen.gave))
      says("What should the next run start with?")
      put.push(input)
      if (runs.length > 0) {
        says("Earlier runs")
        const list = make("div", { className: "options" })
        for (const each of runs.slice(0, 6)) {
          const pressed = each.runId === run?.runId
          const made = button("", () => void desk.lookAt(each.runId), "")
          made.setAttribute("aria-pressed", String(pressed))
          made.append(make("span", {}, runTime(each)), make("span", {}, runWords(each)))
          list.append(made)
        }
        put.push(list)
      }
    }
    card.replaceChildren(...put)
    return
  }

  if (mode === "build") {
    const title = (text: string) => {
      heading.textContent = text
    }
    put.push(field(desk, step, "name", { multiline: false, hint: "Name", title }))
    if (step.kind === "agent" || step.kind === "ask")
      put.push(
        field(desk, step, "text", {
          multiline: true,
          hint: asks[step.kind],
          title: () => undefined,
        }),
      )
    if (step.sessionId !== undefined) says("It asks in a chat that is already there.")
    if (step.kind === "script")
      says("What it does is written in the script. Open it with Script.")
    if (step.kind === "stop") says("This way ends here, on purpose.")
    if (stepId !== START)
      actions(
        button("Remove this step", () => {
          const now = desk.state().opened
          if (now) desk.edit(withoutStep(now.form, stepId))
          parts.dropped()
        }),
      )
    card.replaceChildren(...put)
    return
  }

  if (askingStep(run) !== undefined && seen?.standing === "asking") {
    if (!asksThis) says("It stopped here so you can choose which way it goes.")
    for (const each of givenTo(form, run, stepId)) put.push(gaveNode(each.gave))
    const answer = (yes: boolean) => () => {
      parts.close()
      void desk.answer(stepId, yes)
    }
    actions(button("No", answer(false)), button("Yes", answer(true), "btn go"))
    card.replaceChildren(...put)
    return
  }

  switch (seen?.standing) {
    case "done": {
      if (step.kind === "ask") says(`You said ${seen.way ?? "yes"}.`)
      else if (step.kind === "if")
        says(`It checked, and went the “${seen.way ?? "yes"}” way.`)
      else if (step.kind === "stop") says("It ended here.")
      else {
        const gave = gaveNode(seen.gave)
        put.push(gave)
        if (run && gave.textContent?.endsWith("…")) {
          const more = button("Show all of it", () => {
            void desk.whole(run.runId, stepId).then((json) => {
              if (json === undefined) return
              gave.replaceWith(gaveNode(json))
              more.remove()
            })
          })
          actions(more)
        }
      }
      break
    }
    case "now":
      says("Working on it now.")
      break
    case "failed":
      put.push(make("p", { className: "bad" }, failureWords(seen)))
      if (seen.reason && step.kind !== "agent")
        put.push(make("blockquote", {}, seen.reason))
      break
    case "cut_off":
      says("It was stopped before it finished.")
      break
    case "passed_by":
      says("It wasn't needed this time.")
      break
    default:
      says(
        run === undefined
          ? "Press Run to see it work."
          : step.kind === "ask"
            ? "It will stop here and ask you."
            : "Its turn hasn't come yet.",
      )
  }
  const told =
    step.kind === "agent" && step.text && seen?.standing !== "failed"
      ? clamped(step.text)
      : undefined
  if (told) put.push(...told)
  if (step.kind === "agent" && seen?.sessionId !== undefined && hasChat(seen)) {
    const { sessionId } = seen
    const chat = button("Open its chat", () => {
      parts.openChat(sessionId).catch(() => {
        chat.replaceWith(
          make(
            "p",
            {},
            "Its chat is not one of Workflows. Look for it in your chats, archived ones too.",
          ),
        )
      })
    })
    actions(chat)
  }
  card.replaceChildren(...put)
}
