import type { NessaPage, WorkflowMissing } from "@nessa/client"

import { draftItem, type Desk } from "../desk"
import {
  newStep,
  stepOf,
  withLink,
  withPlace,
  withStep,
  withStepAfter,
  withStepOn,
  withoutLink,
  withoutStep,
  whyNoLink,
  type AddedKind,
  type Exit,
} from "../model/form"
import type { Point } from "../model/map"
import { askingStep, isGoing, seenStep, stepsNow } from "../model/run"
import { label, missingWords, refusalWords, runWords, sentences } from "../model/words"
import { aheadWords, startsWords } from "../model/when"
import { fillCard } from "./card"
import { button, drag, icon, iconButton, make, pressable } from "./make"
import { fillScript } from "./script"
import { here } from "./starts"
import { openStage } from "./stage"
import { openAsker } from "./asker"
import { isWriting } from "../model/writing"

export interface PageParts {
  readonly main: HTMLElement
  readonly desk: Desk
  readonly nessa: Pick<NessaPage, "theme" | "onTheme" | "open" | "context" | "onContext">
}

const pieces: readonly (readonly [AddedKind, string])[] = [
  ["if", "If…"],
  ["ask", "Ask me"],
  ["agent", "Ask an agent"],
  ["script", "Run a script"],
  ["stop", "Stop here"],
]

const within = (value: number, least: number, most: number) =>
  Math.max(least, Math.min(Math.max(least, most), value))

const exitMissing: Partial<Record<WorkflowMissing, "yes" | "no">> = {
  yes_leads_nowhere: "yes",
  no_leads_nowhere: "no",
}

export function showPage({ main, desk, nessa }: PageParts): void {
  const stillness = window.matchMedia("(prefers-reduced-motion: reduce)")
  const input = new Map<string, string>()
  let openStep: string | undefined
  let readStep: string | undefined
  let missingFor = ""
  let openedFor = ""
  let picks: { readonly at: Point; readonly from: Element | null } | undefined
  let cardMoved: Point | undefined
  let pickMoved: Point | undefined
  let guide: string | undefined
  let scripts = false
  let reading = false
  let askedFor: string | undefined
  let promptFor = ""
  let missingOpen = false
  let arrived = 0

  const tabs = make("div", { className: "tabs" })
  tabs.setAttribute("role", "group")
  tabs.setAttribute("aria-label", "Workflows")
  const watchButton = button("Watch", () => setMode("watch"), "")
  const buildButton = button("Build", () => setMode("build"), "")
  const modes = make("div", { className: "modes" }, watchButton, buildButton)
  modes.setAttribute("role", "group")
  modes.setAttribute("aria-label", "Mode")
  const header = make("header", {}, tabs, modes)
  const promptLines = make("ol")
  const prompt = make(
    "section",
    { className: "prompt", label: "What it does, in words" },
    promptLines,
  )
  const readAll = button("Read all", () => read(!reading), "btn read")
  const card = make("div", { className: "pop card off", inert: true, label: "Step" })
  card.setAttribute("role", "dialog")
  const pick = make("div", {
    className: "pop pick off",
    inert: true,
    label: "Add a step",
  })
  pick.setAttribute("role", "dialog")
  const script = make("div", { className: "script-panel", hidden: true, label: "Script" })
  const scriptButton = button("Script", () => showScript(!scripts))
  const seeButton = button("See all", () => {
    if (canFollow()) stage.follow(stepsNow(desk.state().watched?.run))
    else stage.seeAll()
    showSee()
  })
  const zoom = make(
    "div",
    { className: "zoom" },
    scriptButton,
    iconButton("minus", "Zoom out", () => stage.zoomBy(0.78), "ic step"),
    seeButton,
    iconButton("plus", "Zoom in", () => stage.zoomBy(1.28), "ic step"),
  )
  const flow = make("div", { className: "flow" }, script, zoom, card, pick)
  const missing = make("div", {
    className: "pop missing off",
    inert: true,
    label: "What is missing",
  })
  missing.setAttribute("role", "dialog")
  const says = make("b")
  const more = make("small")
  const told = make("div", { className: "told" }, says, more)
  told.setAttribute("aria-live", "polite")
  const missingButton = button("", () => showMissing(!missingOpen))
  const second = button("", () => undefined)
  const first = button("", () => undefined, "btn go")
  const dock = make("div", { className: "dock" }, told, missingButton, second, first)
  const emptyTitle = make("h1")
  const emptyWords = make("p")
  const emptyButton = button("", () => undefined, "btn go")
  const asker = openAsker({ desk, nessa, named: newName })
  const emptyPlace = make("div", { className: "place" })
  const place = make("div", { className: "place" })
  const empty = make(
    "div",
    { className: "empty" },
    emptyTitle,
    emptyWords,
    emptyPlace,
    emptyButton,
  )

  main.append(header, prompt, readAll, place, flow, missing, dock, empty)

  const theme = () => nessa.theme
  const stage = openStage({
    flow,
    theme,
    still: () => stillness.matches,
    press: (stepId) => openCard(stepId),
    background: () => closeAll(),
    moveStarts: () => closeAll(),
    move: (stepId, place) => change((form) => withPlace(form, stepId, place)),
    connect: (exit, to) => change((form) => withLink(form, exit, to)),
    pulled: (exit, at, byKeys) => choose(at, { exit, byKeys }),
    insert: (link, at) => choose(at, { link }),
    says: (words) => {
      guide = words
      showDock()
    },
    moved: () => {
      followSpots()
      showSee()
    },
  })

  function canFollow() {
    const { mode, watched } = desk.state()
    return mode === "watch" && isGoing(watched?.run) && !stage.isFollowing()
  }

  function showSee() {
    const words = canFollow() ? "Follow" : "See all"
    if (seeButton.textContent !== words) seeButton.textContent = words
  }

  function change(
    to: (form: NonNullable<ReturnType<Desk["state"]>["opened"]>["form"]) => typeof form,
    as?: string,
  ) {
    const { opened } = desk.state()
    if (opened) desk.edit(to(opened.form), as)
  }

  function newName(): string {
    const taken = new Set(desk.state().items.map(({ name }) => name))
    let name = "My workflow"
    for (let number = 2; taken.has(name); number += 1) name = `My workflow ${number}`
    return name
  }

  function create() {
    closeAll()
    void desk.create(newName())
  }

  function setMode(mode: "watch" | "build") {
    closeAll()
    if (mode === "watch") showScript(false)
    desk.setMode(mode)
  }

  function read(on: boolean) {
    reading = on
    prompt.classList.toggle("whole", on)
    readAll.textContent = on ? "Close" : "Read all"
    prompt.scrollTop = 0
    showLine()
  }

  function showScript(on: boolean) {
    scripts = on
    script.hidden = !on
    scriptButton.setAttribute("aria-pressed", String(on))
    if (on) fillScript(script, desk)
    stage.makeRoom(on && flow.clientWidth > 900 ? 480 : 0)
  }

  function shut(pop: HTMLElement) {
    pop.classList.add("off")
    pop.inert = true
  }

  function focusStep(stepId: string) {
    const step =
      flow.querySelector<HTMLElement>(`[data-step="${stepId}"]`) ??
      flow.querySelector<HTMLElement>('[data-step="start"]')
    step?.focus({ preventScroll: true })
  }

  function closeCard() {
    if (openStep === undefined) return
    const was = openStep
    openStep = undefined
    readStep = undefined
    stage.hide(undefined)
    if (card.contains(document.activeElement)) focusStep(was)
    shut(card)
  }

  function closePick() {
    if (!picks) return
    const { from } = picks
    picks = undefined
    if (pick.contains(document.activeElement) && from instanceof HTMLElement)
      from.focus({ preventScroll: true })
    shut(pick)
    stage.letGo()
    showDock()
  }

  function closeAll() {
    readStep = undefined
    closeCard()
    closePick()
    showMissing(false)
  }

  function openCard(stepId: string) {
    const same = openStep === stepId
    closeAll()
    if (same) return
    const { mode, opened, watched } = desk.state()
    const form = mode === "watch" && watched ? watched.form : opened?.form
    const step = form && stepOf(form, stepId)
    if (!step) return
    readStep = stepId
    showLine()
    if (step.kind === "if" && mode === "watch") {
      if (seenStep(watched?.run, stepId)?.standing !== "failed") {
        stage.lookAt([stepId])
        return
      }
    }
    if (step.kind === "if" && mode === "build") {
      stage.lookAt([stepId])
      stage.write(stepId, {
        text: step.text ?? "",
        typed: (text) =>
          change((now) => withStep(now, stepId, { text }), `${stepId} text`),
        typedAll: () => {
          desk.endEdit()
          if (openStep === undefined) readStep = undefined
        },
        remove: () => {
          change((now) => withoutStep(now, stepId))
          focusStep(stepId)
        },
      })
      return
    }
    openStep = stepId
    openedFor = ""
    cardMoved = undefined
    card.scrollTop = 0
    showCard()
    stage.lookAt([stepId])
    stage.hide(stepId)
    card.style.setProperty("--c", stage.colour(stepId))
    card.inert = false
    followSpots()
    card.classList.remove("off")
    const first =
      card.querySelector<HTMLElement>("input, textarea, select") ??
      card.querySelector<HTMLElement>(".btn.go") ??
      card.querySelector<HTMLElement>("button")
    first?.focus({ preventScroll: true })
  }

  function showCard() {
    if (openStep === undefined) return
    const { mode, opened, watched, runs } = desk.state()
    const run = watched?.run
    const seen = seenStep(run, openStep)
    const now = JSON.stringify([
      mode,
      openStep,
      opened?.workflowId,
      mode === "watch" && [run?.runId, seen, runs],
    ])
    if (
      now === openedFor ||
      (openedFor !== "" &&
        card.querySelector("textarea:focus, input:focus, select:focus"))
    )
      return
    openedFor = now
    fillCard(card, openStep, {
      desk,
      input,
      close: closeCard,
      dropped: closeCard,
    })
  }

  function choose(
    at: Point,
    how:
      | { readonly exit: Exit; readonly byKeys: boolean }
      | { readonly link: Parameters<typeof withoutLink>[1] },
  ) {
    closeCard()
    showMissing(false)
    pick.replaceChildren(
      make("p", {}, "link" in how ? "What happens here?" : "What happens next?"),
      ...pieces
        .filter(([kind]) => !("link" in how) || kind !== "stop")
        .map(([kind, words]) => {
          const made = button(
            "",
            () => {
              const { opened } = desk.state()
              if (!opened) return
              const step = newStep(opened.form, kind)
              closePick()
              change((form) =>
                "link" in how
                  ? withStepOn(form, how.link, step)
                  : withStepAfter(form, how.exit, step),
              )
              openCard(step.stepId)
            },
            "",
          )
          made.append(make("span", { className: "picture" }, icon(kind)), words)
          return made
        }),
    )
    if ("exit" in how && how.byKeys) pick.append(...joins(how.exit))
    if ("link" in how) {
      const cut = button(
        "",
        () => {
          closePick()
          change((form) => withoutLink(form, how.link))
          focusStep(how.link.from)
        },
        "",
      )
      cut.append(make("span", { className: "picture" }, icon("close")), "Cut this line")
      pick.append(cut)
    }
    picks = { at, from: document.activeElement }
    pickMoved = undefined
    pick.inert = false
    followSpots()
    pick.classList.remove("off")
    showDock()
    pick.querySelector("button")?.focus({ preventScroll: true })
  }

  function joins(exit: Exit): readonly HTMLElement[] {
    const form = desk.state().opened?.form
    const free = form?.steps.filter(
      ({ stepId }) => whyNoLink(form, exit, stepId) === undefined,
    )
    return (free ?? []).map((step) => {
      const made = button(
        "",
        () => {
          closePick()
          change((now) => withLink(now, exit, step.stepId))
        },
        "",
      )
      made.append(
        make("span", { className: "picture" }, icon(step.kind)),
        `Go to “${label(step)}”`,
      )
      return made
    })
  }

  function put(pop: HTMLElement, at: Point, moved: Point | undefined, from: Point) {
    const [width, height] = stage.size()
    const wide = pop.offsetWidth
    const high = pop.offsetHeight
    const [x, y] = moved
      ? [
          within(at[0] + moved[0], 70 - wide, width - 70),
          within(at[1] + moved[1], 2, height - 120),
        ]
      : [
          within(at[0] - from[0], 12, width - wide - 12),
          within(at[1] - from[1], 4, height - high - 68),
        ]
    pop.style.left = `${x}px`
    pop.style.top = `${y}px`
    pop.style.transformOrigin = `${within(at[0] - x, 0, wide)}px ${within(at[1] - y, 0, high)}px`
  }

  function followSpots() {
    if (openStep !== undefined)
      put(card, stage.spot(openStep), cardMoved, [
        card.offsetWidth / 2,
        card.offsetHeight / 2,
      ])
    if (picks) put(pick, stage.spot(picks.at), pickMoved, [20, 40])
  }

  const isControl = (target: EventTarget | null) =>
    (target as Element).closest("button, input, textarea, select, a") !== null

  card.addEventListener("pointerdown", (event) => {
    event.stopPropagation()
    if (event.button !== 0 || isControl(event.target) || openStep === undefined) return
    if (event.pointerType === "touch" && !(event.target as Element).closest(".head"))
      return
    if ((event.target as Element).closest("blockquote")) return
    const at = stage.spot(openStep)
    cardMoved ??= [card.offsetLeft - at[0], card.offsetTop - at[1]]
    if (desk.state().mode === "build") {
      card.classList.add("held")
      const nothing = () => undefined
      stage.holdStep(event, openStep, nothing, nothing)
      const lift = () => {
        card.classList.remove("held")
        window.removeEventListener("pointerup", lift)
        window.removeEventListener("pointercancel", lift)
      }
      window.addEventListener("pointerup", lift)
      window.addEventListener("pointercancel", lift)
      return
    }
    movePop(event, card, cardMoved, (now) => {
      cardMoved = now
    })
  })

  pick.addEventListener("pointerdown", (event) => {
    event.stopPropagation()
    if (event.button !== 0 || isControl(event.target) || !picks) return
    const at = stage.spot(picks.at)
    movePop(event, pick, [pick.offsetLeft - at[0], pick.offsetTop - at[1]], (now) => {
      pickMoved = now
    })
  })

  function movePop(
    event: PointerEvent,
    pop: HTMLElement,
    from: Point,
    moved: (now: Point) => void,
  ) {
    pop.classList.add("held")
    drag(
      event,
      (now) => {
        moved([
          from[0] + now.clientX - event.clientX,
          from[1] + now.clientY - event.clientY,
        ])
        followSpots()
      },
      () => pop.classList.remove("held"),
    )
  }

  function showMissing(on: boolean) {
    const { opened } = desk.state()
    const gaps = opened?.gaps ?? []
    missingOpen = on && gaps.length > 0
    if (!missingOpen || !opened) {
      missingFor = ""
      if (missing.contains(document.activeElement))
        missingButton.focus({ preventScroll: true })
      return shut(missing)
    }
    const now = JSON.stringify([
      opened.workflowId,
      asker.isFree(),
      gaps.map(({ stepId, missing: what }) => {
        const step = stepOf(opened.form, stepId)
        return [stepId, what, step && label(step)]
      }),
    ])
    if (now === missingFor) return
    const isNew = missingFor === ""
    missingFor = now
    closeCard()
    closePick()
    const hadFocus = missing.contains(document.activeElement)
    missing.replaceChildren(
      make("p", {}, "A few things are missing before this can run"),
      ...gaps.map(({ stepId, missing: what }) => {
        const step = stepOf(opened.form, stepId)
        const made = button(
          missingWords(what),
          () => {
            showMissing(false)
            stage.lookAt([stepId])
            if (what === "no_script") {
              showScript(true)
              script.querySelector<HTMLElement>(`textarea[data-of="${stepId}"]`)?.focus()
            } else if (what === "no_words") openCard(stepId)
            stage.poke(stepId, exitMissing[what])
          },
          "",
        )
        if (step && step.kind !== "start") made.append(make("small", {}, label(step)))
        return made
      }),
    )
    if (gaps.some(({ missing: what }) => what === "no_script") && asker.isFree())
      missing.append(
        button(
          "Let an agent write the scripts",
          () => {
            showMissing(false)
            void desk.ask("Write the scripts that are missing.")
          },
          "ask",
        ),
      )
    missing.inert = false
    missing.classList.remove("off")
    if (isNew || hadFocus) missing.querySelector("button")?.focus({ preventScroll: true })
  }

  function showTabs() {
    const { items, opened } = desk.state()
    const names =
      opened && !items.some(({ workflowId }) => workflowId === opened.workflowId)
        ? [draftItem(opened), ...items]
        : items
    const now = JSON.stringify([
      names.map((item) => [item.workflowId, item.name, item.nextAtMs, item.off]),
      opened?.workflowId,
    ])
    if (tabs.dataset.now === now) return
    tabs.dataset.now = now
    const hadFocus = tabs.contains(document.activeElement)
    tabs.replaceChildren(
      ...names.map((item) => {
        const { workflowId, name, nextAtMs, off } = item
        const made = button(
          name,
          () => {
            closeAll()
            read(false)
            void desk.open(workflowId)
          },
          "",
        )
        made.setAttribute("aria-pressed", String(workflowId === opened?.workflowId))
        if (nextAtMs !== undefined || off !== undefined) {
          made.prepend(icon("clock"))
          made.classList.toggle("off", off !== undefined)
          made.title = aheadWords(item)
        }
        return made
      }),
      iconButton("plus", "Start a workflow from nothing", create),
    )
    const shown = tabs.querySelector<HTMLElement>('[aria-pressed="true"]')
    shown?.scrollIntoView({ block: "nearest", inline: "nearest" })
    if (hadFocus) shown?.focus({ preventScroll: true })
  }

  function showPrompt() {
    const { opened, watched, mode } = desk.state()
    const form = mode === "watch" && watched ? watched.form : opened?.form
    if (!form) return promptLines.replaceChildren()
    const starts = opened?.form.starts
    const lines = sentences(form, starts && startsWords(starts, here()))
    const now = JSON.stringify(lines)
    if (now !== promptFor) {
      promptFor = now
      promptLines.replaceChildren(
        ...lines.map((parts) =>
          make(
            "li",
            {},
            ...parts.map(({ text, stepId }) => {
              if (stepId === undefined) return text
              const made = pressable(
                text,
                () => {
                  if (reading) read(false)
                  openCard(stepId)
                },
                "said",
              )
              made.dataset.of = stepId
              return made
            }),
          ),
        ),
      )
    }
    for (const made of Array.from(promptLines.querySelectorAll<HTMLElement>(".said"))) {
      const stepId = made.dataset.of ?? ""
      const standing = seenStep(watched?.run, stepId)?.standing
      const isLit =
        mode === "build" ||
        !watched ||
        (standing !== undefined && standing !== "next" && standing !== "passed_by")
      made.classList.toggle("lit", isLit)
      made.style.setProperty("--c", stage.colour(stepId))
    }
    showLine()
  }

  function showLine() {
    const { watched, mode, opened } = desk.state()
    const seen = mode === "watch" ? watched?.run : undefined
    const now =
      readStep ??
      openStep ??
      stepsNow(seen)[0] ??
      seen?.steps
        .filter(({ standing }) => standing === "done" || standing === "failed")
        .at(-1)?.stepId ??
      opened?.form.steps[0]?.stepId
    const lines = Array.from(promptLines.children) as HTMLElement[]
    const line =
      lines.find((each) => each.querySelector(`[data-of="${now ?? ""}"]`)) ?? lines[0]
    for (const each of lines) each.classList.toggle("on", each === line)
    if (line)
      promptLines.style.transform = `translateY(${prompt.clientHeight / 2 - line.offsetTop - line.offsetHeight / 2}px)`
  }

  const pressed = new WeakMap<
    HTMLElement,
    { readonly at: number; readonly text: string | undefined }
  >()

  function press(made: HTMLButtonElement, text: string | undefined, act: () => void) {
    made.hidden = text === undefined
    if (made.textContent !== text) made.textContent = text ?? ""
    made.onclick = (event) => {
      const before = pressed.get(made)
      const isSecond = event.detail > 1 || (before && event.timeStamp - before.at < 400)
      const isBlocked = isSecond && before?.text !== text
      pressed.set(made, { at: event.timeStamp, text: isBlocked ? before?.text : text })
      if (!isBlocked) act()
    }
    made.disabled = made === first && desk.state().starting
  }

  const start = () => {
    closeAll()
    void desk.save().then((saved) => {
      if (saved && (desk.state().opened?.gaps.length ?? 0) > 0) {
        if (desk.state().mode === "watch") desk.setMode("build")
        showMissing(true)
      } else if (saved)
        void desk.start(input.get(desk.state().opened?.workflowId ?? "") ?? "")
    })
  }

  function tell(words: string, small = "") {
    if (says.textContent !== words) says.textContent = words
    if (more.textContent !== small) more.textContent = small
  }

  function showDock() {
    const { opened, watched, mode, refused } = desk.state()
    dock.hidden = !opened
    if (!opened) return
    missingButton.hidden = true
    if (refused) tell(refusalWords(refused.code))
    if (mode === "build") {
      const { gaps, form, past } = opened
      const missingNow = form.steps.length > 1 ? gaps.length : 0
      missingButton.hidden = missingNow === 0
      missingButton.textContent = `${missingNow} missing`
      if (guide !== undefined) tell(guide)
      else if (picks) tell("Choose what happens")
      else if (!refused && isWriting(desk.state().writing))
        tell(
          desk.state().writing?.standing === "waiting"
            ? "The agent needs you"
            : "An agent is writing",
        )
      else if (!refused)
        tell(
          form.steps.length < 2
            ? "Press the dot to add the first step"
            : "Pull from a dot, or press a plus",
        )
      press(second, "Undo", () => {
        closeAll()
        desk.undo()
      })
      second.disabled = past.length === 0
      press(first, "Run", start)
      return
    }
    const run = watched?.run
    const newest = desk.state().runs[0]
    if (!run && isGoing(newest)) {
      if (!refused) tell("Running")
      press(second, undefined, () => undefined)
      press(first, "Run", start)
      first.disabled = true
      return
    }
    if (!run) {
      if (!refused) tell("Ready to run")
      press(second, undefined, () => undefined)
      press(first, "Run", start)
      return
    }
    const asking = askingStep(run)
    if (asking !== undefined) {
      if (!refused) tell("It's your turn", "Everything waits until you answer")
      press(second, "Stop", () => void desk.stop())
      press(first, "Answer", () => {
        if (openStep !== asking) openCard(asking)
      })
      return
    }
    if (isGoing(run)) {
      const names = stepsNow(run).flatMap((stepId) => {
        const step = stepOf(watched.form, stepId)
        return step ? [label(step)] : []
      })
      if (!refused)
        tell(run.standing === "stopping" ? "Stopping" : names.join(" and ") || "Running")
      press(second, undefined, () => undefined)
      press(first, "Stop", () => void desk.stop())
      first.disabled = run.standing === "stopping"
      return
    }
    const other = desk
      .state()
      .runs.find((each) => each.runId !== run.runId && isGoing(each))
    if (!refused) tell(runWords(run), other ? "Another run is going" : "")
    if (other) {
      press(second, undefined, () => undefined)
      press(first, "See it", () => void desk.lookAt(other.runId))
      return
    }
    if (run.standing === "failed") {
      press(second, "Run from the start", start)
      press(first, "Try again", () => void desk.retry())
      return
    }
    press(second, undefined, () => undefined)
    press(first, "Run again", start)
  }

  let followed: string | undefined

  function followRun() {
    const { watched, mode } = desk.state()
    if (mode !== "watch" || !watched) return
    const now = stepsNow(watched.run)
    const going = `${watched.run.runId} ${watched.run.tries}`
    if (going !== followed) stage.startFollowing()
    followed = going
    if (now.length > 0 && openStep === undefined) stage.followTo(now)
    const asking = askingStep(watched.run)
    const key = asking && `${watched.run.runId} ${watched.run.tries} ${asking}`
    if (key === askedFor) return
    askedFor = key
    if (
      asking !== undefined &&
      openStep === undefined &&
      !main.contains(document.activeElement)
    )
      openCard(asking)
  }

  function showEmpty() {
    const { refused } = desk.state()
    emptyTitle.textContent = refused ? "Can't show your workflows" : "No workflows yet"
    emptyWords.textContent = refused
      ? refusalWords(refused.code)
      : asker.isAlone()
        ? "Put steps in order, and Nessa runs them for you."
        : "Say what should happen, and an agent puts the steps in order."
    emptyButton.classList.toggle("go", refused !== undefined)
    if (refused) press(emptyButton, "Try again", () => void desk.load())
    else press(emptyButton, "Start from nothing", create)
  }

  function showState() {
    const { ready, opened, watched, mode } = desk.state()
    main.dataset.mode = mode
    main.classList.toggle("is-empty", ready && !opened)
    main.classList.toggle("is-waiting", !ready && !opened)
    empty.hidden = !ready || opened !== undefined
    asker.show(opened ? place : emptyPlace)
    place.hidden = mode !== "build"
    emptyPlace.hidden = desk.state().refused !== undefined && !opened
    showEmpty()
    watchButton.setAttribute("aria-pressed", String(mode === "watch"))
    buildButton.setAttribute("aria-pressed", String(mode === "build"))
    scriptButton.hidden = mode !== "build"
    if (scripts && mode !== "build") showScript(false)
    showTabs()
    if (opened) {
      const seen = mode === "watch" ? watched : undefined
      stage.show({
        workflowId: opened.workflowId,
        form: seen?.form ?? opened.form,
        mode,
        run: seen?.run,
        starts: opened.form.starts,
      })
      const form = seen?.form ?? opened.form
      if (openStep !== undefined && !stepOf(form, openStep)) closeCard()
      if (opened.arrived !== arrived) {
        arrived = opened.arrived
        stage.stopWriting()
        const field = document.activeElement
        if (card.contains(field) && field instanceof HTMLElement) field.blur()
        openedFor = ""
        if (desk.state().writing && openStep === undefined && !picks) stage.seeAll()
      }
      showCard()
      if (scripts) fillScript(script, desk)
      if (missingOpen) showMissing(opened.gaps.length > 0)
    }
    showPrompt()
    showDock()
    followRun()
  }

  function wearTheme() {
    document.documentElement.dataset.theme = theme()
    stage.repaint()
    showPrompt()
  }

  window.addEventListener("keydown", (event) => {
    if (
      event.repeat &&
      event.key === "Enter" &&
      event.target instanceof HTMLButtonElement
    )
      event.preventDefault()
    if (event.key !== "Escape") return
    if (reading) read(false)
    else if (openStep !== undefined || picks || missingOpen) closeAll()
    else if (scripts) {
      showScript(false)
      scriptButton.focus({ preventScroll: true })
    }
  })
  promptLines.addEventListener("focusin", (event) => {
    const { of } = (event.target as HTMLElement).dataset
    if (of === undefined || !(event.target as Element).matches(":focus-visible")) return
    readStep = of
    showLine()
  })
  new ResizeObserver(showLine).observe(prompt)
  nessa.onTheme(wearTheme)
  desk.hear(showState)
  wearTheme()
  showState()
}
