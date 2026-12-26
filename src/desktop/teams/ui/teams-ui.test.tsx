// @vitest-environment jsdom
import { act } from "react"
import { createRoot, type Root } from "react-dom/client"
import { NessaRpcError, type GroupView } from "@nessa/client/internal"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import type { OwnerChoice, TeamPerson } from "../model/owner"
import type { TeamChange } from "../model/team-page"
import { teamTree, type TeamTree } from "../model/team-tree"
import { DeleteTeamDialog } from "./delete-team-dialog"
import { MoveIntoDialog } from "./move-into-dialog"
import { MoveOwnerDialog } from "./move-owner-dialog"
import { ProjectAccess } from "./project-access"
import { TeamPage } from "./team-page"
import { TeamsList } from "./teams-list"

const group = (
  id: string,
  parentId: string | null,
  name: string,
  memberCount = 2,
): GroupView => ({
  groupId: id,
  parentId,
  name,
  memberCount,
})

const built = teamTree([
  group("org", null, "Nessa Labs", 12),
  group("design", "org", "Design"),
  group("brand", "design", "Brand"),
  group("motion", "brand", "Motion"),
  group("eng", "org", "Engineering"),
])
if (!built) throw new Error("no root team")
const tree: TeamTree = built

const person = (n: number): TeamPerson => ({
  principalId: `p${n}`,
  membershipId: `m${n}`,
  name: `Person ${n}`,
})
const listed = (people: readonly TeamPerson[], complete = true) =>
  ({ kind: "read", value: { people, complete } }) as const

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

const render = (node: React.ReactNode) => act(() => root.render(node))
const texts = (selector: string) =>
  [...document.querySelectorAll(selector)].map((each) => each.textContent ?? "")
const button = (name: string) => {
  const found = [...document.querySelectorAll("button")].find(
    (each) =>
      each.textContent?.trim() === name || each.getAttribute("aria-label") === name,
  )
  if (!found) throw new Error(`no button ${name}`)
  return found
}
const click = (target: HTMLElement | null | undefined) => {
  if (!target) throw new Error("nothing to click")
  act(() => target.click())
}
const type = (input: HTMLInputElement | null, value: string) => {
  if (!input) throw new Error("no input")
  const set = Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set
  act(() => {
    set?.call(input, value)
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })
}

describe("TeamsList", () => {
  it("[GROUP-011|test|the-list-leaves-out-everyone] says there are no teams when only the one that holds everyone exists", () => {
    const only = teamTree([group("org", null, "Everyone", 12)])
    if (!only) throw new Error("no root team")
    render(<TeamsList tree={only} onOpen={() => {}} onNewTeam={() => {}} />)
    expect(document.body.textContent).not.toContain("Everyone")
    expect(document.querySelector(".teams-empty")?.textContent).toBe("No teams yet")
    expect(document.querySelector("input")).toBeNull()
    expect(button("New team…").disabled).toBe(false)
  })

  it("shows the first level open and folds deeper teams with a count", () => {
    render(<TeamsList tree={tree} onOpen={() => {}} />)
    expect(texts("[role=listitem] .teams-row-name")).toEqual([
      "Design",
      "Brand",
      "Engineering",
    ])
    expect(document.body.textContent).toContain("1 team inside")
    const brand = button("Teams inside Brand")
    expect(brand.getAttribute("aria-expanded")).toBe("false")
    click(brand)
    expect(brand.getAttribute("aria-expanded")).toBe("true")
    expect(texts("[role=listitem] .teams-row-name")).toContain("Motion")
  })

  it("shows why a new team was refused", () => {
    render(
      <TeamsList
        tree={tree}
        onOpen={() => {}}
        onNewTeam={() => {}}
        refusal="This organization has as many teams as it can hold."
      />,
    )
    expect(document.querySelector(".teams-refusal")?.textContent).toBe(
      "This organization has as many teams as it can hold.",
    )
  })

  it("says when no team matches", () => {
    render(<TeamsList tree={tree} onOpen={() => {}} />)
    type(document.querySelector("input"), "zzz")
    expect(document.querySelector(".teams-empty")?.textContent).toBe(
      "No team called that",
    )
    expect(document.querySelector("[role=list]")).toBeNull()
  })

  it("finds a deep team and shows where it sits", () => {
    const onOpen = vi.fn()
    render(<TeamsList tree={tree} onOpen={onOpen} />)
    type(document.querySelector("input"), "mot")
    expect(texts("[role=listitem] .teams-row-detail")).toEqual(["Design › Brand"])
    click(document.querySelector<HTMLButtonElement>("[role=listitem] button"))
    expect(onOpen).toHaveBeenCalledWith("motion")
  })
})

describe("TeamPage", () => {
  const page = (overrides: Partial<React.ComponentProps<typeof TeamPage>> = {}) => (
    <TeamPage
      tree={tree}
      teamId="brand"
      people={listed(Array.from({ length: 7 }, (_, at) => person(at + 1)))}
      owned={[]}
      everyone={{
        kind: "read",
        value: Array.from({ length: 9 }, (_, at) => person(at + 1)),
      }}
      onOpenTeam={() => {}}
      onChange={() => Promise.resolve()}
      {...overrides}
    />
  )

  it("tells a team's people it could not read them apart from a team with nobody", () => {
    const retry = vi.fn()
    render(page({ people: { kind: "reading" } }))
    expect(document.body.textContent).not.toContain("Nobody yet")
    render(page({ people: { kind: "failed", error: "no", retry } }))
    expect(document.body.textContent).toContain("People couldn’t be read.")
    expect(document.body.textContent).not.toContain("Nobody yet")
    click(button("Try again"))
    expect(retry).toHaveBeenCalledTimes(1)
    render(page({ people: listed([]) }))
    expect(document.body.textContent).toContain("Nobody yet")
  })

  const menuItem = async (label: string, menu = "Team actions") => {
    const trigger = button(menu)
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === label,
    )
    if (!item) throw new Error(`no menu item ${label}`)
    expect(item.getAttribute("aria-disabled")).toBeNull()
    await act(async () => item.click())
  }

  it("leaves every rule to the gateway: any team can be sent anywhere, and deleted", async () => {
    const every = [...tree.byId.values()].map((each) => each.groupId)
    const shownAs = (id: string) =>
      id === tree.root.groupId ? "Top level" : tree.byId.get(id)?.name
    const names = every.map(shownAs)
    for (const id of every.filter((each) => each !== tree.root.groupId)) {
      for (const into of every) {
        const changes: TeamChange[] = []
        render(
          page({
            teamId: id,
            onChange: (change) => (changes.push(change), Promise.resolve()),
          }),
        )
        await menuItem("Move into another team…")
        const radios = [...document.querySelectorAll<HTMLElement>("[role=radio]")]
        expect(
          radios.map((radio) => radio.querySelector(".teams-row-name")?.textContent),
        ).toEqual(expect.arrayContaining(names))
        expect(radios).toHaveLength(every.length)
        expect(radios.filter((radio) => radio.hasAttribute("aria-disabled"))).toEqual([])
        const target = radios.find(
          (radio) =>
            radio.querySelector(".teams-row-name")?.textContent === shownAs(into),
        )
        click(target)
        const move = button("Move")
        if (into === tree.byId.get(id)?.parentId) expect(move.disabled).toBe(true)
        else {
          await act(async () => move.click())
          expect(changes).toEqual([{ kind: "move", parentId: into }])
        }
        act(() => root.render(null))
      }
      const changes: TeamChange[] = []
      render(
        page({
          teamId: id,
          onChange: (change) => (changes.push(change), Promise.resolve()),
        }),
      )
      await menuItem("Delete team…")
      await act(async () => button("Delete team").click())
      expect(changes).toEqual([{ kind: "delete" }])
      act(() => root.render(null))
    }
  }, 15_000)

  it("names the team once and stops the crumb at its parent", () => {
    render(page())
    expect(texts(".teams-title")).toEqual(["Brand"])
    expect(document.querySelector(".teams-crumb")?.textContent).toBe("TeamsDesignBrand")
  })

  it("shows five people, then all of them", () => {
    render(page())
    expect(document.querySelectorAll(".teams-person")).toHaveLength(5)
    click(button("Show all 7 people"))
    expect(document.querySelectorAll(".teams-person")).toHaveLength(7)
    click(button("Show fewer"))
    expect(document.querySelectorAll(".teams-person")).toHaveLength(5)
  })

  it("removes a person from the team", async () => {
    const changes: TeamChange[] = []
    render(
      page({
        people: listed([person(1), person(2)]),
        onChange: (change) => {
          changes.push(change)
          return Promise.resolve()
        },
      }),
    )
    expect(document.querySelectorAll(".teams-item .teams-text-button")).toHaveLength(0)
    await menuItem("Remove from team", "Actions for Person 2")
    expect(changes).toEqual([{ kind: "remove", membershipId: "m2" }])
  })

  it("renames a person in their row, starting from the name they have", async () => {
    const changes: TeamChange[] = []
    render(
      page({
        people: listed([
          { ...person(1), displayName: "Ada", revision: 4 },
          { ...person(2), revision: 4 },
        ]),
        onChange: (change) => {
          changes.push(change)
          return Promise.resolve()
        },
      }),
    )
    await menuItem("Rename", "Actions for Person 1")
    const field = document.querySelector<HTMLInputElement>(
      'input[aria-label="Person\'s name"]',
    )
    expect(field?.value).toBe("Ada")
    await vi.waitFor(() => expect(document.activeElement).toBe(field))
    type(field, "Ada Lovelace")
    await act(async () => {
      field?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    expect(changes).toEqual([
      { kind: "name", principalId: "p1", name: "Ada Lovelace", revision: 4 },
    ])
    await menuItem("Rename", "Actions for Person 2")
    expect(
      document.querySelector<HTMLInputElement>('input[aria-label="Person\'s name"]')
        ?.value,
    ).toBe("")
  })

  it("adds the people picked from those not yet in the team, in one go", async () => {
    const changes: TeamChange[] = []
    render(
      page({
        people: listed([person(1), person(2)]),
        onChange: (change) => {
          changes.push(change)
          return Promise.resolve()
        },
      }),
    )
    click(button("Add people"))
    const boxes = [...document.querySelectorAll<HTMLInputElement>("input[type=checkbox]")]
    expect(boxes).toHaveLength(7)
    expect(button("Add").disabled).toBe(true)
    click(boxes[0])
    click(boxes[2])
    await act(async () => button("Add").click())
    expect(changes).toEqual([{ kind: "add", membershipIds: ["m3", "m5"] }])
  })

  it("says so in the sheet when everyone could not be read, and tries again", () => {
    const retry = vi.fn()
    render(page({ everyone: { kind: "failed", error: new Error("down"), retry } }))
    click(button("Add people"))
    expect(document.body.textContent).toContain("People couldn’t be read.")
    click(button("Try again"))
    expect(retry).toHaveBeenCalledOnce()
  })

  it("renames from the menu and sends the new name", async () => {
    const changes: TeamChange[] = []
    render(
      page({
        teamId: "motion",
        onChange: (change) => {
          changes.push(change)
          return Promise.resolve()
        },
      }),
    )
    const trigger = button("Team actions")
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === "Rename",
    )
    await act(async () => item?.click())
    const input = document.querySelector<HTMLInputElement>(".teams-rename")
    type(input, "  Motion studio ")
    await act(async () => {
      input?.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    expect(changes).toEqual([{ kind: "rename", name: "Motion studio" }])
  })

  it("keeps the old name when renaming is cancelled", async () => {
    const changes: TeamChange[] = []
    render(
      page({
        teamId: "motion",
        onChange: (change) => (changes.push(change), Promise.resolve()),
      }),
    )
    const trigger = button("Team actions")
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === "Rename",
    )
    await act(async () => item?.click())
    const input = document.querySelector<HTMLInputElement>(".teams-rename")
    type(input, "Other")
    await act(async () => {
      input?.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true }))
    })
    expect(changes).toEqual([])
    expect(texts(".teams-title")).toEqual(["Motion"])
  })

  it("starts fresh when it shows another team", async () => {
    let refuse: (error: unknown) => void = () => {}
    const onChange = () =>
      new Promise<void>((_, reject) => {
        refuse = reject
      })
    render(page({ teamId: "motion", onChange }))
    const trigger = button("Team actions")
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === "Delete team…",
    )
    await act(async () => item?.click())
    click(button("Delete team"))
    render(page({ teamId: "design", onChange }))
    await act(async () => refuse(new NessaRpcError("revision_moved", "stale")))
    expect(texts(".teams-title")).toEqual(["Design"])
    expect(document.querySelector(".teams-refusal")?.textContent).toBe("")
    expect(document.querySelector("[role=dialog]")).toBeNull()
  })

  it("shows the refusal when a change is refused", async () => {
    const changes: TeamChange[] = []
    let refuse: (error: unknown) => void = () => {}
    const onChange = (change: TeamChange) => {
      changes.push(change)
      return new Promise<void>((_, reject) => {
        refuse = reject
      })
    }
    render(page({ teamId: "motion", onChange }))
    const trigger = button("Team actions")
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === "Delete team…",
    )
    await act(async () => item?.click())
    click(button("Delete team"))
    expect(changes).toEqual([{ kind: "delete" }])
    await act(async () => refuse(new NessaRpcError("revision_moved", "stale")))
    expect(document.querySelector(".teams-refusal")?.textContent).toBe(
      "Teams changed just now. Try again.",
    )
  })

  it("lists what still blocks a delete once the gateway refuses it", async () => {
    let refuse: (error: unknown) => void = () => {}
    const onChange = () =>
      new Promise<void>((_, reject) => {
        refuse = reject
      })
    render(
      page({
        teamId: "motion",
        owned: [{ id: "atlas", name: "Atlas", chats: 2, issues: 0 }],
        onMoveWork: () => {},
        onChange,
      }),
    )
    const trigger = button("Team actions")
    await act(async () => {
      trigger.focus()
      trigger.dispatchEvent(new KeyboardEvent("keydown", { key: "Enter", bubbles: true }))
    })
    const item = [...document.querySelectorAll<HTMLElement>('[role="menuitem"]')].find(
      (each) => each.textContent === "Delete team…",
    )
    await act(async () => item?.click())
    const dialog = () => document.querySelector("[role=dialog]")?.textContent ?? ""
    expect(dialog()).not.toContain("Atlas")
    click(button("Delete team"))
    await act(async () => refuse(new NessaRpcError("group_owns_resources", "owns")))
    expect(dialog()).toContain("Motion still owns work")
    expect(dialog()).toContain("Atlas")
    expect(button("Move…")).toBeTruthy()
  })
})

describe("MoveOwnerDialog", () => {
  const choices: OwnerChoice[] = [
    { owner: { kind: "group", id: "design" }, name: "Design", people: 4, current: true },
    { owner: { kind: "group", id: "eng" }, name: "Engineering", people: 9 },
    { owner: { kind: "group", id: "ops" }, name: "Ops", people: 3, outside: true },
  ]

  it("moves only to a different owner you are in", () => {
    const onMove = vi.fn(() => new Promise<void>(() => {}))
    render(
      <MoveOwnerDialog
        workName="Atlas"
        choices={{ kind: "read", value: choices }}
        onMove={onMove}
        onMoved={() => {}}
        onCancel={() => {}}
      />,
    )
    expect(button("Move").disabled).toBe(true)
    const radios = [...document.querySelectorAll<HTMLButtonElement>("[role=radio]")]
    expect(radios[2]?.getAttribute("aria-disabled")).toBe("true")
    click(radios[1])
    click(button("Move to Engineering"))
    expect(onMove).toHaveBeenCalledWith({ kind: "group", id: "eng" })
  })

  it("says the owners could not be read and reads them again, with Cancel still there", () => {
    const retry = vi.fn()
    const cancel = vi.fn()
    render(
      <MoveOwnerDialog
        workName="Atlas"
        choices={{ kind: "failed", error: "no", retry }}
        onMove={() => Promise.resolve()}
        onMoved={() => {}}
        onCancel={cancel}
      />,
    )
    expect(document.body.textContent).toContain("Who it can move to couldn’t be read.")
    expect(button("Move").disabled).toBe(true)
    click(button("Try again"))
    expect(retry).toHaveBeenCalledTimes(1)
    click(button("Cancel"))
    expect(cancel).toHaveBeenCalledTimes(1)
  })

  it("stays open with the reason when the move is refused, and closes only when it lands", async () => {
    let settle: { ok: () => void; no: (error: unknown) => void } | undefined
    const moved = vi.fn()
    render(
      <MoveOwnerDialog
        workName="Atlas"
        choices={{ kind: "read", value: choices }}
        refusal={(error) => `refused: ${String(error)}`}
        onMove={() =>
          new Promise<void>((ok, no) => {
            settle = { ok, no }
          })
        }
        onMoved={moved}
        onCancel={() => {}}
      />,
    )
    click([...document.querySelectorAll<HTMLButtonElement>("[role=radio]")][1])
    click(button("Move to Engineering"))
    expect(button("Cancel").disabled).toBe(true)
    const radios = [...document.querySelectorAll<HTMLButtonElement>("[role=radio]")]
    click(radios[0])
    expect(radios[1]?.getAttribute("aria-checked")).toBe("true")
    await act(async () => settle?.no("holds-issues"))
    expect(moved).not.toHaveBeenCalled()
    expect(document.querySelector("[role=dialog] .teams-refusal")?.textContent).toBe(
      "refused: holds-issues",
    )
    expect(button("Cancel").disabled).toBe(false)
    click(button("Move to Engineering"))
    expect(document.querySelector("[role=dialog] .teams-refusal")?.textContent).toBe("")
    await act(async () => settle?.ok())
    expect(moved).toHaveBeenCalledTimes(1)
  })
})

describe("MoveIntoDialog", () => {
  it("offers every team, starts on where it is now and moves with the keyboard", () => {
    const picks: string[] = []
    render(
      <MoveIntoDialog
        tree={tree}
        teamId="brand"
        pick={undefined}
        sending={false}
        onPick={(id) => picks.push(id)}
        onMove={() => {}}
        onCancel={() => {}}
      />,
    )
    const radios = [...document.querySelectorAll<HTMLButtonElement>("[role=radio]")]
    expect(
      radios.map((radio) => radio.querySelector(".teams-row-name")?.textContent),
    ).toEqual(["Top level", "Design", "Brand", "Motion", "Engineering"])
    expect(radios.map((radio) => radio.tabIndex)).toEqual([-1, 0, -1, -1, -1])
    act(() => {
      radios[1]?.focus()
      radios[1]?.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      )
    })
    expect(picks).toEqual(["brand"])
    expect(document.activeElement).toBe(radios[2])
    expect(button("Move").disabled).toBe(true)
  })
})

describe("DeleteTeamDialog", () => {
  it("names what still blocks the delete", () => {
    render(
      <DeleteTeamDialog
        tree={tree}
        teamId="design"
        owned={[]}
        blocked="children"
        sending={false}
        onOpenTeam={() => {}}
        onDelete={() => {}}
        onCancel={() => {}}
      />,
    )
    expect(document.body.textContent).toContain("Design still has teams inside")
    expect(document.body.textContent).not.toContain("Move…")
  })
})

describe("ProjectAccess", () => {
  const choices: OwnerChoice[] = [
    { owner: { kind: "group", id: "design" }, name: "Design", people: 4, current: true },
    { owner: { kind: "group", id: "eng" }, name: "Engineering", people: 9 },
  ]

  it("says the people could not be read, and reads them again, instead of listing nobody", () => {
    const retry = vi.fn()
    render(
      <ProjectAccess
        projectName="Atlas"
        choices={choices}
        people={{ kind: "failed", error: "no", retry }}
        onMove={() => Promise.resolve()}
      />,
    )
    expect(document.body.textContent).toContain("Who can use it couldn’t be read.")
    expect(document.body.textContent).not.toContain("0 people")
    click(button("Try again"))
    expect(retry).toHaveBeenCalledTimes(1)
  })

  it("counts everyone who reaches the owner when the gateway listed only the first", () => {
    render(
      <ProjectAccess
        projectName="Atlas"
        choices={[
          {
            owner: { kind: "group", id: "everyone" },
            name: "Everyone",
            people: 300,
            current: true,
          },
        ]}
        people={listed(
          Array.from({ length: 128 }, (_, at) => person(at + 1)),
          false,
        )}
        onMove={() => Promise.resolve()}
      />,
    )
    expect(document.body.textContent).toContain("300 people")
    expect(document.body.textContent).toContain("Show 25 more")
    expect(document.body.textContent).toContain("172 more aren’t listed here.")
  })

  it("shows the current owner and says when a move fails", async () => {
    let refuse: () => void = () => {}
    render(
      <ProjectAccess
        projectName="Atlas"
        choices={choices}
        people={listed([person(1)])}
        onMove={() =>
          new Promise<void>((_, reject) => {
            refuse = () => reject(new Error("no"))
          })
        }
      />,
    )
    expect(document.querySelector(".teams-owner-name")?.textContent).toBe("Design")
    click(button("Owner: Design. Change owner"))
    click([...document.querySelectorAll<HTMLButtonElement>("[role=radio]")][1])
    click(button("Move to Engineering"))
    expect(button("Cancel").disabled).toBe(true)
    await act(async () => refuse())
    expect(document.querySelector("[role=dialog] .teams-refusal")?.textContent).toBe(
      "That didn't go through. Try again.",
    )
  })
})
