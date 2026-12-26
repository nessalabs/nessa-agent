// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { NessaRpcError } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { ProfileChange, TeamModel, TeamProfile } from "../model/team-profiles"
import { ProfilesSection } from "./profiles-section"
import { agentForProvider } from "../../model/composer-options"
import { listedModels } from "../../../test/listed-models"

const keyModels = (): readonly TeamModel[] =>
  listedModels().map(({ provider, modelId, displayName }) => ({
    agent: agentForProvider(provider) ?? "",
    modelId,
    displayName,
  }))

const reviewer: TeamProfile = {
  id: "pf_one",
  name: "Reviewer",
  agent: "claude",
  model: "claude-opus-5",
  access: "ask",
  bound: 0,
}

let host: HTMLDivElement
let root: Root

beforeEach(() => {
  ;(globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean }).IS_REACT_ACT_ENVIRONMENT = true
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})

afterEach(() => {
  act(() => root.unmount())
  host.remove()
  document.body.innerHTML = ""
})

const flush = async () => {
  for (let i = 0; i < 10; i++) await act(async () => Promise.resolve())
}

function shown(
  profiles: readonly TeamProfile[],
  onChange: (change: ProfileChange) => Promise<void>,
  models = keyModels(),
) {
  act(() =>
    root.render(
      <ProfilesSection
        profiles={{ kind: "read", value: { revision: 3, profiles, models } }}
        catalogue={listedModels()}
        onChange={onChange}
      />,
    ),
  )
}

const typeName = (value: string) => {
  const field = document.querySelector<HTMLInputElement>(
    'input[aria-label="Profile name"]',
  )
  if (!field) throw new Error("no name field")
  act(() => {
    const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
    set?.call(field, value)
    field.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

const press = (label: string) => {
  const button = [...document.querySelectorAll("button")].find(
    (each) => each.textContent === label || each.getAttribute("aria-label") === label,
  )
  if (!button) throw new Error(`no ${label} button`)
  act(() => button.click())
}

describe("team profiles section", () => {
  it("lists each profile as one row with its agent's mark and name", () => {
    shown([reviewer], vi.fn())
    const rows = host.querySelectorAll("[data-profile-row]")
    expect(rows).toHaveLength(1)
    expect(rows[0]?.querySelector(".teams-row-name")?.textContent).toBe("Reviewer")
    expect(rows[0]?.querySelectorAll(".teams-profile-mark")).toHaveLength(1)
  })

  it("says which profile's model the team's key lacks", () => {
    const onChange = vi.fn((_: ProfileChange) => Promise.resolve())
    const left = keyModels().filter((model) => model.modelId !== reviewer.model)
    shown([reviewer], onChange, left)
    expect(host.querySelector("[data-model-missing]")?.textContent).toBe(
      "Opus 5 isn’t available",
    )
    shown([reviewer], onChange)
    expect(host.querySelector("[data-model-missing]")).toBeNull()
  })

  it("says nothing yet for a team with no profiles", () => {
    shown([], vi.fn())
    expect(host.querySelector(".teams-empty")?.textContent).toBe("Nothing yet")
  })

  it("saves a new profile from the sheet", async () => {
    const onChange = vi.fn((_: ProfileChange) => Promise.resolve())
    shown([], onChange)
    press("Add profile")
    typeName("Builder")
    press("Save")
    await flush()
    expect(onChange).toHaveBeenCalledTimes(1)
    expect(onChange.mock.calls[0]?.[0]).toMatchObject({
      kind: "save",
      draft: { name: "Builder", agent: "claude", access: "ask" },
    })
    expect(document.querySelector(".teams-profile-sheet")).toBeNull()
  })

  it("keeps the sheet open and says why when the gateway refuses", async () => {
    const onChange = vi.fn(() => Promise.reject(new NessaRpcError("not_allowed", "no")))
    shown([], onChange)
    press("Add profile")
    typeName("Builder")
    press("Save")
    await flush()
    expect(document.querySelector(".teams-profile-sheet")).not.toBeNull()
    expect(
      document.querySelector(".teams-profile-sheet .teams-refusal")?.textContent,
    ).toBe("Only an admin manages this team’s profiles.")
  })
})
