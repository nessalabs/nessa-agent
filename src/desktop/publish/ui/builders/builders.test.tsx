// @vitest-environment jsdom
import { act, StrictMode, type ReactNode } from "react"
import { createRoot, type Root } from "react-dom/client"
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest"
import { ClockProvider } from "../../../../clock"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../../cloud/adapters/in-memory/sample-cloud"
import { CloudRefused, type CloudRefusal } from "../../../cloud/model/refusal"
import { standInWorld, testNow } from "../../../cloud/testing/stand-in-world"
import { CloudProvider, useCloudSources } from "../../../cloud/ui/cloud-sources"
import type { PublishSource } from "../../application/ports"
import type { PageChange } from "../../model/page-change"
import type { PublishedPage } from "../../model/page"
import type { BringFrom, Brought } from "../../model/bring"
import { tripArtifacts } from "../../../workspace/sample"
import { gatewayPublish } from "../../adapters/gateway/gateway-publish"
import { pageGateway } from "../../testing/page-gateway"
import { refusalWords } from "../refusal-words"
import { useSharing, type Sharing } from "../use-sharing"
import { CopyPage, DraftBar, PageBuilders, PageClash } from "."

const pageId = "page-trip-planner"
const appUrl = "https://sprint-board-sam.nessa.page"

let host: HTMLElement
let root: Root
let made = 0

beforeEach(() => {
  vi.stubGlobal("IS_REACT_ACT_ENVIRONMENT", true)
  host = document.createElement("div")
  document.body.append(host)
  root = createRoot(host)
})
afterEach(() => {
  act(() => root.unmount())
  document.body.replaceChildren()
  vi.unstubAllGlobals()
})

const settle = async () => {
  for (let turn = 0; turn < 12; turn += 1) await act(async () => Promise.resolve())
}
const shown = () => document.body.textContent ?? ""
const button = (name: string | RegExp) =>
  [...document.querySelectorAll("button")].find((each) => {
    const label = each.getAttribute("aria-label") ?? each.textContent ?? ""
    return typeof name === "string" ? label === name : name.test(label)
  })
const press = async (name: string) => {
  const found = button(name)
  if (!found) throw new Error(`No ${name} button in: ${shown()}`)
  expect(found.disabled).toBe(false)
  await act(async () => found.click())
  await settle()
}
const type = (label: string, value: string) =>
  act(() => {
    const input = document.querySelector<HTMLInputElement>(`input[aria-label="${label}"]`)
    if (!input) throw new Error(`No ${label} field`)
    Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
      input,
      value,
    )
    input.dispatchEvent(new Event("input", { bubbles: true }))
  })

function worldOf(name: string, change: Partial<PublishSource> = {}) {
  const world = standInWorld()
  const scene = sampleCloudScene(`?cloud=${name}`)
  const publish = scene && sampleCloud(scene, world.ports).publish
  if (!publish) throw new Error(`${name} has no publishing`)
  const source: PublishSource = { ...publish, ...change }
  let shownWith = { publish: source }
  const show = async (screen: ReactNode, through = source) => {
    shownWith = through === shownWith.publish ? shownWith : { publish: through }
    const sources = shownWith
    act(() =>
      root.render(
        <StrictMode>
          <ClockProvider now={() => testNow} elapsed={() => 0}>
            <CloudProvider sources={sources} newId={() => `press-${(made += 1)}`}>
              {screen}
            </CloudProvider>
          </ClockProvider>
        </StrictMode>,
      ),
    )
    await settle()
  }
  return { ...world, source, publish, show }
}

function Shared({
  id,
  children,
}: {
  id: string
  children: (sharing: Sharing) => ReactNode
}) {
  const { publish } = useCloudSources()
  if (!publish) throw new Error("Nothing publishes here")
  return children(useSharing(publish, { pageId: id }))
}

const clashBox = (
  hooks: { onClose?: () => void; onSettled?: () => void } = {},
  id = pageId,
) => (
  <Shared id={id}>
    {(sharing) => (
      <PageClash
        sharing={sharing}
        name="Trip planner"
        onClose={hooks.onClose ?? (() => {})}
        onSettled={hooks.onSettled ?? (() => {})}
      />
    )}
  </Shared>
)

const tab = (
  page: PublishedPage,
  hooks: Partial<Omit<Parameters<typeof PageBuilders>[0], "page" | "sharing">> = {},
) => (
  <Shared id={page.pageId}>
    {(sharing) => (
      <PageBuilders
        sharing={sharing}
        page={page}
        onMerge={() => {}}
        onOpenLink={() => {}}
        onOpenArtifact={() => {}}
        {...hooks}
      />
    )}
  </Shared>
)

const names = () =>
  [...document.querySelectorAll(".publish-row-name")].map((each) => each.textContent)

describe("the two-changes box", () => {
  it("[BUILDUI-002|test|behind] says who published first and offers the merge", async () => {
    const { show } = worldOf("build-merge")
    await show(clashBox())
    expect(shown()).toContain("Maya published first")
    expect(shown()).toContain("A map of the flat")
    expect(shown()).toContain("Maya · 1h ago")
    expect(button("Merge with agent")).toBeDefined()
    expect(button(/^Publish/)).toBeUndefined()
  })

  it("[BUILDUI-002|test|no-note] names the person when nobody wrote what changed", async () => {
    const { clash } = worldOf("build-merge").source
    const quiet = worldOf("build-merge", {
      clash: async (id) => {
        const found = await clash(id)
        return (
          found && {
            ...found,
            theirs: { personId: "maya", by: "Maya", at: found.theirs.at },
          }
        )
      },
    })
    await quiet.show(clashBox())
    expect(names()).toEqual(["Maya", "Total cost per person"])
  })

  it("[BUILDUI-002|test|merging] merges, then publishes the version with both and is done", async () => {
    const { source, show, passTime } = worldOf("build-merge")
    const onSettled = vi.fn()
    await show(clashBox({ onSettled }))
    await press("Merge with agent")
    expect(button("Merging…")?.disabled).toBe(true)
    expect(shown()).toContain("You can close this.")
    act(passTime)
    await settle()
    expect(shown()).toContain("Both changes are in")
    expect(onSettled).not.toHaveBeenCalled()
    await press("Publish version 5")
    expect((await source.page(pageId)).liveVersion).toBe(5)
    expect(onSettled).toHaveBeenCalled()
  })

  it("[BUILDUI-002|test|merged-through-the-gateway] says that both changes are in and publishes them, though the gateway only has a newer version", async () => {
    const { publish, passTime, ...world } = worldOf("build-merge")
    const trip = { gatewayId: "local", artifactId: tripArtifacts.trip }
    const gateway = pageGateway(publish, [trip], testNow)
    const source = gatewayPublish({
      clientOf: async () => gateway.client,
      chats: gateway.chats,
      now: () => testNow,
      changes: [publish.follow],
    })
    const id = gateway.wirePage(pageId)
    const onSettled = vi.fn()
    await world.show(clashBox({ onSettled }, id), source)
    expect(shown()).toContain("Maya published first")
    await press("Merge with agent")
    expect(gateway.said).toHaveLength(1)
    expect(button("Merging…")?.disabled).toBe(true)
    act(passTime)
    await settle()
    expect(await source.clash(id)).toBeNull()
    expect(shown()).toContain("Both changes are in")
    expect(onSettled).not.toHaveBeenCalled()
    await press("Publish version 5")
    expect((await publish.page(pageId)).liveVersion).toBe(5)
    expect(onSettled).toHaveBeenCalled()
  })

  it.each(["answered", "lost"] as const)(
    "[BUILDUI-002|test|merged-through-the-gateway] says that both changes are in when the agent was done before the page was read again, answer %s",
    async (answer) => {
      let isDone = false
      const { publish } = worldOf("build-merge")
      const { show } = worldOf("build-merge", {
        change: async () => {
          isDone = true
          if (answer === "lost") throw new CloudRefused({ kind: "unanswered" })
        },
        page: async (id) => {
          const page = await publish.page(id)
          return isDone && page.ready
            ? { ...page, ready: { ...page.ready, version: 6 } }
            : page
        },
        clash: async (id) => (isDone ? null : publish.clash(id)),
      })
      const onSettled = vi.fn()
      await show(clashBox({ onSettled }))
      await press("Merge with agent")
      expect(shown()).toContain("Both changes are in")
      expect(button("Publish version 6")).toBeDefined()
      expect(onSettled).not.toHaveBeenCalled()
    },
  )

  it.each([4, 5])(
    "[BUILDUI-002|test|merged-through-the-gateway] offers the version with both when the agent saves between reading the page at version %i and its clash",
    async (halfway) => {
      let looks = 0
      let isDone = false
      const { publish } = worldOf("build-merge")
      const { show } = worldOf("build-merge", {
        change: async () => {
          isDone = true
        },
        page: async (id) => {
          const page = await publish.page(id)
          if (!isDone || !page.ready) return page
          looks += 1
          return { ...page, ready: { ...page.ready, version: looks === 1 ? halfway : 6 } }
        },
        clash: async (id) => (isDone ? null : publish.clash(id)),
      })
      const onSettled = vi.fn()
      await show(clashBox({ onSettled }))
      await press("Merge with agent")
      expect(looks).toBe(2)
      expect(button("Publish version 6")).toBeDefined()
      expect(onSettled).not.toHaveBeenCalled()
    },
  )

  it("[BUILDUI-002|test|merged-through-the-gateway] doesn't take a read that began before the clash cleared for the one that says what was merged", async () => {
    const { publish } = worldOf("build-merge")
    const live = await publish.page(pageId)
    const behind = await publish.clash(pageId)
    if (!live.ready || !behind) throw new Error("Nothing to merge")
    let isMerging = false
    const pages: (() => void)[] = []
    const clashes: (() => void)[] = []
    let version = live.ready.version
    let clash: typeof behind | null = behind
    let look: () => void = () => {}
    const held = (go: (() => void)[], isHeld: boolean) =>
      new Promise<void>((resolve) => (isHeld ? go.push(resolve) : resolve()))
    const { show } = worldOf("build-merge", {
      change: async () => {
        version = 5
        clash = { ...behind, change: behind.change + 1, merge: { kind: "merging" } }
      },
      page: async () => {
        await held(pages, isMerging)
        return { ...live, ready: { version, at: testNow } }
      },
      clash: async () => {
        await held(clashes, isMerging)
        return clash
      },
      follow: (changed) => {
        look = changed
        return () => {}
      },
    })
    const letGo = async (waiting: (() => void)[], many: number) => {
      await act(async () => waiting.splice(0, many).forEach((go) => go()))
      await settle()
    }
    const onSettled = vi.fn()
    await show(clashBox({ onSettled }))
    await press("Merge with agent")
    expect(button("Merging…")).toBeDefined()
    isMerging = true
    act(look)
    act(look)
    await settle()
    await letGo(pages, 2)
    version = 6
    clash = null
    await letGo(clashes, 1)
    expect(button("Merging…")).toBeDefined()
    await letGo(clashes, 1)
    expect(button("Merging…")).toBeDefined()
    expect(onSettled).not.toHaveBeenCalled()
    isMerging = false
    await letGo(pages, 9)
    expect(button("Publish version 6")).toBeDefined()
    expect(onSettled).not.toHaveBeenCalled()
  })

  const quickAgent = async () => {
    const { publish } = worldOf("build-merge")
    const live = await publish.page(pageId)
    let step: "behind" | "merged" | "published" = "behind"
    let isHeld = false
    let failsNext = false
    const waiting: (() => void)[] = []
    const world = worldOf("build-merge", {
      change: async (_id, { kind }) => {
        step = kind === "merge" ? "merged" : "published"
      },
      page: async () => {
        if (isHeld) await new Promise<void>((resolve) => waiting.push(resolve))
        if (failsNext) throw new CloudRefused({ kind: "offline" })
        const { ready, ...page } = live
        if (step === "published") return page
        return step === "merged" && ready
          ? { ...page, ready: { ...ready, version: 6 } }
          : live
      },
      clash: async (id) => (step === "behind" ? publish.clash(id) : null),
      follow: () => () => {},
    })
    return {
      ...world,
      hold: () => (isHeld = true),
      letGo: async ({ fails = false } = {}) => {
        isHeld = false
        failsNext = fails
        await act(async () => waiting.splice(0).forEach((go) => go()))
        await settle()
      },
    }
  }

  it.each([false, true])(
    "[BUILDUI-002|test|merged-through-the-gateway] a finished merge stays finished while its publish is being confirmed, read failing: %s",
    async (fails) => {
      const { show, hold, letGo } = await quickAgent()
      const onSettled = vi.fn()
      await show(clashBox({ onSettled }))
      await press("Merge with agent")
      hold()
      await press("Publish version 6")
      expect(shown()).toContain("Both changes are in")
      expect(button("Merging…")).toBeUndefined()
      await letGo({ fails })
      if (fails) expect(shown()).toContain("Both changes are in")
      expect(button("Merging…")).toBeUndefined()
      expect(onSettled.mock.calls.length > 0).toBe(!fails)
    },
  )

  it("[BUILDUI-002|test|merged-through-the-gateway] doesn't say that it publishes while the merge is still being answered", async () => {
    const { publish } = worldOf("build-merge")
    let isDone = false
    let look: () => void = () => {}
    const { show } = worldOf("build-merge", {
      change: () => new Promise(() => {}),
      page: async (id) => {
        const page = await publish.page(id)
        return isDone && page.ready
          ? { ...page, ready: { ...page.ready, version: 6 } }
          : page
      },
      clash: async (id) => (isDone ? null : publish.clash(id)),
      follow: (changed) => {
        look = changed
        return () => {}
      },
    })
    await show(clashBox())
    await press("Merge with agent")
    isDone = true
    act(look)
    await settle()
    expect(shown()).toContain("Both changes are in")
    expect(button("Publish version 6")?.disabled).toBe(true)
  })

  it("[BUILDUI-002|test|reopened] a box opened again before its press is confirmed still says that both changes are in", async () => {
    const { show, hold, letGo } = await quickAgent()
    const onSettled = vi.fn()
    const keepsRead = <Shared id={pageId}>{() => null}</Shared>
    const boxes = (isOpen: boolean) => (
      <>
        {keepsRead}
        {isOpen ? clashBox({ onSettled }) : null}
      </>
    )
    await show(boxes(true))
    hold()
    await press("Merge with agent")
    await show(boxes(false))
    await show(boxes(true))
    await letGo()
    expect(button("Publish version 6")).toBeDefined()
    expect(onSettled).not.toHaveBeenCalled()
  })

  it("[BUILDUI-002|test|merged-through-the-gateway] looks again every few seconds while the agent merges, and only then", async () => {
    vi.useFakeTimers()
    try {
      const { publish, passTime } = worldOf("build-merge")
      const page = vi.spyOn(publish, "page")
      const looks = worldOf("build-merge", { ...publish, follow: () => () => {} })
      await looks.show(clashBox())
      const looked = async (ms: number) => {
        page.mockClear()
        await act(async () => vi.advanceTimersByTimeAsync(ms))
        return page.mock.calls.length
      }
      expect(await looked(10_000)).toBe(0)
      await press("Merge with agent")
      expect(await looked(3_100)).toBe(1)
      passTime()
      await looked(3_100)
      expect(shown()).toContain("Both changes are in")
      expect(await looked(10_000)).toBe(0)
    } finally {
      vi.useRealTimers()
    }
  })

  it("[BUILDUI-002|test|merged-through-the-gateway] a version saved after the merge failed is not called the merged one", async () => {
    let seen: "merging" | "failed" | "gone" = "merging"
    const { publish } = worldOf("build-merge")
    const { source, show, passTime } = worldOf("build-merge", {
      page: async (id) => {
        const page = await publish.page(id)
        return seen === "gone" && page.ready
          ? { ...page, ready: { ...page.ready, version: 9 } }
          : page
      },
      clash: async (id) => {
        const clash = await publish.clash(id)
        return clash && seen !== "gone" ? { ...clash, merge: { kind: seen } } : null
      },
    })
    const onSettled = vi.fn()
    await show(clashBox({ onSettled }))
    expect(button("Merging…")).toBeDefined()
    const readAgain = async () => {
      await act(async () => {
        await source.change(seen, {
          kind: "invite",
          pageId,
          email: `${seen}@a.co`,
          role: "view",
        })
        passTime()
      })
      await settle()
    }
    seen = "failed"
    await readAgain()
    expect(button("Merge again")).toBeDefined()
    seen = "gone"
    await readAgain()
    expect(shown()).not.toContain("Both changes are in")
    expect(onSettled).toHaveBeenCalled()
  })

  it("[BUILDUI-002|test|merged] shows a finished merge without starting another", async () => {
    const { show } = worldOf("build-merged")
    await show(clashBox())
    expect(shown()).toContain("Merged")
    expect(button("Publish version 5")).toBeDefined()
    expect(button(/Merge/)).toBeUndefined()
  })

  it("[BUILDUI-002|test|merge-failed] says that merging failed and merges again", async () => {
    const { source, show } = worldOf("build-merge-failed")
    await show(clashBox())
    expect(shown()).toContain("couldn’t put the two changes together")
    await press("Merge again")
    expect((await source.clash(pageId))?.merge.kind).toBe("merging")
  })

  it("[BUILDUI-002|test|reopened] goes on merging while the box is closed", async () => {
    const { show, passTime } = worldOf("build-merge")
    await show(clashBox())
    await press("Merge with agent")
    await show(null)
    act(passTime)
    await show(clashBox())
    expect(shown()).toContain("Both changes are in")
  })

  it("[BUILDUI-002|test|merged-again] goes back to merging when someone publishes again", async () => {
    let again = false
    const { show, publish } = worldOf("build-merged", {
      change: async (id, change) => {
        void id
        void change
        again = true
        throw new CloudRefused({ kind: "changed_since" })
      },
      clash: async (id) => {
        const found = await publish.clash(id)
        return found && again ? { ...found, merge: { kind: "not_started" } } : found
      },
    })
    await show(clashBox())
    await press("Publish version 5")
    expect(shown()).toContain(refusalWords({ kind: "changed_since" }))
    expect(button("Merge with agent")?.disabled).toBe(false)
  })
})

describe("the Builders tab", () => {
  it("[BUILDUI-003|test|owner-list] lists the owner and the builders, and no one else", async () => {
    const { source, show } = worldOf("build-builders")
    await show(tab(await source.page(pageId)))
    expect(names()).toEqual(["Sam", "Maya"])
    expect(button("Remove Sam")).toBeUndefined()
    expect(button("Remove Maya")).toBeDefined()
  })

  it("[BUILDUI-003|test|builder-list] a builder sees the list without inviting or removing", async () => {
    const { source, show } = worldOf("build-member")
    await show(tab(await source.page(pageId)))
    expect(names()).toEqual(["Maya", "Sam"])
    expect(document.querySelector("input")).toBeNull()
    expect(button(/^Remove/)).toBeUndefined()
  })

  it("[BUILDUI-003|test|waiting-builder] shows the number to compare for a builder waiting for access", async () => {
    const { publish } = worldOf("build-builders")
    const { source, show } = worldOf("build-builders", {
      people: async (id, after) => {
        const { people } = await publish.people(id, after)
        return {
          people: people.map((each) =>
            each.role === "build"
              ? { ...each, state: "waiting_for_key", here: false, checkCode: "7319" }
              : each,
          ),
        }
      },
    })
    await show(tab(await source.page(pageId)))
    expect(shown()).toContain("Waiting for access · Number 7319")
  })

  it("[BUILDUI-003|test|whole-list] reads every part of a long list, and refuses one that repeats", async () => {
    const { source, publish } = worldOf("build-builders")
    const [first] = (await publish.people(pageId)).people
    if (!first) throw new Error("Nobody")
    const some = (count: number, from = 0) =>
      Array.from({ length: count }, (_, at) => ({
        ...first,
        personId: `builder-${from + at}`,
        name: `Builder ${from + at}`,
        role: "build" as const,
      }))
    const long = worldOf("build-builders", {
      people: async (_, after) =>
        after ? { people: some(3, 50) } : { people: some(50), next: "50" },
    })
    await long.show(tab(await source.page(pageId)))
    expect(names()).toHaveLength(53)
    const stuck = worldOf("build-builders", {
      people: async () => ({ people: some(1), next: "50" }),
    })
    await stuck.show(tab(await source.page(pageId)))
    expect(shown()).toContain("Builders couldn’t be read.")
    const later = worldOf("build-builders", {
      people: () => Promise.reject(new CloudRefused({ kind: "not_available" })),
    })
    await later.show(tab(await source.page(pageId)))
    expect(shown()).toContain("Inviting builders isn’t available yet.")
    expect(shown()).not.toContain("Try again")
  })

  it("[BUILDUI-003|test|invite] invites someone to build and clears the field", async () => {
    const { source, show } = worldOf("build-builders")
    await show(tab(await source.page(pageId)))
    expect(button("Invite")?.disabled).toBe(true)
    type("Invite a builder by email", "ana@example.com")
    await press("Invite")
    expect(names()).toContain("ana@example.com")
    expect(shown()).toContain("Invited")
    expect(document.querySelector("input")?.value).toBe("")
    const { people } = await source.people(pageId)
    expect(people.find((each) => each.email === "ana@example.com")?.role).toBe("build")
  })

  it("[BUILDUI-003|test|already-invited] keeps the address and says where to change the person", async () => {
    const { source, show } = worldOf("build-builders")
    await show(tab(await source.page(pageId)))
    type("Invite a builder by email", "priya@example.com")
    await press("Invite")
    expect(shown()).toContain("Change what they can do under People.")
    expect(document.querySelector("[data-refused]")).not.toBeNull()
    expect(document.querySelector("input")?.value).toBe("priya@example.com")
  })

  it("[PAGEUI-011|test|unlock-in-the-builders] offers Unlock for a locked vault and keeps the address to press again", async () => {
    let isLocked = true
    const { source, publish, show } = worldOf("build-builders")
    source.change = (id, next) =>
      isLocked
        ? Promise.reject(new CloudRefused({ kind: "locked" }))
        : publish.change(id, next)
    await show(tab(await source.page(pageId)))
    type("Invite a builder by email", "ana@example.com")
    await press("Invite")
    expect(shown()).toContain("Unlock your Nessa vault first.")
    expect(button("Try again")).toBeUndefined()
    isLocked = false
    await press("Unlock")
    expect(shown()).not.toContain("Unlock your Nessa vault first.")
    expect(document.querySelector("input")?.value).toBe("ana@example.com")
    await press("Invite")
    expect(names()).toContain("ana@example.com")
  })

  it("[BUILDUI-003|test|remove] removes a builder", async () => {
    const { source, show } = worldOf("build-builders")
    await show(tab(await source.page(pageId)))
    await press("Remove Maya")
    expect(names()).toEqual(["Sam"])
  })
})

describe("a draft", () => {
  const strip = (onMerge = () => {}) => (
    <Shared id={pageId}>
      {(sharing) => <DraftBar sharing={sharing} onMerge={onMerge} />}
    </Shared>
  )

  it("[BUILDUI-004|test|strip] is named above the app while it is open, and only then", async () => {
    const open = worldOf("build-draft")
    await open.show(strip())
    expect(shown()).toContain("Draft 4 on test content")
    await worldOf("publish-live").show(strip())
    expect(shown()).toBe("")
  })

  it("[BUILDUI-004|test|publish-draft] goes live from the strip", async () => {
    const { source, show } = worldOf("build-draft")
    await show(strip())
    await press("Publish draft")
    const page = await source.page(pageId)
    expect(page.liveVersion).toBe(4)
    expect(page.draft).toBeUndefined()
    expect(shown()).toBe("")
  })

  it("[BUILDUI-004|test|old-draft] is not published when it lacks the live version", async () => {
    const { source, show } = worldOf("build-draft-old")
    await show(strip())
    expect(shown()).toContain("is older than what people see")
    expect(button("Publish draft")).toBeUndefined()
    const { draft, change: over } = await source.page(pageId)
    const live = source.change("late", {
      kind: "make_live",
      pageId,
      releaseId: draft?.releaseId ?? "",
      over,
    })
    await expect(live).rejects.toMatchObject({ refusal: { kind: "changed_since" } })
  })

  it("[BUILDUI-004|test|start-draft] starts from a version that is not published", async () => {
    const { source, show } = worldOf("publish-update")
    const onOpenLink = vi.fn()
    await show(tab(await source.page(pageId), { onOpenLink }))
    expect(shown()).toContain("Version 4 isn’t published yet.")
    await press("Test it first")
    expect(shown()).toContain("Draft 4 is open for testing.")
    await press("Open draft")
    expect(onOpenLink).toHaveBeenCalledWith((await source.page(pageId)).draft?.url)
  })

  it("[BUILDUI-004|test|update-draft] an old draft is replaced by a version with both changes", async () => {
    const { source, show, passTime } = worldOf("build-merge")
    const { artifact } = await source.page(pageId)
    if (!artifact) throw new Error("No artifact")
    await source.change("draft-2", {
      kind: "publish_draft",
      pageId,
      artifact,
      version: 4,
    })
    const onMerge = vi.fn()
    await show(tab(await source.page(pageId), { onMerge }))
    expect(shown()).toContain("Draft 4 is older than what people see.")
    expect(button("Update draft")).toBeUndefined()
    await press("Merge…")
    expect(onMerge).toHaveBeenCalled()
    await act(async () =>
      source.change("merge", { kind: "merge", pageId, overClash: 1, access: "public" }),
    )
    act(passTime)
    await settle()
    await press("Update draft")
    expect((await source.page(pageId)).draft).toMatchObject({ version: 5, hasLive: true })
  })

  it("[BUILDUI-004|test|close-draft] closes and leaves what people see alone", async () => {
    const { source, show } = worldOf("build-draft")
    const before = await source.page(pageId)
    await show(tab(before))
    await press("Close draft")
    const after = await source.page(pageId)
    expect(after.draft).toBeUndefined()
    expect(after.releaseId).toBe(before.releaseId)
  })

  it("[BUILDUI-004|test|other-builders-draft] is named after its maker when its version is not here", async () => {
    const { publish } = worldOf("build-draft")
    const theirs = worldOf("build-draft", {
      page: async (id) => {
        const { draft, ...page } = await publish.page(id)
        if (!draft) return page
        const { version: _elsewhere, ...rest } = draft
        return { ...page, draft: { ...rest, by: "Maya" } }
      },
    })
    await theirs.show(strip())
    expect(shown()).toContain("Maya’s draft on test content")
    await theirs.show(tab(await theirs.source.page(pageId)))
    expect(shown()).toContain("Maya’s draft is open for testing.")
    expect(button("Replace draft")).toBeDefined()
    expect(button("Update draft")).toBeUndefined()
  })
})

describe("bringing an app here", () => {
  const spied = (name: string, options: { losesFirst?: boolean } = {}) => {
    const { publish } = worldOf(name)
    const ids: string[] = []
    const answers: Brought[] = []
    const world = worldOf(name, {
      page: publish.page,
      bring: async (id: string, from: BringFrom) => {
        ids.push(id)
        const brought = await publish.bring(id, from)
        answers.push(brought)
        if (options.losesFirst && ids.length === 1) throw new Error("lost")
        return brought
      },
    })
    return { ...world, publish, ids, answers }
  }
  const allowCopies = async (publish: PublishSource) => {
    const page = await publish.page("page-sprint-board")
    await publish.change("allow", {
      kind: "set_options",
      pageId: page.pageId,
      over: page.change,
      options: { ...page.options, copies: true },
    })
  }

  it("[BUILDUI-005|test|copy-opens] a copy opens once, and says what does not come along", async () => {
    const { publish, answers, show } = spied("publish-live")
    await allowCopies(publish)
    const onOpen = vi.fn()
    await show(<CopyPage onClose={() => {}} onOpen={onOpen} />)
    expect(shown()).toContain("Nothing people wrote comes along.")
    expect(button("Make a copy")?.disabled).toBe(true)
    type("Link to the app", `${appUrl}#sprint-board`)
    await press("Make a copy")
    expect(onOpen.mock.calls).toEqual([[answers[0]]])
    const later = vi.fn()
    await show(<CopyPage onClose={() => {}} onOpen={later} />)
    expect(later).not.toHaveBeenCalled()
  })

  it("[BUILDUI-005|test|copy-lost-answer] a lost answer is asked again and gives the same copy", async () => {
    const { publish, answers, ids, show } = spied("publish-live", { losesFirst: true })
    await allowCopies(publish)
    const onOpen = vi.fn()
    await show(<CopyPage url={appUrl} onClose={() => {}} onOpen={onOpen} />)
    await press("Make a copy")
    expect(shown()).toContain(refusalWords({ kind: "unanswered" }))
    expect(onOpen).not.toHaveBeenCalled()
    await press("Try again")
    expect(new Set(ids).size).toBe(1)
    expect(answers[1]).toEqual(answers[0])
    expect(onOpen.mock.calls).toEqual([[answers[0]]])
  })

  it("[BUILDUI-005|test|copies-off] says that the owner does not allow copies", async () => {
    const { show } = worldOf("publish-live")
    await show(<CopyPage url={appUrl} onClose={() => {}} onOpen={() => {}} />)
    await press("Make a copy")
    expect(shown()).toContain(refusalWords({ kind: "copies_off" }))
  })

  it("[BUILDUI-005|test|left-early] closing the box opens nothing later", async () => {
    let answer: (brought: Brought) => void = () => {}
    const { show } = worldOf("publish-live", {
      bring: () => new Promise((resolve) => (answer = resolve)),
    })
    const onOpen = vi.fn()
    await show(<CopyPage url={appUrl} onClose={() => {}} onOpen={onOpen} />)
    await press("Make a copy")
    expect(button("Copying…")?.disabled).toBe(true)
    await show(null)
    answer({ artifact: { gatewayId: "local", artifactId: "late" }, version: 1 })
    await settle()
    expect(onOpen).not.toHaveBeenCalled()
  })

  it("[BUILDUI-005|test|get-app] an invited builder gets the app and opens it", async () => {
    const { source, show } = worldOf("build-invited")
    const onOpenArtifact = vi.fn()
    await show(tab(await source.page(pageId), { onOpenArtifact }))
    expect(shown()).toContain("This app isn’t on this computer yet.")
    await press("Get the app")
    const { artifact } = await source.page(pageId)
    expect(onOpenArtifact.mock.calls).toEqual([[{ artifact, version: 1 }]])
  })

  const shownPrivate = (name: string, sending: Partial<PublishSource>) => {
    const { publish } = worldOf(name)
    return worldOf(name, {
      ...sending,
      standing: async (artifact) => {
        const standing = await publish.standing(artifact)
        return standing.kind === "page"
          ? { ...standing, page: { ...standing.page, access: "private" } }
          : standing
      },
      page: async (id) => ({ ...(await publish.page(id)), access: "private" }),
    })
  }

  it("[BUILDUI-005|test|get-app-access-seen] getting the app says how the page was shown", async () => {
    const bring = vi.fn<PublishSource["bring"]>(() => new Promise(() => {}))
    const { source, show } = shownPrivate("build-invited", { bring })
    await show(tab(await source.page(pageId)))
    await press("Get the app")
    expect(bring.mock.calls.map(([, from]) => from)).toEqual([
      { kind: "live", pageId, access: "private" },
    ])
  })

  it("[BUILDUI-001|test|merge-access-seen] asking for a merge says how the page was shown", async () => {
    const change = vi.fn<PublishSource["change"]>(() => new Promise(() => {}))
    await shownPrivate("build-merge", { change }).show(clashBox())
    await press("Merge with agent")
    expect(change.mock.calls.map(([, sent]) => sent)).toEqual([
      { kind: "merge", pageId, overClash: 1, access: "private" },
    ])
  })

  it("[BUILDUI-005|test|unpublished-versions] changes that were never published are not replaced", async () => {
    const { publish } = worldOf("build-member")
    const behind = worldOf("build-member", {
      page: async (id) => {
        const { liveVersion: _elsewhere, ...page } = await publish.page(id)
        return page
      },
    })
    const onOpenArtifact = vi.fn()
    await behind.show(tab(await behind.source.page(pageId), { onOpenArtifact }))
    await press("Get the app")
    expect(shown()).toContain(refusalWords({ kind: "unpublished_versions" }))
    expect(onOpenArtifact).not.toHaveBeenCalled()
  })
})

describe("what a press says when it does not go through", () => {
  it("[BUILDUI-006|test|every-refusal] every refusal has its own words and none says nothing changed", () => {
    const refusals: readonly CloudRefusal[] = [
      { kind: "not_available" },
      { kind: "offline" },
      { kind: "unanswered" },
      { kind: "signed_out" },
      { kind: "username_needed" },
      { kind: "paused" },
      { kind: "page_stopped" },
      { kind: "locked" },
      { kind: "not_allowed" },
      { kind: "gone" },
      { kind: "already_invited" },
      { kind: "address_taken" },
      { kind: "address_not_allowed" },
      { kind: "changed_since" },
      { kind: "not_publishable" },
      { kind: "unpublished_versions" },
      { kind: "copies_off" },
      { kind: "wrong_code" },
      { kind: "recovery_code_missing" },
      { kind: "limit_reached", limit: "published_pages" },
      { kind: "limit_reached", limit: "library" },
    ]
    const words = refusals.map(refusalWords)
    expect(new Set(words).size).toBe(refusals.length)
    expect(words.filter((each) => /nothing (was )?changed/i.test(each))).toEqual([])
    for (const kind of ["malformed", "unavailable"] as const)
      expect(refusalWords({ kind })).toBe(refusalWords({ kind: "unanswered" }))
  })

  const losing = (name: string, first: "lands" | "is lost") => {
    const sent: { id: string; asked: PageChange | BringFrom }[] = []
    const { publish, passTime } = worldOf(name)
    const carry = async <T,>(
      id: string,
      asked: PageChange | BringFrom,
      run: () => Promise<T>,
    ) => {
      sent.push({ id, asked })
      if (sent.length > 1) return run()
      if (first === "lands") await run()
      throw new Error("lost")
    }
    const world = worldOf(name, {
      ...publish,
      change: (id, change) => carry(id, change, () => publish.change(id, change)),
      bring: (id, from) => carry(id, from, () => publish.bring(id, from)),
    })
    return { ...world, publish, passTime, sent }
  }
  const strip = (
    <Shared id={pageId}>
      {(sharing) => <DraftBar sharing={sharing} onMerge={() => {}} />}
    </Shared>
  )

  it("[BUILDUI-006|test|lost-answer] a publish that was lost is sent again as the same press", async () => {
    for (const [name, screen, label] of [
      ["build-draft", strip, "Publish draft"],
      ["build-merged", clashBox(), "Publish version 5"],
    ] as const) {
      const { publish, show, sent } = losing(name, "is lost")
      const before = await publish.page(pageId)
      await show(screen)
      await press(label)
      expect(shown()).toContain(refusalWords({ kind: "unanswered" }))
      expect(await publish.page(pageId)).toEqual(before)
      await press("Try again")
      expect(sent).toHaveLength(2)
      expect(sent[1]).toEqual(sent[0])
      expect((await publish.page(pageId)).releaseId).not.toBe(before.releaseId)
    }
  })

  it("[BUILDUI-006|test|answer-seen] a publish that went through is not offered again", async () => {
    const draft = losing("build-draft", "lands")
    await draft.show(strip)
    await press("Publish draft")
    expect(shown()).toBe("")
    const onSettled = vi.fn()
    const merged = losing("build-merged", "lands")
    await merged.show(clashBox({ onSettled }))
    await press("Publish version 5")
    expect(onSettled).toHaveBeenCalled()
    expect((await merged.publish.page(pageId)).liveVersion).toBe(5)
  })

  it("[BUILDUI-006|test|answer-seen] a merge that went through goes on to the publish", async () => {
    const { publish, show, passTime, sent } = losing("build-merge", "lands")
    await show(clashBox())
    await press("Merge with agent")
    expect(shown()).toContain("Merging…")
    expect(shown()).not.toContain(refusalWords({ kind: "unanswered" }))
    act(passTime)
    await settle()
    await press("Publish version 5")
    expect(sent.map(({ asked }) => asked.kind)).toEqual(["merge", "update"])
    expect((await publish.page(pageId)).liveVersion).toBe(5)
  })

  it("[BUILDUI-006|test|moved-on] after a lost publish and another one by someone else, the merge is offered", async () => {
    const { publish } = worldOf("build-merged")
    const sent: PageChange["kind"][] = []
    let isLater = false
    const { show } = worldOf("build-merged", {
      follow: publish.follow,
      page: async (id) => {
        const page = await publish.page(id)
        return isLater ? { ...page, change: page.change + 1 } : page
      },
      clash: async (id) => {
        const clash = await publish.clash(id)
        return clash && isLater
          ? { ...clash, change: 9, merge: { kind: "not_started" } }
          : clash
      },
      change: async (_id, { kind }) => {
        sent.push(kind)
        isLater = true
        throw new Error("lost")
      },
    })
    await show(clashBox())
    await press("Publish version 5")
    expect(shown()).toContain("Maya published first")
    await press("Merge with agent")
    expect(sent).toEqual(["update", "merge"])
  })

  it("[BUILDUI-006|test|answer-seen] an invite that went through is on the list and the field is free", async () => {
    const { publish, show } = losing("build-builders", "lands")
    await show(tab(await publish.page(pageId)))
    type("Invite a builder by email", "ana@example.com")
    await press("Invite")
    expect(names().join()).toContain("ana")
    expect(button("Try again")).toBeUndefined()
    expect(document.querySelector("input")?.value).toBe("")
  })

  it("[BUILDUI-006|test|moved-on] a lost invite does not hold up another one", async () => {
    const { publish, show, sent } = losing("build-builders", "is lost")
    await show(tab(await publish.page(pageId)))
    type("Invite a builder by email", "ana@example.com")
    await press("Invite")
    expect(button("Try again")).toBeDefined()
    type("Invite a builder by email", "leo@example.com")
    await press("Invite")
    expect(sent.map(({ asked }) => "email" in asked && asked.email)).toEqual([
      "ana@example.com",
      "leo@example.com",
    ])
    expect(names().join()).toContain("leo")
    expect(button("Try again")).toBeUndefined()
  })

  it("[BUILDUI-005|test|get-app-lost-answer] an app that arrived without an answer still opens, once", async () => {
    const { publish, show, sent } = losing("build-invited", "lands")
    const onOpenArtifact = vi.fn()
    await show(tab(await publish.page(pageId), { onOpenArtifact }))
    await press("Get the app")
    expect(onOpenArtifact).not.toHaveBeenCalled()
    await press("Try again")
    expect(sent[1]).toEqual(sent[0])
    const { artifact } = await publish.page(pageId)
    expect(onOpenArtifact.mock.calls).toEqual([[{ artifact, version: 1 }]])
    expect(button("Try again")).toBeUndefined()
  })

  it("[BUILDUI-005|test|left-early] an app asked for on one page does not open on another", async () => {
    let arrive = (_: Brought) => {}
    const { source, show } = worldOf("build-invited", {
      bring: () => new Promise((resolve) => (arrive = resolve)),
    })
    const onOpenArtifact = vi.fn()
    const page = await source.page(pageId)
    await show(tab(page, { onOpenArtifact }))
    await press("Get the app")
    const [other] = (await source.pages("local")).pages.filter(
      (each) => each.pageId !== pageId,
    )
    if (!other) throw new Error("One page only")
    await show(tab({ ...page, pageId: other.pageId }, { onOpenArtifact }))
    arrive({ artifact: { gatewayId: "local", artifactId: "late" }, version: 1 })
    await settle()
    expect(onOpenArtifact).not.toHaveBeenCalled()
    expect(shown()).not.toContain("Getting it…")
  })

  it("[BUILDUI-006|test|answer-seen] a press the page once answered does not come back", async () => {
    const { publish, show, sent } = losing("publish-update", "lands")
    await show(tab(await publish.page(pageId)))
    await press("Test it first")
    expect(shown()).toContain("Draft 4 is open for testing.")
    const { draft } = await publish.page(pageId)
    if (!draft) throw new Error("No draft")
    const { releaseId } = draft
    await act(async () =>
      publish.change("maya-1", { kind: "close_draft", pageId, releaseId }),
    )
    await settle()
    expect(button("Try again")).toBeUndefined()
    await press("Test it first")
    expect(sent[1]?.id).not.toBe(sent[0]?.id)
    expect((await publish.page(pageId)).draft?.version).toBe(4)
  })

  it("[BUILDUI-006|test|lost-answer] a lost second merge is said and sent again", async () => {
    const { publish, show, sent } = losing("build-merge-failed", "is lost")
    await show(clashBox())
    await press("Merge again")
    expect(shown()).toContain(refusalWords({ kind: "unanswered" }))
    await press("Try again")
    expect(sent[1]).toEqual(sent[0])
    expect((await publish.clash(pageId))?.merge.kind).toBe("merging")
  })

  it("[BUILDUI-006|test|moved-on] an address being typed stays when something else is pressed", async () => {
    const refused = worldOf("build-builders")
    await refused.show(tab(await refused.source.page(pageId)))
    type("Invite a builder by email", "priya@example.com")
    await press("Invite")
    type("Invite a builder by email", "new@example.com")
    await press("Remove Maya")
    expect(document.querySelector("input")?.value).toBe("new@example.com")
    const lost = losing("build-builders", "is lost")
    await lost.show(tab(await lost.publish.page(pageId)))
    type("Invite a builder by email", "ana@example.com")
    await press("Invite")
    await press("Remove Maya")
    expect(document.querySelector("input")?.value).toBe("ana@example.com")
  })

  it("[BUILDUI-006|test|every-refusal] a refused draft says why", async () => {
    const { source, show } = worldOf("publish-update", {
      change: async () => {
        throw new CloudRefused({ kind: "paused" })
      },
    })
    await show(tab(await source.page(pageId)))
    await press("Test it first")
    expect(shown()).toContain(refusalWords({ kind: "paused" }))
    expect(document.querySelector("[data-refused]")).not.toBeNull()
  })

  it("[BUILDUI-006|test|every-refusal] a refusal in the strip looks refused", async () => {
    const { show } = worldOf("build-draft", {
      change: async () => {
        throw new CloudRefused({ kind: "paused" })
      },
    })
    await show(strip)
    expect(document.querySelector("[data-refused]")).toBeNull()
    await press("Publish draft")
    expect(document.querySelector("[data-refused]")?.textContent).toContain(
      refusalWords({ kind: "paused" }),
    )
  })

  it("[BUILDUI-003|test|who-builds] someone who only views gets no draft controls", async () => {
    const { publish } = worldOf("build-draft")
    const { source, show } = worldOf("build-draft", {
      page: async (id) => ({ ...(await publish.page(id)), yourRole: "view" }),
    })
    await show(strip)
    expect(shown()).toBe("")
    await show(tab(await source.page(pageId)))
    expect(shown()).not.toContain("Draft 4")
  })

  it("[BUILDUI-006|test|lost-answer] a lost invite to someone who is here to do less is still open", async () => {
    const { publish, show } = losing("build-builders", "is lost")
    await show(tab(await publish.page(pageId)))
    type("Invite a builder by email", "priya@example.com")
    await press("Invite")
    expect(shown()).toContain(refusalWords({ kind: "unanswered" }))
    expect(document.querySelector("input")?.value).toBe("priya@example.com")
    await press("Try again")
    expect(shown()).toContain(refusalWords({ kind: "already_invited" }))
    expect(button("Try again")).toBeUndefined()
  })

  it("[BUILDUI-006|test|not-read-again] a press that worked says so when the page cannot be read after it", async () => {
    const { publish } = worldOf("build-builders")
    let isOffline = false
    const { show } = worldOf("build-builders", {
      ...publish,
      follow: () => () => {},
      people: async (id, after) => {
        if (isOffline) throw new CloudRefused({ kind: "offline" })
        return publish.people(id, after)
      },
      change: async (id, change) => {
        await publish.change(id, change)
        isOffline = true
      },
    })
    await show(tab(await publish.page(pageId)))
    await press("Remove Maya")
    expect(shown()).toContain("This couldn’t be read again")
    isOffline = false
    await press("Try again")
    expect(names()).toEqual(["Sam"])
    expect(shown()).not.toContain("This couldn’t be read again")
  })

  it("[BUILDUI-006|test|not-read-again] one press asks again, for the press or for the page", async () => {
    const tries = () =>
      [...document.querySelectorAll("button")].filter(
        (each) => each.textContent === "Try again",
      )
    const outOfDate = "This couldn’t be read again"
    for (const [name, screen, label] of [
      ["build-draft", strip, "Publish draft"],
      ["build-merged", clashBox(), "Publish version 5"],
    ] as const) {
      const lost = losing(name, "is lost")
      await lost.show(screen)
      await press(label)
      expect(tries()).toHaveLength(1)
      const { publish } = worldOf(name)
      let isOffline = false
      const refused = worldOf(name, {
        ...publish,
        follow: () => () => {},
        page: async (id) => {
          if (isOffline) throw new CloudRefused({ kind: "offline" })
          return publish.page(id)
        },
        change: async () => {
          isOffline = true
          throw new CloudRefused({ kind: "changed_since" })
        },
      })
      await refused.show(screen)
      await press(label)
      expect(shown()).toContain(refusalWords({ kind: "changed_since" }))
      expect(shown()).toContain(outOfDate)
      expect(tries()).toHaveLength(1)
      isOffline = false
      await press("Try again")
      expect(shown()).not.toContain(outOfDate)
      expect(button(label)).toBeDefined()
    }
  })

  it("[BUILDUI-006|test|not-read-again] a page with nothing to publish says when it is out of date", async () => {
    const { publish } = worldOf("build-builders")
    let changed = () => {}
    let isOffline = false
    const { show } = worldOf("build-builders", {
      ...publish,
      page: async (id) => {
        const { draft: _closed, ready: _published, ...page } = await publish.page(id)
        return page
      },
      follow: (heard) => {
        const before = changed
        changed = () => {
          before()
          heard()
        }
        return () => {}
      },
      clash: async (id) => {
        if (isOffline) throw new CloudRefused({ kind: "offline" })
        return publish.clash(id)
      },
    })
    await show(tab(await publish.page(pageId)))
    expect(shown()).not.toContain("This couldn’t be read again")
    isOffline = true
    act(() => changed())
    await settle()
    expect(shown()).toContain("This couldn’t be read again")
  })

  it("[BUILDUI-006|test|not-read] a page whose people or versions cannot be read says so once", async () => {
    for (const part of ["people", "clash"] as const) {
      const { source, show } = worldOf("build-draft", {
        [part]: async () => {
          throw new CloudRefused({ kind: "offline" })
        },
      })
      await show(tab(await source.page(pageId)))
      expect(shown().match(/couldn’t be read/g)).toHaveLength(1)
      expect(document.querySelector("input")).toBeNull()
      await show(null)
    }
  })
})
