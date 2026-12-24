import type { PluginReview, InstalledPlugin } from "@nessa/client/internal"
import { productBounds } from "@nessa/client/internal"
import { answeringClient, losing, refusing, type Answers } from "@nessa/client/testing"
import { expect, it } from "vitest"
import {
  addRefusalWords,
  catalogueUnreadWords,
  goneFrom,
  installedAppsGateway,
  permissionRefusalWords,
  permissionUntouched,
  refusalWords,
  unloadedDetails,
} from "./installed-apps-gateway"

const digest = "a".repeat(64)
const app: InstalledPlugin = {
  pluginId: "notes",
  packageVersion: "1.0.0",
  digest,
  views: [],
  commands: [],
}
const review: PluginReview = {
  pluginId: "notes",
  packageVersion: "1.0.0",
  entrypoint: "index.html",
  assetCount: 1,
  digest,
  requestedCapabilities: [],
  desktop: [],
  views: [],
  trust: "local",
}
const pkg = {
  manifest: btoa("{}"),
  assets: [{ path: "index.html", bytes: btoa("a".repeat(400_000)) }],
}
const held = "11111111-1111-4111-8111-111111111111"

const hex = async (bytes: Uint8Array<ArrayBuffer>) =>
  [...new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))]
    .map((byte) => byte.toString(16).padStart(2, "0"))
    .join("")

function apps(answers: Answers, holding = new Uint8Array(0)) {
  const received: string[] = []
  const { calls, asked } = answeringClient({
    "plugins.beginTransfer": () => ({ transferId: held }),
    "plugins.writeTransfer": ({ offset, data, last }) => {
      received.push(atob(data))
      return { received: offset + atob(data).length, complete: last }
    },
    "plugins.readTransfer": ({ offset, maxBytes }) => ({
      offset,
      data: btoa(String.fromCharCode(...holding.subarray(offset, offset + maxBytes))),
    }),
    ...answers,
  })
  return {
    gateway: installedAppsGateway(async () => calls),
    received: () => received.join(""),
    parts: () => received.length,
    last: () => asked.at(-1),
  }
}

it("sends a package in parts and installs the transfer that holds it", async () => {
  const { gateway, received, parts, last } = apps({
    "plugins.install": ({ requestId }) => ({ requestId, plugin: app }),
  })
  expect(
    await gateway.install(pkg, digest, "r1", {
      turnedOff: ["workspace.change"],
      mountedSidebar: true,
    }),
  ).toEqual(app)
  expect(JSON.parse(received())).toEqual(pkg)
  expect(parts()).toBe(
    Math.ceil(received().length / productBounds.maxAppTransferPartBytes),
  )
  expect(parts()).toBeGreaterThan(1)
  expect(last()).toEqual({
    method: "plugins.install",
    params: {
      requestId: "r1",
      transfer: held,
      reviewedDigest: digest,
      turnedOff: ["workspace.change"],
      mountedSidebar: true,
    },
  })
})

it("asks for approval first and names it with the update that has it", async () => {
  let approved = false
  const { gateway, last } = apps({
    "plugins.update": ({ requestId }) => ({
      requestId,
      review,
      ...(approved ? { plugin: app } : { turnedOff: [], added: ["workspace.change"] }),
    }),
  })
  expect(await gateway.update(pkg, "r1")).toEqual({
    kind: "asked",
    review,
    turnedOff: [],
    added: ["workspace.change"],
  })
  expect(last()?.params).toEqual({ requestId: "r1", transfer: held })
  approved = true
  expect(
    await gateway.update(pkg, "r2", { reviewedDigest: digest, turnedOff: [] }),
  ).toEqual({ kind: "updated", app, review })
  expect(last()?.params).toEqual({
    requestId: "r2",
    transfer: held,
    reviewedDigest: digest,
    turnedOff: [],
  })
})

it("reads a package held in parts, and refuses bytes that are not the ones named", async () => {
  const bytes = new TextEncoder().encode(JSON.stringify(pkg))
  const named = { transferId: held, size: bytes.length, digest: await hex(bytes) }
  const { gateway } = apps(
    { "plugins.getPackage": () => ({ transfer: named, review }) },
    bytes,
  )
  expect(await gateway.read("notes")).toEqual({ package: pkg, review })
  const other = apps(
    { "plugins.getCatalogPackage": () => ({ transfer: { ...named, digest }, review }) },
    bytes,
  )
  await expect(other.gateway.catalogueRead("notes", digest)).rejects.toThrow(
    "Invalid transfer response",
  )
})

it("sends a page for its starter as bytes", async () => {
  const { gateway, received, last } = apps({
    "plugins.createStarter": () => ({ package: pkg, review }),
  })
  expect(await gateway.pageStarter("notes", "1.0.0", btoa("<h1>Hi</h1>"))).toEqual({
    package: pkg,
    review,
  })
  expect(received()).toBe("<h1>Hi</h1>")
  expect(last()?.params).toEqual({
    appId: "notes",
    packageVersion: "1.0.0",
    pageTransfer: held,
  })
})

it("names the app, the press and the choice in each change", async () => {
  const mounted = { ...app, mountedSidebar: true }
  const { gateway, last } = apps({
    "plugins.list": () => ({ items: [app] }),
    "plugins.uninstall": ({ requestId, pluginId: appId }) => ({
      requestId,
      pluginId: appId,
    }),
    "plugins.setPinned": ({ requestId }) => ({ requestId, plugin: mounted }),
    "plugins.setPermission": ({ requestId }) => ({
      requestId,
      turnedOff: ["workspace.change"],
    }),
    "plugins.revokeCredentials": ({ requestId, pluginId: appId }) => ({
      requestId,
      pluginId: appId,
      revoked: 2,
    }),
    "plugins.stopSessions": ({ requestId, pluginId: appId }) => ({
      requestId,
      pluginId: appId,
      stopped: 3,
    }),
  })
  const asked = { requestId: "r1", appId: "notes" }
  expect(await gateway.installed()).toEqual([app])
  await gateway.uninstall("notes", "r1")
  expect(last()).toEqual({ method: "plugins.uninstall", params: asked })
  expect(await gateway.setMounted("notes", true, "r1")).toEqual(mounted)
  expect(last()?.params).toEqual({ ...asked, sidebar: true })
  expect(await gateway.setPermission("notes", "workspace.change", false, "r1")).toEqual([
    "workspace.change",
  ])
  expect(last()?.params).toEqual({ ...asked, permission: "workspace.change", on: false })
  expect(await gateway.revokeCredentials("notes", "r1")).toBe(2)
  expect(await gateway.stop("notes", "r1")).toBe(3)
  expect(last()).toEqual({ method: "plugins.stopSessions", params: asked })
})

const refusedBy = (code: string) =>
  apps({
    "plugins.getPackage": () => {
      throw refusing(code)
    },
  })
    .gateway.read("notes")
    .then(
      () => undefined,
      (error: unknown) => error,
    )

it("says each refusal in the app's own words", async () => {
  const gone = await refusedBy("plugin_not_installed")
  expect(goneFrom(gone)).toBe(true)
  expect(permissionUntouched(gone)).toBe(true)
  expect(refusalWords(gone)).toBe("This app isn’t installed any more.")
  expect(permissionRefusalWords(gone)).toBe("This app isn’t installed any more.")
  expect(addRefusalWords(gone, "Notes", "added")).toBe("Notes isn’t offered any more.")
  expect(unloadedDetails(gone)).toBe("plugin_not_installed")
  const forbidden = await refusedBy("not_allowed")
  expect(goneFrom(forbidden)).toBe(false)
  expect(permissionUntouched(forbidden)).toBe(true)
  expect(catalogueUnreadWords(forbidden)).toBe(
    "Only an administrator can see the plugins you could add.",
  )
})

it("leaves a change nobody answered in doubt", async () => {
  const lost = await apps({
    "plugins.setPermission": () => {
      throw losing()
    },
  })
    .gateway.setPermission("notes", "workspace.change", false, "r1")
    .catch((error: unknown) => error)
  expect(permissionUntouched(lost)).toBe(false)
  expect(permissionRefusalWords(lost)).toBe(
    "That didn’t finish, and it may be signed out. Try again.",
  )
  expect(unloadedDetails(lost)).toMatch(/closed.*1006|1006/)
})
