import { describe, expect, it } from "vitest"
import {
  isProfileRefusal,
  pickAfterRead,
  profileToBind,
  readByChannel,
  shownProfile,
  type ChatProfile,
  type ChatProfiles,
} from "./team-chat-profile"

const profile = (id: string): ChatProfile => ({
  id,
  name: id,
  agent: "claude",
  model: "claude-model",
  access: "ask",
})

function mulberry32(seed: number) {
  let a = seed
  return () => {
    a = (a + 0x6d2b79f5) | 0
    let t = Math.imul(a ^ (a >>> 15), 1 | a)
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296
  }
}

type Phase = "idle" | "picking" | "binding" | "submitting"

interface World {
  usable: Set<string>
  bound: string | undefined
  read: ChatProfiles | undefined
  asked: { bound: string | undefined } | undefined
  picked: string | undefined
  phase: Phase
  draft: boolean
  refusedOpen: boolean
  others: boolean
  sentWith: string | undefined
  mismatch: boolean
  chose: boolean
  reverted: boolean
}

const all = ["p1", "p2"]

function step(world: World, next: () => number): void {
  const choice = Math.floor(next() * 12)
  const any = all[Math.floor(next() * all.length)]
  const shown = () => shownProfile(world.read, world.picked)?.id
  const listed = () => [...world.usable].map(profile)
  const settle = () => {
    world.sentWith = undefined
    world.chose = false
  }
  const revert = () =>
    !world.chose && world.bound !== undefined && world.bound !== world.sentWith
  const refused = () => {
    world.phase = "picking"
    world.refusedOpen = true
    const stale = world.read?.bound
    world.read = { profiles: listed(), ...(stale ? { bound: stale } : {}) }
    world.picked = undefined
  }
  switch (choice) {
    case 0:
      if (world.phase === "idle") world.draft = true
      return
    case 1:
      if (world.asked || world.phase !== "idle") return
      world.asked = { bound: world.bound }
      return
    case 2: {
      if (!world.asked) return
      world.read = {
        profiles: listed(),
        ...(world.asked.bound ? { bound: world.asked.bound } : {}),
      }
      world.asked = undefined
      world.picked = pickAfterRead(world.picked, world.read)
      return
    }
    case 3:
      if (!world.others && world.usable.has(any) && any !== world.bound) {
        world.bound = any
        world.others = true
      }
      return
    case 4:
      if (world.usable.delete("p2")) world.others = true
      return
    case 5:
      if (world.phase !== "idle" || !world.draft) return
      world.chose = world.picked !== undefined || world.read?.bound === undefined
      if (shown() === undefined) world.phase = "picking"
      else {
        world.sentWith = shown()
        world.phase =
          profileToBind(world.read, world.picked) === undefined ? "submitting" : "binding"
      }
      return
    case 6: {
      if (world.phase !== "idle" && world.phase !== "picking") return
      if (!world.read?.profiles.some((each) => each.id === any)) return
      world.picked = any
      world.refusedOpen = false
      if (world.phase === "picking") {
        world.sentWith = any
        world.chose = true
        world.phase = "binding"
      }
      return
    }
    case 7:
      if (world.phase === "picking") {
        world.phase = "idle"
        world.refusedOpen = false
        settle()
      }
      return
    case 8:
      if (world.phase !== "binding") return
      if (world.sentWith !== undefined && world.usable.has(world.sentWith)) {
        world.reverted ||= revert()
        world.bound = world.sentWith
        if (world.read) world.read = { ...world.read, bound: world.sentWith }
        world.asked = undefined
        if (world.picked === world.sentWith) world.picked = undefined
        world.phase = "submitting"
      } else refused()
      return
    case 9:
      if (world.phase !== "binding") return
      if (world.sentWith === undefined || !world.usable.has(world.sentWith)) return
      world.reverted ||= revert()
      world.bound = world.sentWith
      world.phase = "idle"
      settle()
      return
    case 11:
      world.asked = undefined
      return
    case 10:
      if (world.phase !== "submitting") return
      if (world.bound !== undefined && world.usable.has(world.bound)) {
        world.draft = false
        world.phase = "idle"
        world.mismatch ||= world.bound !== world.sentWith
        settle()
      } else refused()
      return
  }
}

function check(world: World): void {
  if (world.phase === "binding" || world.phase === "submitting")
    expect(world.sentWith).toBeDefined()
  if (world.phase !== "idle") expect(world.draft).toBe(true)
  if (world.refusedOpen) expect(world.phase).toBe("picking")
  if (!world.others) expect(world.refusedOpen).toBe(false)
  if (!world.others) expect(world.mismatch).toBe(false)
  expect(world.reverted).toBe(false)
  if (world.phase === "submitting") expect(world.picked).toBeUndefined()
  if (
    world.picked === undefined &&
    world.read?.bound === undefined &&
    shownProfile(world.read, world.picked) !== undefined
  )
    expect(world.read?.profiles).toHaveLength(1)
}

describe("team chat profile (TeamChatProfile.tla)", () => {
  it("holds the model's rules over random runs", () => {
    for (let seed = 1; seed <= 400; seed++) {
      const next = mulberry32(seed)
      const world: World = {
        usable: new Set(all),
        bound: undefined,
        read: undefined,
        asked: undefined,
        picked: undefined,
        phase: "idle",
        draft: false,
        refusedOpen: false,
        others: false,
        sentWith: undefined,
        mismatch: false,
        chose: false,
        reverted: false,
      }
      for (let move = 0; move < 60; move++) {
        step(world, next)
        check(world)
      }
    }
  })

  it("shows the pick, else the bound profile, else the only usable one of an unbound chat", () => {
    const read = { profiles: [profile("p1"), profile("p2")], bound: "p2" }
    expect(shownProfile(read, "p1")?.id).toBe("p1")
    expect(shownProfile(read, undefined)?.id).toBe("p2")
    expect(shownProfile({ profiles: [profile("p1"), profile("p2")] }, undefined)).toBe(
      undefined,
    )
    expect(shownProfile({ profiles: [profile("p1")] }, undefined)?.id).toBe("p1")
    expect(shownProfile({ profiles: [profile("p1")], bound: "gone" }, undefined)).toBe(
      undefined,
    )
  })

  it("holds a pick until a read no longer lists it", () => {
    expect(pickAfterRead("p1", { profiles: [profile("p1")], bound: "p1" })).toBe("p1")
    expect(pickAfterRead("p1", { profiles: [profile("p2")] })).toBe(undefined)
    expect(pickAfterRead("p1", { profiles: [profile("p1")], bound: "p2" })).toBe("p1")
  })

  it("binds every pick, and otherwise only a profile the last read shows unbound", () => {
    const read = { profiles: [profile("p1"), profile("p2")], bound: "p1" }
    expect(profileToBind(read, undefined)).toBe(undefined)
    expect(profileToBind(read, "p2")).toBe("p2")
    expect(profileToBind(read, "p1")).toBe("p1")
    expect(profileToBind(undefined, "p2")).toBe("p2")
    expect(profileToBind({ profiles: [profile("p1")] }, undefined)).toBe("p1")
    expect(profileToBind({ profiles: [profile("p1")], bound: "gone" }, undefined)).toBe(
      undefined,
    )
    expect(profileToBind({ profiles: [profile("p1")], bound: "gone" }, "p1")).toBe("p1")
    expect(profileToBind({ profiles: [profile("p1"), profile("p2")] }, undefined)).toBe(
      undefined,
    )
  })

  it("keeps the window's binding when a read by channel answers none", () => {
    const answer = { profiles: [profile("p1"), profile("p2")] }
    expect(readByChannel({ profiles: [], bound: "p2" }, answer).bound).toBe("p2")
    expect(readByChannel(undefined, answer)).toBe(answer)
    expect(
      readByChannel({ profiles: [], bound: "p2" }, { ...answer, bound: "p1" }).bound,
    ).toBe("p1")
  })

  it("names the refusals that ask for a profile", () => {
    expect(isProfileRefusal("profile_required")).toBe(true)
    expect(isProfileRefusal("profile_not_usable")).toBe(true)
    expect(isProfileRefusal("model_not_offered_by_provider")).toBe(true)
    expect(isProfileRefusal("owner_required")).toBe(false)
    expect(isProfileRefusal(undefined)).toBe(false)
  })
})
