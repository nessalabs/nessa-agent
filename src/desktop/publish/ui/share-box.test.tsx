// @vitest-environment jsdom
import { act } from "react"
import { afterEach, describe, expect, it, vi } from "vitest"
import { desktopEventBus } from "../../adapters/desktop-event-bus"
import { CloudRefused, inRun } from "../../cloud/model/refusal"
import {
  sampleCloud,
  sampleCloudScene,
} from "../../cloud/adapters/in-memory/sample-cloud"
import type { PageChange } from "../model/page-change"
import { tripArtifacts } from "../../workspace/sample"
import {
  initialSidebarView,
  type SidebarViewEvent,
} from "../../workspace/model/sidebar-view"
import { SidebarViewProvider } from "../../workspace/ui/chrome/sidebar-view"
import { VaultProvider } from "../../../vault"
import { PretendVault } from "../../../vault/testing/pretend-vault"
import { VaultDialog } from "../../../vault/ui/dialog"
import { ArtifactDraft } from "./artifact-draft"
import { ArtifactSharing } from "./artifact-sharing"
import { ShareAction } from "./share-action"
import { openShareBox, ShareBoxHost } from "./share-host"
import {
  isOff,
  maybe,
  named,
  nameOf,
  pick,
  press,
  said,
  shareWindow,
  type,
  type ShareWindow,
} from "../testing/share-window"

const here = (artifactId: string) => ({ gatewayId: "local", artifactId })
const trip = here(tripArtifacts.trip)
const notes = here(tripArtifacts.notes)
const tripPage = "page-trip-planner"

let window_: ShareWindow
afterEach(async () => {
  window_.close()
  await new Promise((resolve) => setTimeout(resolve, 0))
})

async function opened(scene: string, artifact = trip, name = "Trip planner") {
  window_ = shareWindow(scene)
  await window_.show(<ShareBoxHost />)
  await act(async () => openShareBox({ artifact, name }))
  return window_
}

const changes = () => window_.sent.map(({ change }) => change)

describe("the Share box", () => {
  it.each([
    ["publish-new", "Publish Trip planner"],
    ["publish-live", "Version 3 is live."],
    ["publish-down", "Trip planner isn’t published"],
    ["publish-sign-in", "Sign in to publish"],
    ["limits-paused", "Publishing is paused"],
    ["limits-reached", "You’ve published 10 of 10"],
  ])("[PAGEUI-001|test|standing-screens] %s shows its screen", async (scene, words) => {
    await opened(scene)
    expect(said()).toContain(words)
  })

  it("[PAGEUI-001|test|people-not-yet] manages a page whose people the gateway cannot list yet", async () => {
    window_ = shareWindow("app-unused")
    window_.replace({
      people: () => Promise.reject(new CloudRefused({ kind: "not_available" })),
    })
    await window_.show(<ShareBoxHost />)
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    expect(said()).toContain("Version 3 is live.")
    await press("tab", "People")
    expect(said()).toContain("Adding people isn’t available yet.")
    expect(maybe("textbox", "Add someone by email")).toBeUndefined()
    await press("tab", "Link")
    await pick("Who can open it", "Only people you add")
    expect(said()).toContain("People already on the page keep access.")
    await press("button", "Make private")
    expect(changes().map(({ kind }) => kind)).toEqual(["make_private"])
  })

  it("[PAGEUI-001|test|not-read-yet] never calls an unread or failed answer not published", async () => {
    window_ = shareWindow("publish-new")
    window_.setWeather({ kind: "slow" })
    await window_.show(
      <>
        <ShareBoxHost />
        <ArtifactSharing artifact={trip}>
          <ShareAction name="Trip planner" onLeave={() => {}} />
        </ArtifactSharing>
      </>,
    )
    expect(maybe("button", "Publish")).toBeUndefined()
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    expect(said()).toContain("Loading…")
    expect(maybe("button", "Publish")).toBeUndefined()
    window_.setWeather({ kind: "offline" })
    await window_.passTime()
    await window_.passTime()
    await window_.close()
    window_ = shareWindow("publish-new")
    window_.setWeather({ kind: "malformed" })
    await window_.show(<ShareBoxHost />)
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    expect(said()).toContain("Nessa Cloud didn’t answer.")
    expect(said()).not.toContain("may have gone through")
    expect(maybe("button", "Publish")).toBeUndefined()
    window_.setWeather({ kind: "fine" })
    await press("button", "Try again")
    expect(maybe("button", "Publish")).toBeDefined()
  })

  it("[PAGEUI-002|test|first-app] publishes an app to anyone at the address it showed", async () => {
    await opened("publish-new")
    expect(named("textbox", "Address").getAttribute("value")).toBe("trip-planner")
    expect(said()).toContain("Everyone")
    expect(changes()).toEqual([])
    await press("button", "Publish")
    expect(changes()).toEqual([
      expect.objectContaining({
        kind: "publish",
        artifact: trip,
        version: 3,
        to: { access: "public", name: "trip-planner" },
      }),
    ])
    expect(said()).toContain("Version 3 is live.")
    expect(said()).toContain("trip-planner-sam.nessa.page")
  })

  it("[PAGEUI-002|test|first-doc] offers an address only when anyone may open it", async () => {
    await opened("publish-new")
    await pick("Who can open it", "Only people you add")
    expect(maybe("textbox", "Address")).toBeUndefined()
    await press("button", "Publish")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "publish", to: { access: "private" } }),
    ])
    expect(said()).toContain("nessa.page/p/")
  })

  const settle = async () => {
    await act(async () => new Promise((done) => setTimeout(done)))
    await window_.passTime()
  }

  it("[PAGEUI-010|test|publish-opens-the-key] opens the account key here before it publishes privately, and publishes once", async () => {
    const yes = "Yes, it’s the same"
    await opened("publish-new-computer")
    await pick("Who can open it", "Only people you add")
    await press("button", "Publish")
    await settle()
    expect(isOff("button", "Waiting for your key…")).toBe(true)
    expect(changes()).toEqual([])
    await press("button", "Ask my devices")
    await settle()
    await vi.waitFor(async () => {
      await settle()
      expect(isOff("button", yes)).toBe(false)
    })
    await press("button", yes)
    await settle()
    await settle()
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "publish", to: { access: "private" } }),
    ])
    expect(said()).toContain("nessa.page/p/")
  })

  it("[PAGEUI-010|test|key-put-off] publishes nothing when the key is put off, and a public page never asks for it", async () => {
    await opened("publish-new-computer")
    await pick("Who can open it", "Only people you add")
    await press("button", "Publish")
    await settle()
    const [, step] = document.querySelectorAll<HTMLElement>("[role=dialog]")
    await act(async () =>
      [...(step?.querySelectorAll("button") ?? [])]
        .find((each) => nameOf(each) === "Close")
        ?.click(),
    )
    await settle()
    expect(document.querySelectorAll("[role=dialog]")).toHaveLength(1)
    expect(changes()).toEqual([])
    expect(isOff("button", "Publish")).toBe(false)
    await pick("Who can open it", "Everyone")
    await press("button", "Publish")
    expect(changes()).toEqual([
      expect.objectContaining({
        kind: "publish",
        to: expect.objectContaining({ access: "public" }),
      }),
    ])
    await pick("Who can open it", "Only people you add")
    await press("button", "Make private")
    await settle()
    expect(maybe("button", "Ask my devices")).toBeDefined()
    expect(changes()).toHaveLength(1)
  })

  it("[PAGEUI-010|test|key-of-its-computer] asks the artifact's own computer for the key", async () => {
    const asked: string[] = []
    const elsewhere = sampleCloudScene("?cloud=publish-new-computer")
    if (!elsewhere) throw new Error("the sample scene is missing")
    const { publish: _publish, ...there } = sampleCloud(elsewhere, {
      now: () => 0,
      after: () => () => {},
    })
    window_ = shareWindow("publish-new", {
      on: (gatewayId) => {
        asked.push(gatewayId)
        return there
      },
    })
    await window_.show(<ShareBoxHost />)
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    await pick("Who can open it", "Only people you add")
    await press("button", "Publish")
    await settle()
    expect(new Set(asked)).toEqual(new Set(["local"]))
    expect(maybe("button", "Ask my devices")).toBeDefined()
    expect(changes()).toEqual([])
  })

  it("[PAGEUI-012|test|typed-email-stays] keeps a half-typed address while another tab shows", async () => {
    window_ = shareWindow("publish-live")
    await window_.show(<ShareBoxHost />)
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    await press("tab", "People")
    await type("Add someone by email", "ana@exam")
    await press("tab", "Link")
    await press("tab", "People")
    expect(named("textbox", "Add someone by email")).toHaveProperty("value", "ana@exam")
  })

  it("[PAGEUI-013|test|first-by-link] publishes with a link once this computer holds the key, and shows the link to copy", async () => {
    await opened("publish-new")
    await pick("Who can open it", "Anyone with the link")
    expect(maybe("textbox", "Address")).toBeUndefined()
    await press("button", "Publish")
    await settle()
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "publish", to: { access: "link" } }),
    ])
    expect(said()).toContain(".nessa.page/_nessa/link/")
    expect(said()).not.toContain("#key=")
    expect(maybe("switch", "Let others make their own copy")).toBeUndefined()
  })

  it("[PAGEUI-013|test|make-link-only] asks before a page opens by link, and changes nothing until then", async () => {
    await opened("app-unused")
    await pick("Who can open it", "Anyone with the link")
    expect(said()).toContain("Make Trip planner link only?")
    expect(said()).toContain("The public address stops working")
    await press("button", "Cancel")
    expect(changes()).toEqual([])
    await pick("Who can open it", "Anyone with the link")
    await press("button", "Make link only")
    await settle()
    expect(changes()).toEqual([expect.objectContaining({ kind: "make_link_only" })])
    expect(isOff("button", "Who can open it: Anyone with the link")).toBe(false)
  })

  it("[PAGEUI-013|test|link-ends-with-the-choice] says that the link stops working before the page goes public", async () => {
    await opened("page-by-link")
    await pick("Who can open it", "Everyone")
    expect(said()).toContain("The link you have now stops working.")
    expect(changes()).toEqual([])
  })

  it("[PAGEUI-013|test|new-link] makes a new link only when asked, and then shows that one", async () => {
    await opened("page-by-link")
    const before = said()
    await press("button", "New link…")
    expect(said()).toContain("The link you have now stops working")
    await press("button", "Cancel")
    expect(changes()).toEqual([])
    await press("button", "New link…")
    await press("button", "Make new link")
    expect(changes()).toEqual([expect.objectContaining({ kind: "renew_link" })])
    expect(said()).toContain("/_nessa/link/")
    expect(said()).not.toBe(before)
    expect(said()).not.toContain("Make a new link for")
  })

  it("[PAGEUI-013|test|link-not-here] says when the link can't be shown, and offers no address in its place", async () => {
    window_ = shareWindow("page-by-link")
    const standing = window_.source.standing
    vi.spyOn(window_.source, "standing").mockImplementation(async (artifact) => {
      const read = await standing(artifact)
      if (read.kind !== "page") return read
      const { link: _missing, ...page } = read.page
      return { ...read, page }
    })
    await window_.show(<ShareBoxHost />)
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    expect(said()).toContain("The link can’t be shown right now.")
    expect(said()).not.toContain("nessa.page")
    expect(maybe("button", "Copy link")).toBeUndefined()
  })

  it("[PAGEUI-010|test|key-wait-is-said] says that it waits for the key", async () => {
    window_ = shareWindow("publish-new")
    await window_.show(<ShareBoxHost />)
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    await pick("Who can open it", "Only people you add")
    window_.setWeather({ kind: "slow" })
    await press("button", "Publish")
    expect(isOff("button", "Waiting for your key…")).toBe(true)
  })

  it("[PAGEUI-001|test|sign-in-on-its-computer] opens Accounts for the computer that holds the artifact", async () => {
    const opened: unknown[] = []
    const stop = desktopEventBus.on("open-settings", (at) => opened.push(at))
    try {
      window_ = shareWindow("publish-sign-in")
      await window_.show(<ShareBoxHost />)
      await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
      await press("button", "Sign in with Nessa")
      expect(opened).toEqual([{ tab: "accounts", environment: "local" }])
    } finally {
      stop()
    }
  })

  describe("closed while a press is on its way", () => {
    const closeQuestion = () =>
      act(async () =>
        [...document.querySelectorAll<HTMLElement>("[role=dialog] button")]
          .find((each) => each.textContent === "Close")
          ?.click(),
      )
    const leave = async () => {
      for (let left = 0; left < 3 && document.querySelector("[role=dialog]"); left += 1)
        await act(async () =>
          document.activeElement?.dispatchEvent(
            new KeyboardEvent("keydown", {
              key: "Escape",
              bubbles: true,
              cancelable: true,
            }),
          ),
        )
      expect(document.querySelector("[role=dialog]")).toBeNull()
    }
    const showBoth = () =>
      window_.show(
        <>
          <ShareBoxHost />
          <ArtifactSharing artifact={trip}>
            <ShareAction name="Trip planner" onLeave={() => {}} />
          </ArtifactSharing>
        </>,
      )
    const refusing = () => {
      let refuse = () => {}
      window_.replace({
        change: () =>
          new Promise((_, reject) => {
            refuse = () => reject(new CloudRefused({ kind: "not_allowed" }))
          }),
      })
      return () => act(async () => refuse())
    }

    it.each(["chat", "toolbar"])(
      "[PAGEUI-003|test|closed-on-the-way] still goes private when opened from the %s",
      async (from) => {
        window_ = shareWindow("app-unused")
        await (from === "chat" ? window_.show(<ShareBoxHost />) : showBoth())
        await (from === "chat"
          ? act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
          : press("button", "Share"))
        await pick("Who can open it", "Only people you add")
        await press("checkbox", "Maya")
        await press("checkbox", "Tom")
        window_.setWeather({ kind: "slow" })
        await press("button", "Make private")
        for (let wait = 0; wait < 8 && window_.sent.length === 0; wait += 1)
          await window_.passTime()
        expect(changes().map(({ kind }) => kind)).toEqual(["remove_person"])
        await closeQuestion()
        await leave()
        for (let wait = 0; wait < 12; wait += 1) await window_.passTime()
        window_.setWeather({ kind: "fine" })
        expect(changes().map(({ kind }) => kind)).toEqual([
          "remove_person",
          "remove_person",
          "make_private",
        ])
        expect((await window_.source.page(tripPage)).access).toBe("private")
        expect(window_.told()).toEqual([])
      },
    )

    it("[PAGEUI-003|test|closed-on-the-way] sends nothing more once a lost answer is put aside with the question closed", async () => {
      window_ = shareWindow("app-unused")
      await window_.show(<ShareBoxHost />)
      await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
      await pick("Who can open it", "Only people you add")
      await press("checkbox", "Maya")
      const sent: string[] = []
      let lose = () => {}
      window_.replace({
        change: (_, { kind }) =>
          new Promise((_give, reject) => {
            sent.push(kind)
            lose = () => reject(new CloudRefused({ kind: "unanswered" }))
          }),
      })
      await press("button", "Make private")
      await settle()
      await closeQuestion()
      await act(async () => lose())
      await press("button", "See what’s there now")
      await settle()
      await leave()
      await settle()
      expect(sent).toEqual(["remove_person"])
    })

    it("[PAGEUI-005|test|told-after-closing] tells a refusal that nothing on the screen shows, once", async () => {
      window_ = shareWindow("app-unused")
      await showBoth()
      await press("button", "Share")
      await pick("Who can open it", "Only people you add")
      const refuse = refusing()
      await press("button", "Make private")
      await closeQuestion()
      await leave()
      expect(window_.told()).toEqual([])
      await refuse()
      expect(window_.told()).toEqual([
        expect.objectContaining({
          title: "Couldn’t make Trip planner private",
          body: "You can’t do this here.",
          repeats: 0,
        }),
      ])
    })

    it("[PAGEUI-005|test|told-after-closing] says nothing twice while the box shows the refusal", async () => {
      window_ = shareWindow("app-unused")
      await showBoth()
      await press("button", "Share")
      await pick("Who can open it", "Only people you add")
      const refuse = refusing()
      await press("button", "Make private")
      await refuse()
      expect(said()).toContain("You can’t do this here.")
      expect(window_.told()).toEqual([])
    })

    it("[PAGEUI-005|test|told-after-closing] a lost answer says it may have gone through", async () => {
      window_ = shareWindow("publish-live")
      await window_.show(<ShareBoxHost />)
      await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
      let lose = () => {}
      window_.replace({
        change: () =>
          new Promise((_, reject) => {
            lose = () =>
              reject(new CloudRefused({ kind: "unanswered", runId: "7K2MQ4RT9XWB" }))
          }),
      })
      await press("switch", "Let others make their own copy")
      await leave()
      await act(async () => lose())
      expect(window_.told()).toEqual([
        expect.objectContaining({
          title: "Look at Trip planner again",
          body: "Nessa Cloud didn’t answer, so a changed rule may have gone through. Error code 7K2M-Q4RT-9XWB.",
          details: "7K2M-Q4RT-9XWB",
        }),
      ])
    })

    it("[PAGEUI-005|test|one-press-per-page] reopening from the chat shows the press that is on its way", async () => {
      window_ = shareWindow("publish-new")
      await window_.show(<ShareBoxHost />)
      const open = () =>
        act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
      await open()
      window_.setWeather({ kind: "slow" })
      await press("button", "Publish")
      await leave()
      await open()
      expect(maybe("button", "Publish")).toBeUndefined()
      expect(isOff("button", "Publishing…")).toBe(true)
      for (let wait = 0; wait < 6; wait += 1) await window_.passTime()
      expect(said()).toContain("Version 3 is live.")
      expect(changes()).toHaveLength(1)
    })
  })

  describe("with the vault locked", () => {
    const locked = () => Promise.reject(new CloudRefused({ kind: "locked" }))
    const unlockWith = async (password: string) => {
      const field = document.querySelector<HTMLInputElement>("[data-vault-dialog] input")
      if (!field) throw new Error(`No vault dialog in: ${said()}`)
      await act(async () => {
        Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, "value")?.set?.call(
          field,
          password,
        )
        field.dispatchEvent(new Event("input", { bubbles: true }))
      })
      const [form] = document.querySelectorAll("[data-vault-dialog] form")
      await act(async () => (form as HTMLFormElement).requestSubmit())
      await settle()
    }
    async function lockedWindow() {
      window_ = shareWindow("publish-new")
      const vault = new PretendVault("7391", 1)
      await window_.show(
        <VaultProvider source={vault} dialog={VaultDialog}>
          <ShareBoxHost />
        </VaultProvider>,
      )
      return vault
    }
    const open = () =>
      act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))

    it("[PAGEUI-011|test|unlock-to-read] unlocks from the box and then shows the page", async () => {
      const vault = await lockedWindow()
      const { standing } = window_.source
      window_.replace({
        standing: (artifact) =>
          vault.state === "unlocked" ? standing(artifact) : locked(),
      })
      await open()
      expect(said()).toContain("Unlock your Nessa vault first.")
      expect(maybe("button", "Try again")).toBeUndefined()
      await press("button", "Unlock")
      await press("button", "Later")
      await settle()
      expect(said()).toContain("Unlock your Nessa vault first.")
      await press("button", "Unlock")
      await unlockWith("7391")
      expect(vault.state).toBe("unlocked")
      expect(said()).toContain("Publish Trip planner")
      expect(changes()).toEqual([])
    })

    it("[PAGEUI-011|test|unlock-after-a-press] sends nothing by itself after a refused press is unlocked", async () => {
      const vault = await lockedWindow()
      const { change } = window_.source
      window_.replace({
        change: (id, next) => (vault.state === "unlocked" ? change(id, next) : locked()),
      })
      await open()
      await press("button", "Publish")
      expect(said()).toContain("Unlock your Nessa vault first.")
      await press("button", "Unlock")
      await unlockWith("7391")
      expect(said()).not.toContain("Unlock your Nessa vault first.")
      expect(changes()).toEqual([])
      await press("button", "Publish")
      expect(changes().map(({ kind }) => kind)).toEqual(["publish"])
    })

    it("[PAGEUI-011|test|unlock-and-retry] retries the same press when its answer was lost before the vault locked", async () => {
      const vault = await lockedWindow()
      const { change } = window_.source
      const ids: string[] = []
      window_.replace({
        change: (id, next) => {
          ids.push(id)
          if (ids.length === 1)
            return Promise.reject(new CloudRefused({ kind: "unanswered" }))
          return vault.state === "unlocked" ? change(id, next) : locked()
        },
      })
      await open()
      await press("button", "Publish")
      await press("button", "Try again")
      expect(said()).toContain(
        "this may have gone through. Unlock your Nessa vault first.",
      )
      await press("button", "Unlock")
      await unlockWith("7391")
      expect(new Set(ids).size).toBe(1)
      expect(ids).toHaveLength(3)
      expect(changes().map(({ kind }) => kind)).toEqual(["publish"])
    })
  })

  it("[PAGEUI-002|test|address-faults] says what is wrong with an address and holds Publish", async () => {
    await opened("publish-new")
    for (const [typed, fault] of [
      ["", "Needs a name"],
      ["a".repeat(31), "At most 30 letters"],
      ["trip-", "Can’t end with a dash"],
    ] as const) {
      await type("Address", typed)
      expect(said()).toContain(fault)
      expect(isOff("button", "Publish")).toBe(true)
    }
    await type("Address", "Our Trip")
    expect(isOff("button", "Publish")).toBe(false)
  })

  it("[PAGEUI-002|test|address-taken] says an address is taken until another is typed", async () => {
    await opened("publish-new")
    await type("Address", "lisbon-notes")
    await press("button", "Publish")
    expect(said()).toContain("Taken")
    expect(isOff("button", "Publish")).toBe(true)
    await type("Address", "lisbon-trip")
    expect(said()).not.toContain("Taken")
    await press("button", "Publish")
    expect(said()).toContain("lisbon-trip-sam.nessa.page")
  })

  it("[PAGEUI-004|test|asked-first] changes nothing until going public or private is agreed", async () => {
    await opened("doc-share", notes, "Lisbon notes")
    await pick("Who can read it", "Everyone")
    expect(said()).toContain("Make Lisbon notes public?")
    await press("button", "Cancel")
    expect(changes()).toEqual([])
    expect(said()).toContain("End-to-end encrypted.")
  })

  it("[PAGEUI-004|test|make-public] goes public at the address shown and then shows its link", async () => {
    await opened("doc-share", notes, "Lisbon notes")
    await pick("Who can read it", "Everyone")
    expect(said()).toContain("Anyone will be able to read it")
    await press("button", "Make public")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "make_public", name: "lisbon-notes" }),
    ])
    expect(said()).toContain("lisbon-notes-sam.nessa.page")
    expect(said()).toContain("People sign in to edit.")
  })

  it("[PAGEUI-003|test|make-private] removes who is left out, then goes private", async () => {
    await opened("doc-live", notes, "Lisbon notes")
    await pick("Who can read it", "Only people you add")
    await press("checkbox", "Tom")
    await press("checkbox", "Rita")
    await press("button", "Make private")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "remove_person", personId: "tom" }),
      expect.objectContaining({ kind: "remove_person", personId: "rita" }),
      expect.objectContaining({ kind: "make_private" }),
    ])
    expect(said()).toContain("End-to-end encrypted.")
    expect(said()).toContain("Maya")
    expect(said()).not.toContain("Tom")
  })

  it("[PAGEUI-003|test|shared-content-stays] offers no switch for an app with shared content, and says why", async () => {
    const why = "This can’t be changed right now for an app with shared content."
    await opened("publish-live")
    expect(isOff("button", "Who can open it: Everyone")).toBe(true)
    expect(said()).toContain(why)
    await window_.close()
    await opened("app-unused")
    expect(said()).not.toContain(why)
    await pick("Who can open it", "Only people you add")
    await press("button", "Make private")
    expect(changes()).toEqual([expect.objectContaining({ kind: "make_private" })])
    expect(said()).toContain("nessa.page/p/")
  })

  it("[PAGEUI-005|test|shows-what-was-pressed] shows the press and takes no other while it is open", async () => {
    const copies = "Let others make their own copy"
    await opened("publish-live")
    window_.setWeather({ kind: "slow" })
    await press("switch", copies)
    expect(named("switch", copies).getAttribute("aria-checked")).toBe("true")
    expect(isOff("switch", copies)).toBe(true)
    expect(isOff("switch", "Use it together, live")).toBe(true)
    window_.setWeather({ kind: "fine" })
    await window_.passTime()
    expect(isOff("switch", copies)).toBe(false)
    expect(named("switch", copies).getAttribute("aria-checked")).toBe("true")
    expect(changes()).toHaveLength(1)
  })

  it("[PAGEUI-005|test|anyone-role-pressed] shows the role picked for everyone while it is open", async () => {
    await opened("publish-live")
    await press("tab", "People")
    const shown = () =>
      document
        .querySelector("[aria-label^='What everyone can do: ']")
        ?.getAttribute("aria-label")
    const before = shown()
    window_.setWeather({ kind: "lost" })
    await pick("What everyone can do", "Can view")
    expect(before).not.toContain("Can view")
    expect(shown()).toContain("Can view")
  })

  it("[PAGEUI-005|test|refused-goes-back] goes back to what is true and says why", async () => {
    const together = "Use it together, live"
    await opened("build-member")
    expect(named("switch", together).getAttribute("aria-checked")).toBe("true")
    await press("switch", together)
    expect(named("switch", together).getAttribute("aria-checked")).toBe("true")
    expect(said()).toContain("You can’t do this here.")
  })

  it("[PAGEUI-005|test|lost-offers-again] offers the same press again when an answer is lost", async () => {
    const copies = "Let others make their own copy"
    await opened("publish-live")
    window_.setWeather({ kind: "lost" })
    await press("switch", copies)
    expect(said()).toContain("so this may have gone through")
    expect(isOff("switch", "Use it together, live")).toBe(true)
    window_.setWeather({ kind: "fine" })
    await press("button", "Try again")
    expect(said()).not.toContain("so this may have gone through")
    expect(new Set(window_.sent.map(({ id }) => id)).size).toBe(1)
    expect(window_.sent).toHaveLength(2)
  })

  it("[PAGEUI-006|test|ready-version] keeps people on the old version until Update", async () => {
    await opened("publish-update")
    expect(said()).toContain("Version 4 is ready")
    expect(said()).toContain("People still see version 3.")
    expect(changes()).toEqual([])
  })

  it("[PAGEUI-006|test|updated] makes the newer version live on Update", async () => {
    await opened("publish-update")
    await press("button", "Update")
    expect(changes()).toEqual([expect.objectContaining({ kind: "update", version: 4 })])
    expect(said()).toContain("Version 4 is live.")
    expect(said()).not.toContain("is ready")
  })

  it("[PAGEUI-007|test|delete-other-artifact] makes room by deleting another page, then offers to publish", async () => {
    await opened("limits-reached")
    await press("button", "Delete Bill split…")
    expect(said()).toContain("Delete Bill split?")
    expect(changes()).toEqual([])
    await press("button", "Delete")
    expect(changes()).toEqual([
      expect.objectContaining({ kind: "delete", pageId: "page-bill-split" }),
    ])
    expect(said()).toContain("Publish Trip planner")
  })

  it("[PAGEUI-008|test|settings-place] leads from an open artifact to its page's settings", async () => {
    window_ = shareWindow("publish-live")
    const went: (SidebarViewEvent | "left")[] = []
    const dispatch = vi.fn((event: SidebarViewEvent) => void went.push(event))
    await window_.show(
      <SidebarViewProvider value={{ state: initialSidebarView, dispatch }}>
        <ArtifactSharing artifact={trip}>
          <ShareAction name="Trip planner" onLeave={() => void went.push("left")} />
        </ArtifactSharing>
      </SidebarViewProvider>,
    )
    await press("button", "Share")
    await press("button", "All settings")
    expect(went).toEqual([
      "left",
      { type: "showLibrary", at: { page: "page-trip-planner" } },
    ])
    expect(document.querySelector("[role=dialog]")).toBeNull()
  })

  it("[PAGEUI-003|test|private-elsewhere] says who still has access when the page went private elsewhere", async () => {
    await opened("doc-live", notes, "Lisbon notes")
    await pick("Who can read it", "Only people you add")
    await press("checkbox", "Tom")
    const { pageId, change: over } = await window_.source.page("page-lisbon-notes")
    await act(async () =>
      window_.source.change("elsewhere", { kind: "make_private", pageId, over }),
    )
    expect(said()).toContain("made private somewhere else")
    await press("button", "Remove them")
    expect(changes().slice(1)).toEqual([
      expect.objectContaining({ kind: "remove_person", personId: "tom" }),
    ])
    expect(document.querySelectorAll("[role=dialog]")).toHaveLength(1)
    expect(said()).toContain("End-to-end encrypted.")
  })

  it("[PAGEUI-001|test|down-brings-back] a page taken down comes back at the version people saw", async () => {
    await opened("publish-live")
    const { pageId, change: over, releaseId } = await window_.source.page(tripPage)
    await act(async () =>
      window_.source.change("elsewhere", { kind: "take_down", pageId, over }),
    )
    expect(said()).toContain("Trip planner isn’t published")
    await press("button", "Publish again")
    expect(changes().at(-1)).toMatchObject({ kind: "make_live", releaseId })
    expect(said()).toContain("Version 3 is live.")
  })

  it("[PAGEUI-006|test|down-with-newer] a newer version is its own choice on a page taken down", async () => {
    await opened("publish-update")
    const { pageId, change: over } = await window_.source.page(tripPage)
    await act(async () =>
      window_.source.change("elsewhere", { kind: "take_down", pageId, over }),
    )
    expect(maybe("button", "Publish version 3")).toBeDefined()
    await press("button", "Publish version 4")
    expect(changes().at(-1)).toMatchObject({ kind: "update", version: 4 })
  })

  it("[PAGEUI-006|test|clash-first] offers no Update over someone else's version", async () => {
    await opened("build-merge")
    expect(said()).toContain("Two versions need merging")
    expect(maybe("button", "Update")).toBeUndefined()
  })

  it("[DEVRUN-008|test|code-beside-the-error] shows the code of an outage beside it", async () => {
    await opened("publish-live")
    window_.replace({
      change: () =>
        Promise.reject(new CloudRefused({ kind: "unavailable", runId: "7K2MQ4RT9XWB" })),
    })
    await press("switch", "Let others make their own copy")
    expect(said()).toContain("Error code 7K2M-Q4RT-9XWB")
  })

  it("[DEVRUN-008|test|no-code-for-a-refusal] shows no code beside a refusal", async () => {
    await opened("publish-live")
    const refusal = inRun({ kind: "not_allowed" }, "7K2MQ4RT9XWB")
    window_.replace({ change: () => Promise.reject(new CloudRefused(refusal)) })
    await press("switch", "Let others make their own copy")
    expect(said()).toContain("You can’t do this here.")
    expect(said()).not.toContain("Error code")
  })

  it("[PAGEUI-005|test|failed-reread] says when what is shown could not be read again", async () => {
    const copies = "Let others make their own copy"
    await opened("publish-live")
    const { pageId, change: over } = await window_.source.page(tripPage)
    window_.setWeather({ kind: "malformed" })
    await act(async () =>
      window_.source
        .change("elsewhere", { kind: "take_down", pageId, over })
        .catch(() => {}),
    )
    await window_.passTime()
    expect(said()).toContain("Nessa Cloud didn’t answer.")
    expect(maybe("switch", copies)).toBeDefined()
    window_.setWeather({ kind: "fine" })
    await press("button", "Try again")
    expect(said()).not.toContain("Nessa Cloud didn’t answer.")
  })

  it("[PAGEUI-005|test|refused-goes-back] keeps the email of an invite that was refused", async () => {
    await opened("build-member")
    await press("tab", "People")
    await type("Add someone by email", "ana@example.com")
    await press("button", "Add")
    expect(said()).toContain("You can’t do this here.")
    expect(named("textbox", "Add someone by email")).toHaveProperty(
      "value",
      "ana@example.com",
    )
  })

  it("[PAGEUI-004|test|asked-first] gives the keyboard to the message field in use when an asked box closes", async () => {
    window_ = shareWindow("app-unused")
    const composer = (words: string, focused: boolean) => (
      <div {...(focused ? { "data-pane-focused": "" } : {})}>
        <div className="desktop-composer">
          <div data-composer-field tabIndex={0} aria-label={words} />
        </div>
      </div>
    )
    await window_.show(
      <>
        {composer("Other chat", false)}
        {composer("This chat", true)}
        <ShareBoxHost />
      </>,
    )
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    await press("button", "Close")
    await vi.waitFor(() =>
      expect(document.activeElement?.getAttribute("aria-label")).toBe("This chat"),
    )
  })

  it("[PAGEUI-004|test|asked-first] gives the keyboard back to Share after a dialog that followed another", async () => {
    window_ = shareWindow("app-unused")
    await window_.show(
      <ArtifactSharing artifact={trip}>
        <ShareAction name="Trip planner" onLeave={() => {}} />
      </ArtifactSharing>,
    )
    named("button", "Share").focus()
    await press("button", "Share")
    await pick("Who can open it", "Only people you add")
    await press("button", "Cancel")
    await press("button", "Close")
    await vi.waitFor(() => expect(document.activeElement).toBe(named("button", "Share")))
  })

  it("[PAGEUI-006|test|clash-first] asks the agent to merge from the box, and says it is under way", async () => {
    await opened("build-merge")
    await press("button", "Merge…")
    expect(said()).toContain("published first")
    await press("button", "Merge with agent")
    expect(changes()).toEqual([expect.objectContaining({ kind: "merge" })])
    expect(said()).toContain("Your agent is putting both changes together.")
  })

  it("[PAGEUI-006|test|draft-above-app] shows an app's open draft, and nothing without one", async () => {
    const app = (
      <ArtifactSharing artifact={trip}>
        <ShareAction name="Trip planner" onLeave={() => {}} />
        <ArtifactDraft />
      </ArtifactSharing>
    )
    window_ = shareWindow("build-draft")
    const standing = vi.spyOn(window_.source, "standing")
    await window_.show(app)
    await vi.waitFor(() => expect(named("button", "Publish draft")).toBeDefined())
    expect(standing).toHaveBeenCalledTimes(1)
    await window_.close()
    window_ = shareWindow("publish-live")
    await window_.show(app)
    expect(maybe("button", "Publish draft")).toBeUndefined()
  })

  it("[PAGEUI-005|test|settled-anywhere] a draft that went live without an answer leaves the box free", async () => {
    window_ = shareWindow("build-draft")
    await window_.show(
      <ArtifactSharing artifact={trip}>
        <ShareAction name="Trip planner" onLeave={() => {}} />
        <ArtifactDraft />
      </ArtifactSharing>,
    )
    await vi.waitFor(() => expect(named("button", "Publish draft")).toBeDefined())
    const { change } = window_.source
    window_.replace({
      change: async (id, asked) => {
        await change(id, asked)
        throw new CloudRefused({ kind: "unanswered" })
      },
    })
    await press("button", "Publish draft")
    expect(maybe("button", "Publish draft")).toBeUndefined()
    await press("button", "Share")
    expect(said()).toContain("is live")
    expect(maybe("button", "Try again")).toBeUndefined()
    expect(isOff("switch", "Let others make their own copy")).toBe(false)
  })

  it("[PAGEUI-005|test|one-owner] a box opened from the chat shares the open artifact's read and press", async () => {
    window_ = shareWindow("publish-live")
    const standing = vi.spyOn(window_.source, "standing")
    await window_.show(
      <>
        <ShareBoxHost />
        <ArtifactSharing artifact={trip}>
          <ShareAction name="Trip planner" onLeave={() => {}} />
        </ArtifactSharing>
      </>,
    )
    await act(async () => openShareBox({ artifact: trip, name: "Trip planner" }))
    expect(standing).toHaveBeenCalledTimes(1)
    window_.replace({
      change: async () => {
        throw new CloudRefused({ kind: "unanswered" })
      },
    })
    await press("switch", "Let others make their own copy")
    await press("button", "Close")
    await press("button", "Share")
    expect(maybe("button", "Try again")).toBeDefined()
    expect(isOff("switch", "Let others make their own copy")).toBe(true)
  })

  it("[PAGEUI-006|test|merged-over-stale-ready] publishes the merged version", async () => {
    await opened("build-merged")
    await press("button", "Update")
    const standing = changes().at(-1)
    expect(standing).toMatchObject({ kind: "update", version: 5 })
  })

  it("[PAGEUI-003|test|question-ends-with-page] drops the question when the page is taken down meanwhile", async () => {
    await opened("app-unused")
    await pick("Who can open it", "Only people you add")
    const { pageId, change: over } = await window_.source.page(tripPage)
    await act(async () =>
      window_.source.change("elsewhere", { kind: "take_down", pageId, over }),
    )
    await press("button", "Publish again")
    expect(said()).toContain("Version 3 is live.")
    expect(said()).not.toContain("private?")
  })

  it.each(["lost", "slow"] as const)(
    "[PAGEUI-005|test|own-press-stays-own] never says the person's own %s press was someone else's",
    async (kind) => {
      await opened("app-unused")
      await pick("Who can open it", "Only people you add")
      const { change } = window_.source
      const landed = async (id: string, asked: PageChange) => {
        await change(id, asked)
        if (kind === "lost") throw new CloudRefused({ kind: "unanswered" })
        await new Promise<never>(() => {})
      }
      window_.replace({ change: landed })
      await press("button", "Make private")
      expect(said()).toContain("Make Trip planner private?")
      expect(said()).not.toContain("somewhere else")
      expect(maybe("button", "Remove them")).toBeUndefined()
      expect(maybe("button", kind === "slow" ? "Close" : "Cancel")).toBeDefined()
    },
  )
})
