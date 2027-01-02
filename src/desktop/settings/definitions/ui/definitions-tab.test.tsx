// @vitest-environment jsdom
import { configureStore } from "@reduxjs/toolkit"
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { Provider } from "react-redux"
import { afterEach, beforeEach, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import { ActiveWorkspaceProvider, workspaceReducer } from "../../../workspace"
import type {
  ActiveWorkspacePort,
  ActiveWorkspaceSnapshot,
} from "../../../workspace/application/active-workspace"
import type { Changed, DefinitionsGateway, ToSave } from "../application/ports"
import { definitionsFixture, type Sample } from "../fixture/definitions-fixture"
import { SettingsPageChosen } from "../../ui/settings-controls"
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
  await show(gateway)
  return gateway
}

const store = configureStore({ reducer: { workspace: workspaceReducer } })

const environments = new Map<string, ActiveWorkspacePort>()
const environment = (activeWorkspaceId: string): ActiveWorkspacePort => {
  const now = { activeWorkspaceId } as ActiveWorkspaceSnapshot
  const known =
    environments.get(activeWorkspaceId) ??
    ({
      snapshot: () => now,
      subscribe: () => () => undefined,
    } as unknown as ActiveWorkspacePort)
  environments.set(activeWorkspaceId, known)
  return known
}

async function show(
  gateway: DefinitionsGateway,
  isHere = true,
  chosen = 0,
  gatewayId = "local",
) {
  await act(async () =>
    root.render(
      <Provider store={store}>
        <ClockProvider now={() => 1_700_086_400_000} elapsed={() => 0}>
          <DefinitionsProvider gatewayOf={() => gateway}>
            <ActiveWorkspaceProvider controller={environment(gatewayId)}>
              <SettingsPageChosen.Provider value={chosen}>
                {isHere ? <DefinitionsTab /> : null}
              </SettingsPageChosen.Provider>
            </ActiveWorkspaceProvider>
          </DefinitionsProvider>
        </ClockProvider>
      </Provider>,
    ),
  )
  await settle()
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
    expect.objectContaining({ kind: "agent", name: "bug-hunter" }),
    {
      files: [
        {
          path: "AGENT.md",
          text: "Find the cause.\n",
        },
      ],
      description: "Finds: bugs",
      note: "First version",
      ifLatest: 0,
    },
    "draft",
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

it("spec_defspage_007_an_agent_brings_its_skills_first_and_what_can_not_be_added_stays", async () => {
  const added: string[] = []
  const real = definitionsFixture("some")
  await open("some", {
    ...real,
    add: (item, note) => (added.push(item.id), real.add(item, note)),
  })
  await press("2 agents on this computer")
  expect(button("Add Test writer").hasAttribute("disabled")).toBe(true)
  expect(shows("“description” in old-notes.md is missing.")).toBe(true)
  await press("What changes")
  expect(shows("Check contrast")).toBe(true)
  await press("Add Design critic")
  expect(added).toEqual(["claude/skill/check-contrast", "claude/agent/design-critic.md"])
  expect(shows("Agents on this computer")).toBe(true)
  await press("Agents and skills")
  expect(document.querySelector("[data-definition='agent/design-critic']")).not.toBeNull()
})

it("spec_defspage_007_one_that_fails_says_why_and_the_others_go_on", async () => {
  const real = definitionsFixture("some")
  await open("some", {
    ...real,
    add: async (item, note) =>
      item.ready.name === "check-contrast"
        ? { ok: false, why: "definition_changed" }
        : real.add(item, note),
  })
  await press("2 skills on this computer")
  await press("Add all 2")
  expect(shows("It changed in the meantime. Try again.")).toBe(true)
  const left = [...document.querySelectorAll<HTMLElement>("[data-found]")]
  expect(left.map((row) => row.dataset.found)).toEqual(["claude/skill/check-contrast"])
})

it("spec_defspage_007_skills_and_agents_have_their_own_page_and_a_search_narrows_add_all", async () => {
  await open("many")
  await press("38 skills on this computer")
  expect(document.querySelector("[data-found*='/agent/']")).toBeNull()
  await type(field("Search skills on this computer"), "found")
  await press("Add all 35")
  expect(shows("Nothing matches.")).toBe(true)
  await type(field("Search skills on this computer"), "")
  expect(document.querySelectorAll("[data-found]")).toHaveLength(3)
  await press("Agents and skills")
  await press("2 agents on this computer")
  expect(document.querySelector("[data-found*='/skill/']")).toBeNull()
})

it("spec_defspage_012_a_group_is_added_on_its_own", async () => {
  await open("many")
  await press("38 skills on this computer")
  const groups = () =>
    [...document.querySelectorAll<HTMLElement>("[data-publisher]")].map((group) => [
      group.dataset.publisher,
      group.querySelectorAll("[data-found]").length,
    ])
  const before = [
    ["Clerk", 8],
    ["Cloudflare", 16],
    ["Others", 14],
  ]
  expect(groups()).toEqual(before)
  await press("Add all 8 from Clerk")
  expect(groups()).toEqual(before.slice(1))
  await press("Agents and skills")
  await press("2 agents on this computer")
  expect(shows("Others")).toBe(false)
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

it("spec_defspage_008_the_button_of_a_skill_that_moved_keeps_the_focus", async () => {
  await open("some")
  await press("Bug hunter")
  await press("Add")
  for (const [now, then] of [
    ["Add", "Remove"],
    ["Remove", "Add"],
  ]) {
    button(`${now} Read crash logs`).focus()
    await press(`${now} Read crash logs`)
    expect(document.activeElement).toBe(button(`${then} Read crash logs`))
  }
})

it("spec_defspage_001_a_list_that_can_not_be_read_offers_to_try_again", async () => {
  await open("failed")
  expect(shows("Agents and skills could not be read.")).toBe(true)
  button("Try again")
})

it("spec_defspage_001_a_list_that_is_read_at_last_is_shown", async () => {
  const real = definitionsFixture("some")
  let isDown = true
  await open("some", {
    ...real,
    list: async (kind) => {
      if (isDown) throw new Error("No answer")
      return real.list(kind)
    },
  })
  isDown = false
  await press("Try again")
  button("Bug hunter")
  isDown = true
  await press("Bug hunter")
  await press("Edit")
  await type(field("Text"), "Other")
  await press("Save")
  await press("Save and use")
  expect(shows("Agents and skills could not be read again.")).toBe(true)
  isDown = false
  await press("Try again")
  expect(shows("could not be read again")).toBe(false)
})

it("spec_defspage_006_a_draft_is_there_again_after_leaving", async () => {
  const real = await open("some")
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Half a thought")
  await show(real, true, 1)
  expect(field("Text").value).toBe("Half a thought")
  await show(real, false)
  expect(document.querySelector("textarea")).toBeNull()
  await show(real)
  expect(field("Text").value).toBe("Half a thought")
  await press("Cancel")
  await press("Discard")
  await show(real, false)
  await show(real)
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_006_what_someone_else_saved_is_not_replaced_unasked", async () => {
  const save = vi.fn()
  const real = definitionsFixture("some")
  await open("some", { ...real, save: (...all) => (save(...all), real.save(...all)) })
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await press("Save")
  const ref = { kind: "skill", name: "write-release-notes" } as const
  const theirs = { files: [{ path: "SKILL.md" }], note: "", baseVersion: 1, ifLatest: 1 }
  await real.save(ref, { ...theirs, description: "Theirs" }, "draft")
  await real.use(ref, 2, 1)
  await press("Save and use")
  expect(shows("Version 2 was saved while you were editing.")).toBe(false)
  expect(field("Text").value).toBe("Mine")
  await press("Save")
  expect(shows("Version 2 was saved while you were editing.")).toBe(true)
  await press("Save and use")
  expect(save.mock.calls.map(([, what]) => [what.baseVersion, what.ifLatest])).toEqual([
    [1, 1],
    [1, 2],
  ])
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_006_nothing_can_be_typed_while_it_is_saved", async () => {
  const real = definitionsFixture("some")
  let answer = () => {}
  const waits = new Promise<void>((go) => (answer = go))
  await open("some", {
    ...real,
    save: async (...all) => {
      await waits
      return real.save(...all)
    },
  })
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await press("Save")
  await press("Save and use")
  expect(field("Text").readOnly).toBe(true)
  expect(button("Save and use").hasAttribute("disabled")).toBe(true)
  answer()
  await settle()
  await settle()
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_006_saved_but_not_in_use_says_so_and_can_be_used_again", async () => {
  const real = definitionsFixture("some")
  let isLost = true
  await open("some", {
    ...real,
    use: async (...all) => (isLost ? { ok: false, why: "unanswered" } : real.use(...all)),
  })
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await press("Save")
  await press("Save and use")
  expect(document.querySelector("textarea")).toBeNull()
  expect(shows("Version 2 is not in use yet")).toBe(true)
  isLost = false
  await press("Use version 2")
  expect(shows("is not in use yet")).toBe(false)
})

it("spec_defspage_003_a_name_someone_else_just_took_gets_a_number", async () => {
  const real = await open("empty")
  await press("New agent")
  await type(field("Name"), "Lead")
  await press("Create")
  await type(field("When to use it"), "Leads")
  await type(field("Text"), "Lead.")
  const first = { files: [{ path: "AGENT.md", text: "Theirs" }], note: "", ifLatest: 0 }
  await real.save(
    { kind: "agent", name: "lead" },
    { ...first, description: "Theirs" },
    "draft",
  )
  await press("Save")
  expect(shows("Lead 2")).toBe(true)
  expect(field("Text").value).toBe("Lead.")
  await press("Save")
  expect((await real.list("agent")).map(({ name }) => name)).toEqual(["lead", "lead-2"])
})

it("spec_defspage_003_a_name_in_use_is_not_offered", async () => {
  await open("some")
  await press("New agent")
  await type(field("Name"), "Bug Hunter")
  expect(button("Create").hasAttribute("disabled")).toBe(true)
})

it("spec_defspage_007_leaving_the_page_adds_no_more", async () => {
  const real = definitionsFixture("some")
  const added: string[] = []
  let answer = () => {}
  const waits = new Promise<void>((go) => (answer = go))
  await open("some", {
    ...real,
    add: async (item, note) => {
      added.push(item.id)
      await waits
      return real.add(item, note)
    },
  })
  await press("2 skills on this computer")
  await press("Add all 2")
  await press("Agents and skills")
  answer()
  await settle()
  expect(added).toEqual(["claude/skill/check-contrast"])
  button("1 skill on this computer")
})

it("spec_defspage_008_a_skill_that_is_put_away_can_be_taken_from_an_agent", async () => {
  const real = definitionsFixture("some")
  await real.putAway({ kind: "skill", name: "write-release-notes" }, true)
  await open("some", real)
  const [lead] = (await real.list("agent")).filter((each) =>
    each.runs?.skills.some(({ name }) => name === "write-release-notes"),
  )
  await act(async () =>
    document
      .querySelector<HTMLElement>(`[data-definition="agent/${lead.name}"] .defs-open`)
      ?.click(),
  )
  await settle()
  await press("Add")
  await press("Remove Write release notes")
  const [after] = (await real.list("agent")).filter(({ name }) => name === lead.name)
  expect(after.runs?.skills.map(({ name }) => name)).not.toContain("write-release-notes")
})

it("spec_defspage_006_a_draft_stays_with_its_own_gateway", async () => {
  const real = await open("some")
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "For here")
  await show(real, true, 0, "elsewhere")
  expect(document.querySelector("textarea")).toBeNull()
  button("Bug hunter")
  await show({ ...real }, true, 0, "local")
  expect(field("Text").value).toBe("For here")
})

const losesFirst = (real: DefinitionsGateway, lost = 1) => {
  const asked: ToSave[] = []
  const answers = new Map<string, Changed>()
  const gateway: DefinitionsGateway = {
    ...real,
    save: async (ref, what, by) => {
      asked.push(what)
      const key = JSON.stringify(what)
      const answer = answers.get(key) ?? (await real.save(ref, what, by))
      answers.set(key, answer)
      return asked.length <= lost ? { ok: false, why: "unanswered" } : answer
    },
  }
  return { gateway, asked }
}

it("spec_defspage_010_a_save_whose_answer_was_lost_is_not_made_twice", async () => {
  const { gateway, asked } = losesFirst(definitionsFixture("some"))
  await show(gateway)
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await press("Save")
  await press("Save and use")
  expect(field("Text").value).toBe("Mine")
  await press("Save")
  expect(asked[1]).toEqual(asked[0])
  expect(document.querySelector("textarea")).toBeNull()
  const [notes] = (await gateway.list("skill")).filter(
    ({ name }) => name === "write-release-notes",
  )
  expect(notes).toMatchObject({ inUse: 2, latest: 2 })
})

it("spec_defspage_010_what_was_typed_after_a_lost_answer_becomes_the_next_version", async () => {
  const { gateway, asked } = losesFirst(definitionsFixture("some"))
  await show(gateway)
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await press("Save")
  await press("Save and use")
  await type(field("Text"), "Mine, longer")
  await press("Save")
  expect(shows("Save as version 3")).toBe(true)
  expect(shows("was saved while you were editing")).toBe(false)
  await press("Save and use")
  expect(asked.map(({ ifLatest }) => ifLatest)).toEqual([1, 1, 2])
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_010_a_new_agent_whose_answer_was_lost_stays_one_agent", async () => {
  const { gateway } = losesFirst(definitionsFixture("empty"))
  await show(gateway)
  await press("New agent")
  await type(field("Name"), "Lead")
  await press("Create")
  await type(field("When to use it"), "Leads")
  await type(field("Text"), "Leed.")
  await press("Save")
  await type(field("Text"), "Lead.")
  await press("Save")
  expect(await gateway.list("agent")).toMatchObject([
    { name: "lead", inUse: 2, latest: 2 },
  ])
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_010_a_new_agent_someone_else_changed_stays_the_same_agent", async () => {
  const real = definitionsFixture("empty")
  const { gateway } = losesFirst(real)
  await show(gateway)
  await press("New agent")
  await type(field("Name"), "Lead")
  await press("Create")
  await type(field("When to use it"), "Leads")
  await type(field("Text"), "Leed.")
  await press("Save")
  const ref = { kind: "agent", name: "lead" } as const
  const theirs = { files: [{ path: "AGENT.md", text: "Theirs." }], note: "" }
  await real.save(ref, { ...theirs, ifLatest: 1 }, "draft")
  await type(field("Text"), "Lead.")
  await press("Save")
  expect(field("Text").value).toBe("Lead.")
  await press("Save")
  expect(shows("Version 2 was saved while you were editing.")).toBe(true)
  await press("Save and use")
  expect(await gateway.list("agent")).toMatchObject([
    { name: "lead", inUse: 3, latest: 3 },
  ])
  expect(await real.text(ref, 3, "AGENT.md")).toContain("Lead.")
})

it("spec_defspage_010_a_lost_save_can_be_asked_again_after_going_back", async () => {
  const { gateway, asked } = losesFirst(definitionsFixture("some"))
  await show(gateway)
  await press("Write release notes")
  await press("Edit")
  const before = field("Text").value
  await type(field("Text"), "Mine")
  await press("Save")
  await press("Save and use")
  await type(field("Text"), before)
  await press("Save")
  await press("Save and use")
  expect(asked.map(({ ifLatest }) => ifLatest)).toEqual([1, 1, 2])
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_006_a_save_goes_on_when_the_page_is_left_and_opened_again", async () => {
  const real = definitionsFixture("some")
  let answer = () => {}
  const waits = new Promise<void>((go) => (answer = go))
  const gateway: DefinitionsGateway = {
    ...real,
    save: async (...all) => {
      await waits
      return real.save(...all)
    },
  }
  await show(gateway)
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await press("Save")
  await press("Save and use")
  await show(gateway, false)
  await show(gateway)
  expect(field("Text").readOnly).toBe(true)
  answer()
  await settle()
  await settle()
  expect(document.querySelector("textarea")).toBeNull()
  expect(shows("Version 2")).toBe(true)
})

it("spec_defspage_006_what_was_put_away_while_editing_can_be_brought_back", async () => {
  const real = await open("some")
  await press("Write release notes")
  await press("Edit")
  await type(field("Text"), "Mine")
  await real.putAway({ kind: "skill", name: "write-release-notes" }, true)
  await press("Save")
  await press("Save and use")
  await press("Bring back")
  expect(field("Text").value).toBe("Mine")
  await press("Save")
  await press("Save and use")
  expect(document.querySelector("textarea")).toBeNull()
})

it("spec_defspage_010_what_was_typed_stays_when_two_answers_are_lost", async () => {
  const { gateway, asked } = losesFirst(definitionsFixture("empty"), 2)
  await show(gateway)
  await press("New agent")
  await type(field("Name"), "Lead")
  await press("Create")
  await type(field("When to use it"), "Leads")
  await type(field("Text"), "First.")
  await press("Save")
  await type(field("Text"), "Second.")
  await press("Save")
  expect(field("Text").value).toBe("Second.")
  await press("Save")
  expect(asked.map(({ files }) => files[0].text)).toEqual([
    "First.",
    "First.",
    "First.",
    "Second.",
  ])
  expect(await gateway.list("agent")).toMatchObject([{ inUse: 2, latest: 2 }])
})

it("spec_defspage_006_every_step_of_a_save_reaches_the_gateway_it_began_on", async () => {
  const real = definitionsFixture("empty")
  const other = definitionsFixture("empty")
  let answer = () => {}
  const waits = new Promise<void>((go) => (answer = go))
  const draw = vi.fn(real.draw)
  const elsewhere = vi.fn(other.draw)
  await show({
    ...real,
    draw,
    save: async (...all) => {
      await waits
      return real.save(...all)
    },
  })
  await press("New agent")
  await type(field("Name"), "Lead")
  await press("Create")
  await type(field("When to use it"), "Leads")
  await type(field("Text"), "Lead.")
  await press("Save")
  await show({ ...other, draw: elsewhere }, true, 0, "elsewhere")
  answer()
  await settle()
  await settle()
  expect(draw).toHaveBeenCalledOnce()
  expect(elsewhere).not.toHaveBeenCalled()
  expect(shows("Lead")).toBe(false)
})
