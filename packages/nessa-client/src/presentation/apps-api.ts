import type { RpcRequester } from "../application/session-port.js"
import {
  AppCapability,
  AppServerRuntime,
  ProductMethod,
  type AppPackage,
  type AppReview,
  type AppsIssueCredentialResult,
  type AppTransfer,
  type InstalledApp,
} from "../generated/product.js"

/**
 * The apps the person always allows: every MCP server whose app was answered
 * "Always allow this app". Such an app's messages go as the person without a
 * review until it is untrusted here. Trust is kept gateway-wide, so only the
 * owner's own surfaces may read or change it.
 */
export type AppsApi = {
  /** The servers whose apps are always allowed, in name order. */
  trusted(): Promise<readonly string[]>
  /**
   * Stop always allowing `server`'s app: its next message is reviewed again.
   * Answers whether it was always allowed.
   */
  untrust(server: string, requestId: string): Promise<boolean>
  /**
   * The starter app package for a new app, and what the gateway's verifier
   * found in it. Nothing is installed or kept. With `server`, a dynamic app:
   * a page and a program that runtime runs, which starts chats in Nessa
   * through `@nessa/client`; without, a static page.
   */
  starter(
    appId: string,
    packageVersion: string,
    server?: AppServerRuntime,
  ): Promise<CheckedAppPackage>
  /**
   * The app package for a static app whose page is `page`, base64 of an
   * HTML document, and what the gateway's verifier found in it. The page goes
   * to the gateway in parts (`apps.transferWrite`), so it may be as large as
   * the package profile allows. Nothing is installed or kept.
   */
  pageStarter(
    appId: string,
    packageVersion: string,
    page: string,
  ): Promise<CheckedAppPackage>
  /** What the gateway's verifier finds in `pkg`. Nothing is installed or kept. */
  review(pkg: AppPackage): Promise<AppReview>
  /**
   * Install `pkg`, only if its digest is `reviewedDigest`, the one the owner
   * was shown and approved. The package goes to the gateway in parts, and the
   * gateway verifies the bytes again; a package whose digest differs is
   * refused `app_review_stale` and nothing is kept.
   */
  install(
    pkg: AppPackage,
    reviewedDigest: string,
    requestId: string,
  ): Promise<InstalledApp>
  /**
   * Every installed app, in identity order, with how many conversations it
   * keeps and runs when they could be counted. Empty means none is
   * installed.
   */
  installed(): Promise<readonly InstalledApp[]>
  /** One installed app's verified package, to render it. */
  read(appId: string): Promise<CheckedAppPackage>
  /**
   * Remove one installed app and every file it holds; other apps are
   * untouched. Its credentials are revoked first.
   */
  uninstall(appId: string, requestId: string): Promise<void>
  /**
   * Issue the credential `appId` signs in with. It holds exactly what the
   * installed package requests (`AppReview.requestedCapabilities`), and any
   * credential the app held before is revoked. The secret is answered once.
   */
  issueCredential(appId: string, requestId: string): Promise<AppsIssueCredentialResult>
  /**
   * Revoke every credential issued to `appId`, then stop what it left
   * running; how many credentials were live.
   */
  revokeCredentials(appId: string, requestId: string): Promise<number>
  /**
   * Stop every running conversation `appId` started; how many. Each ends
   * stopped. The app keeps its credential and may start more.
   */
  stop(appId: string, requestId: string): Promise<number>
}

/** A package and what the gateway's verifier found in it. */
export type CheckedAppPackage = {
  readonly package: AppPackage
  readonly review: AppReview
}

const MAX_TRUSTED = 256

export function createAppsApi(session: RpcRequester): AppsApi {
  return {
    trusted: async () => {
      const answer = await session.request(ProductMethod.AppsTrusted, {})
      if (
        !isRecord(answer) ||
        Object.keys(answer).length !== 1 ||
        !Array.isArray(answer.servers) ||
        answer.servers.length > MAX_TRUSTED ||
        !answer.servers.every((server) => typeof server === "string" && server !== "")
      )
        throw new Error("Invalid trusted apps response")
      return answer.servers as string[]
    },
    untrust: async (server, requestId) => {
      const answer = await session.request(ProductMethod.AppsUntrust, {
        requestId,
        server,
      })
      if (
        !isRecord(answer) ||
        Object.keys(answer).length !== 2 ||
        answer.requestId !== requestId ||
        typeof answer.applied !== "boolean"
      )
        throw new Error("Invalid untrust app response")
      return answer.applied
    },
    starter: async (appId, packageVersion, server) =>
      checkedPackage(
        session,
        await session.request(
          ProductMethod.AppsStarter,
          server === undefined
            ? { appId, packageVersion }
            : { appId, packageVersion, server },
        ),
      ),
    pageStarter: async (appId, packageVersion, page) => {
      const pageTransfer = await sendTransfer(session, fromBase64(page))
      return checkedPackage(
        session,
        await session.request(ProductMethod.AppsStarter, {
          appId,
          packageVersion,
          pageTransfer,
        }),
      )
    },
    review: async (pkg) =>
      appReview(
        await session.request(ProductMethod.AppsReview, {
          transfer: await sendTransfer(session, packageBytes(pkg)),
        }),
      ),
    install: async (pkg, reviewedDigest, requestId) => {
      const answer = await session.request(ProductMethod.AppsInstall, {
        requestId,
        transfer: await sendTransfer(session, packageBytes(pkg)),
        reviewedDigest,
      })
      if (
        !isRecord(answer) ||
        !exactKeys(answer, ["requestId", "app"]) ||
        answer.requestId !== requestId
      )
        throw new Error("Invalid app install response")
      return installedApp(answer.app)
    },
    installed: async () => {
      const answer = await session.request(ProductMethod.AppsInstalled, {})
      if (
        !isRecord(answer) ||
        !exactKeys(answer, ["apps"]) ||
        !Array.isArray(answer.apps) ||
        answer.apps.length > MAX_INSTALLED
      )
        throw new Error("Invalid installed apps response")
      return answer.apps.map(installedApp)
    },
    read: async (appId) => {
      const checked = await checkedPackage(
        session,
        await session.request(ProductMethod.AppsRead, { appId }),
      )
      if (checked.review.appId !== appId) throw new Error("Invalid app read response")
      return checked
    },
    uninstall: async (appId, requestId) => {
      const answer = await session.request(ProductMethod.AppsUninstall, {
        requestId,
        appId,
      })
      if (
        !isRecord(answer) ||
        !exactKeys(answer, ["requestId", "appId"]) ||
        answer.requestId !== requestId ||
        answer.appId !== appId
      )
        throw new Error("Invalid app uninstall response")
    },
    issueCredential: async (appId, requestId) => {
      const answer = await session.request(ProductMethod.AppsIssueCredential, {
        requestId,
        appId,
      })
      if (
        !isRecord(answer) ||
        !exactKeys(answer, [
          "requestId",
          "appId",
          "credentialId",
          "credential",
          "expiresAt",
          "capabilities",
        ]) ||
        answer.requestId !== requestId ||
        answer.appId !== appId ||
        !text(answer.credentialId) ||
        !text(answer.credential) ||
        !Number.isSafeInteger(answer.expiresAt) ||
        (answer.expiresAt as number) < 0
      )
        throw new Error("Invalid app credential response")
      const capabilities = capabilityList(answer.capabilities)
      if (capabilities.length === 0) throw new Error("Invalid app credential response")
      return {
        requestId,
        appId,
        credentialId: answer.credentialId,
        credential: answer.credential,
        expiresAt: answer.expiresAt as number,
        capabilities,
      }
    },
    revokeCredentials: async (appId, requestId) => {
      const answer = await session.request(ProductMethod.AppsRevokeCredentials, {
        requestId,
        appId,
      })
      if (
        !isRecord(answer) ||
        !exactKeys(answer, ["requestId", "appId", "revoked"]) ||
        answer.requestId !== requestId ||
        answer.appId !== appId ||
        !Number.isSafeInteger(answer.revoked) ||
        (answer.revoked as number) < 0
      )
        throw new Error("Invalid app credential revoke response")
      return answer.revoked as number
    },
    stop: async (appId, requestId) => {
      const answer = await session.request(ProductMethod.AppsStop, { requestId, appId })
      if (
        !isRecord(answer) ||
        !exactKeys(answer, ["requestId", "appId", "stopped"]) ||
        answer.requestId !== requestId ||
        answer.appId !== appId ||
        !count(answer.stopped)
      )
        throw new Error("Invalid app stop response")
      return answer.stopped as number
    },
  }
}

const CAPABILITIES: readonly string[] = Object.values(AppCapability)

/** A capability list as the gateway answers it: known names, none twice. */
function capabilityList(value: unknown): AppCapability[] {
  if (
    !Array.isArray(value) ||
    value.length > CAPABILITIES.length ||
    !value.every((item) => typeof item === "string" && CAPABILITIES.includes(item)) ||
    new Set(value).size !== value.length
  )
    throw new Error("Invalid app capabilities")
  return value as AppCapability[]
}

const MAX_INSTALLED = 256
const MAX_ASSETS = 8
const DIGEST = /^[0-9a-f]{64}$/

function exactKeys(value: Record<string, unknown>, keys: readonly string[]): boolean {
  const own = Object.keys(value)
  return own.length === keys.length && keys.every((key) => Object.hasOwn(value, key))
}

function text(value: unknown): value is string {
  return typeof value === "string" && value !== ""
}

const INSTALLED_KEYS = ["appId", "packageVersion"] as const
const ACTIVITY_KEYS = ["conversations", "running"] as const

function installedApp(value: unknown): InstalledApp {
  if (!isRecord(value) || !text(value.appId) || !text(value.packageVersion))
    throw new Error("Invalid installed app")
  // Its activity is answered whole or not at all: absent when it could not
  // be counted.
  const counted = ACTIVITY_KEYS.every((key) => Object.hasOwn(value, key))
  if (
    !exactKeys(value, counted ? [...INSTALLED_KEYS, ...ACTIVITY_KEYS] : INSTALLED_KEYS) ||
    (counted && !ACTIVITY_KEYS.every((key) => count(value[key])))
  )
    throw new Error("Invalid installed app")
  return counted
    ? {
        appId: value.appId,
        packageVersion: value.packageVersion,
        conversations: value.conversations as number,
        running: value.running as number,
      }
    : { appId: value.appId, packageVersion: value.packageVersion }
}

function count(value: unknown): boolean {
  return Number.isSafeInteger(value) && (value as number) >= 0
}

const RUNTIMES: readonly string[] = Object.values(AppServerRuntime)

/** A dynamic app's program as the gateway names it, or undefined for none. */
function appServer(value: unknown): AppReview["server"] {
  if (value === undefined) return undefined
  if (
    !isRecord(value) ||
    !exactKeys(value, ["entry", "runtime"]) ||
    !text(value.entry) ||
    typeof value.runtime !== "string" ||
    !RUNTIMES.includes(value.runtime)
  )
    throw new Error("Invalid app server")
  return { entry: value.entry, runtime: value.runtime as AppServerRuntime }
}

const REVIEW_KEYS = [
  "appId",
  "packageVersion",
  "entrypoint",
  "assetCount",
  "digest",
  "requestedCapabilities",
] as const

function appReview(value: unknown): AppReview {
  if (
    !isRecord(value) ||
    !exactKeys(
      value,
      Object.hasOwn(value, "server") ? [...REVIEW_KEYS, "server"] : REVIEW_KEYS,
    ) ||
    !text(value.appId) ||
    !text(value.packageVersion) ||
    !text(value.entrypoint) ||
    !Number.isInteger(value.assetCount) ||
    (value.assetCount as number) < 1 ||
    (value.assetCount as number) > MAX_ASSETS ||
    typeof value.digest !== "string" ||
    !DIGEST.test(value.digest)
  )
    throw new Error("Invalid app review")
  return {
    appId: value.appId,
    packageVersion: value.packageVersion,
    entrypoint: value.entrypoint,
    assetCount: value.assetCount as number,
    digest: value.digest,
    requestedCapabilities: capabilityList(value.requestedCapabilities),
    ...(Object.hasOwn(value, "server") ? { server: appServer(value.server) } : {}),
  }
}

function appPackage(value: unknown): AppPackage {
  if (
    !isRecord(value) ||
    !exactKeys(value, ["manifest", "assets"]) ||
    typeof value.manifest !== "string" ||
    !Array.isArray(value.assets) ||
    value.assets.length > MAX_ASSETS
  )
    throw new Error("Invalid app package")
  return {
    manifest: value.manifest,
    assets: value.assets.map((asset: unknown) => {
      if (
        !isRecord(asset) ||
        !exactKeys(asset, ["path", "bytes"]) ||
        !text(asset.path) ||
        typeof asset.bytes !== "string"
      )
        throw new Error("Invalid app package asset")
      return { path: asset.path, bytes: asset.bytes }
    }),
  }
}

/**
 * A checked package as the gateway answered it: inline, or held as a
 * transfer of its JSON, read back in parts and checked against its size
 * and SHA-256 first.
 */
async function checkedPackage(
  session: RpcRequester,
  value: unknown,
): Promise<CheckedAppPackage> {
  if (!isRecord(value)) throw new Error("Invalid app package response")
  if (exactKeys(value, ["package", "review"]))
    return { package: appPackage(value.package), review: appReview(value.review) }
  if (!exactKeys(value, ["transfer", "review"]))
    throw new Error("Invalid app package response")
  const review = appReview(value.review)
  const bytes = await readTransfer(session, appTransfer(value.transfer))
  let parsed: unknown
  try {
    parsed = JSON.parse(new TextDecoder("utf-8", { fatal: true }).decode(bytes))
  } catch {
    throw new Error("Invalid app package response")
  }
  return { package: appPackage(parsed), review }
}

/** The most bytes one part of a transfer carries (`AppsTransferWriteParams.data`). */
export const APP_TRANSFER_PART_BYTES = 32_768
/** The most bytes one transfer holds (`AppTransfer.size`). */
const MAX_TRANSFER_BYTES = 3 * 1024 * 1024
const TRANSFER_ID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/

function appTransfer(value: unknown): AppTransfer {
  if (
    !isRecord(value) ||
    !exactKeys(value, ["transferId", "size", "digest"]) ||
    typeof value.transferId !== "string" ||
    !TRANSFER_ID.test(value.transferId) ||
    !Number.isSafeInteger(value.size) ||
    (value.size as number) < 1 ||
    (value.size as number) > MAX_TRANSFER_BYTES ||
    typeof value.digest !== "string" ||
    !DIGEST.test(value.digest)
  )
    throw new Error("Invalid app transfer")
  return {
    transferId: value.transferId,
    size: value.size as number,
    digest: value.digest,
  }
}

/** A package as a transfer carries it: its JSON. */
function packageBytes(pkg: AppPackage): Uint8Array<ArrayBuffer> {
  return new TextEncoder().encode(JSON.stringify(pkg))
}

/**
 * Send `bytes` to the gateway in order, part by part, and answer the
 * transfer's id once the last part completed it.
 */
async function sendTransfer(
  session: RpcRequester,
  bytes: Uint8Array<ArrayBuffer>,
): Promise<string> {
  const begun = await session.request(ProductMethod.AppsTransferBegin, {
    size: bytes.length,
    digest: await sha256(bytes),
  })
  if (
    !isRecord(begun) ||
    !exactKeys(begun, ["transferId"]) ||
    typeof begun.transferId !== "string" ||
    !TRANSFER_ID.test(begun.transferId)
  )
    throw new Error("Invalid app transfer response")
  const transferId = begun.transferId
  let offset = 0
  do {
    const part = bytes.subarray(offset, offset + APP_TRANSFER_PART_BYTES)
    const last = offset + part.length === bytes.length
    const written = await session.request(ProductMethod.AppsTransferWrite, {
      transferId,
      offset,
      data: toBase64(part),
      last,
    })
    offset += part.length
    if (
      !isRecord(written) ||
      !exactKeys(written, ["received", "complete"]) ||
      written.received !== offset ||
      written.complete !== last
    )
      throw new Error("Invalid app transfer response")
  } while (offset < bytes.length)
  return transferId
}

/** A transfer's bytes, read in parts, once their size and SHA-256 match. */
async function readTransfer(
  session: RpcRequester,
  transfer: AppTransfer,
): Promise<Uint8Array> {
  const bytes = new Uint8Array(transfer.size)
  let offset = 0
  while (offset < transfer.size) {
    const answer = await session.request(ProductMethod.AppsTransferRead, {
      transferId: transfer.transferId,
      offset,
      maxBytes: Math.min(APP_TRANSFER_PART_BYTES, transfer.size - offset),
    })
    if (
      !isRecord(answer) ||
      !exactKeys(answer, ["offset", "data"]) ||
      answer.offset !== offset ||
      typeof answer.data !== "string"
    )
      throw new Error("Invalid app transfer response")
    const part = fromBase64(answer.data)
    if (part.length === 0 || offset + part.length > transfer.size)
      throw new Error("Invalid app transfer response")
    bytes.set(part, offset)
    offset += part.length
  }
  if ((await sha256(bytes)) !== transfer.digest)
    throw new Error("Invalid app transfer response")
  return bytes
}

async function sha256(bytes: Uint8Array<ArrayBuffer>): Promise<string> {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", bytes))
  return Array.from(digest, (byte) => byte.toString(16).padStart(2, "0")).join("")
}

function toBase64(bytes: Uint8Array): string {
  let binary = ""
  for (let index = 0; index < bytes.length; index += 0x8000)
    binary += String.fromCharCode(...bytes.subarray(index, index + 0x8000))
  return btoa(binary)
}

function fromBase64(text: string): Uint8Array<ArrayBuffer> {
  let binary: string
  try {
    binary = atob(text)
  } catch {
    throw new Error("Invalid base64")
  }
  return Uint8Array.from(binary, (char) => char.charCodeAt(0))
}

function isRecord(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value)
}
