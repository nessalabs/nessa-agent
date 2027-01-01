// @vitest-environment jsdom
import { configureStore } from "@reduxjs/toolkit"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { workspaceReducer } from "../../../workspace"
import type { DefinitionsGateway } from "../application/ports"
import { definitionsFixture, type Sample } from "../fixture/definitions-fixture"
import { DefinitionsProvider } from "./definitions-context"
import { DefinitionsTab } from "./definitions-tab"

;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true

let host: HTMLDivElement
let root: Root
beforeEach(() => {
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(async () => {
  await act(async () => root.unmount())
  host.remove()
})

const settle = () => act(async () => void (await new Promise((go) => setTimeout(go, 0))))

async function open(sample: Sample, more: Partial<DefinitionsGateway> = {}) {
  const gateway = { ...definitionsFixture(sample), ...more }
  const store = configureStore({ reducer: { workspace: workspaceReducer } })
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1_700_086_400_000} elapsed={() => 0}>
          <DefinitionsProvider gateway={gateway}>
            <DefinitionsTab />
          </DefinitionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await settle()
  return gateway
}

const button = (words: string) => {
  const found = [...document.querySelectorAll<HTMLElement>("button")]
    .reverse()
    .find(
      (each) => (each.getAttribute("aria-label") ?? each.textContent)?.trim() === words,
    )
  if (!found) throw new Error(`No button “${words}”`)
  return found
}
async function press(words: string) {
  await act(async () => button(words).click())
  await settle()
}
async function type(field: HTMLInputElement | HTMLTextAreaElement, words: string) {
  const own = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(field), "value")
  await act(async () => {
    own?.set?.call(field, words)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}
const field = (label: string) => {
  const found = [...document.querySelectorAll("textarea, input")].find(
    (each) =>
      each.getAttribute("aria-label") === label ||
      each.closest("label")?.textContent?.startsWith(label),
  )
  if (!found) throw new Error(`No field “${label}”`)
  return found as HTMLInputElement
}
const shows = (words: string) => document.body.textContent?.includes(words) ?? false

it("spec_defspage_003_a_new_agent_is_saved_with_its_look_when_its_text_is", async () => {
  const save = vi.fn()
  const draw = vi.fn()
  const real = definitionsFixture("empty")
  await open("empty", {
    ...real,
    save: (...all) => (save(...all), real.save(...all)),
    draw: (...all) => (draw(...all), real.draw(...all)),
  })
  await press("New agent")
  await type(field("Name"), "Bug Hunter")
  await press("Create")
  expect(save).not.toHaveBeenCalled()
  await type(field("When to use it"), "Finds: bugs")
  await type(field("Text"), "Find the cause.\n")
  await press("Save")
  expect(save.mock.calls[0]).toEqual([
    { kind: "agent", name: "bug-hunter" },
    {
      files: [
        {
          path: "AGENT.md",
          text: '---\nname: bug-hunter\ndescription: "Finds: bugs"\n---\n\nFind the cause.\n',
        },
      ],
      note: "First version",
      ifLatest: 0,
    },
  ])
  expect(draw).toHaveBeenCalledWith(
    { kind: "agent", name: "bug-hunter" },
    { color: "amber", picture: "star" },
  )
  expect(shows("Bug hunter")).toBe(true)
})

it("spec_defspage_006_only_what_changed_is_sent_and_only_save_and_use_puts_it_in_use", async () => {
  const save = vi.fn()
  const use = vi.fn()
  const real = definitionsFixture("some")
  await open("some", {
    ...real,
    save: (...all) => (save(...all), real.save(...all)),
    use: (...all) => (use(...all), real.use(...all)),
  })
  await press("Write release notes")
  await press("Edit")
  await type(
    field("Text"),
    "Write what changed for the person, not for the code.\nKeep it short.\n",
  )
  await press("Save")
  await type(field("What changed"), "Shorter")
  await press("Save")
  const [, what] = save.mock.calls[0]
  expect(what).toMatchObject({ note: "Shorter", ifLatest: 1, baseVersion: 1 })
  expect(what.files).toHaveLength(1)
  expect(what.files[0].text).toBe("Keep it short.\n")
  expect(use).not.toHaveBeenCalled()
  expect(shows("Version 2 is not in use yet")).toBe(true)
  await press("Use version 2")
  expect(use).toHaveBeenCalledWith(
    expect.objectContaining({ name: "write-release-notes" }),
    2,
    1,
  )
  expect(shows("is not in use yet")).toBe(false)
})

it("spec_defspage_006_leaving_with_changes_asks_first", async () => {
  await open("some")
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Other")
  await press("Cancel")
  expect(shows("Discard your changes?")).toBe(true)
  await press("Keep editing")
  expect(field("Text").value).toBe("Other")
  await press("Cancel")
  await press("Discard")
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_007_adding_all_adds_skills_first_and_leaves_what_can_not_be_added", async () => {
  const added: string[] = []
  const real = definitionsFixture("some")
  await open("some", {
    ...real,
    add: (item, note) => (added.push(item.id), real.add(item, note)),
  })
  await press("4 more on this computer")
  expect(button("Add Test writer").hasAttribute("disabled")).toBe(true)
  expect(shows("“description” in old-notes.md is missing.")).toBe(true)
  await press("Add all 3")
  expect(added).toEqual([
    "claude/skill/check-contrast",
    "shared/skill/read-crash-logs",
    "claude/agent/design-critic.md",
  ])
  expect(shows("On this computer")).toBe(true)
  await press("Done")
  expect(document.querySelector("[data-definition='agent/design-critic']")).not.toBeNull()
})

it("spec_defspage_007_one_that_fails_says_why_and_the_others_go_on", async () => {
  const real = definitionsFixture("some")
  await open("some", {
    ...real,
    add: async (item, note) =>
      item.kind === "skill" && item.ready.latest > 0
        ? { ok: false, why: "definition_changed" }
        : real.add(item, note),
  })
  await press("4 more on this computer")
  await press("Add all 3")
  expect(shows("It changed in the meantime. Try again.")).toBe(true)
  expect(document.querySelector("[data-definition='agent/design-critic']")).not.toBeNull()
})

it("spec_defspage_008_giving_a_skill_makes_a_version_that_is_in_use_at_once", async () => {
  const real = definitionsFixture("some")
  await open("some", real)
  await press("Bug hunter")
  await press("Add")
  await press("Add Read crash logs")
  const [hunter] = (await real.list("agent")).filter(({ name }) => name === "bug-hunter")
  expect(hunter).toMatchObject({
    inUse: 2,
    latest: 2,
    runs: { agent: "codex", skills: [{ name: "read-crash-logs" }] },
  })
  button("Remove Read crash logs")
})

it("spec_defspage_001_a_list_that_can_not_be_read_offers_to_try_again", async () => {
  await open("failed")
  expect(shows("Agents and skills could not be read.")).toBe(true)
  button("Try again")
})
