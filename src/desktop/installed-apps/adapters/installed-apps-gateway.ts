import {
  CallFailed,
  openAppPackage,
  refusalCode,
  sendAppPackage,
  sendAppPage,
  type AppRight,
  type AppCatalogueEntry,
  type AppPackage,
  type AppReview,
  type AppsIssueCredentialResult,
  type AppsPermissionsResult,
  type CheckedAppPackage,
  type ClientGroups,
  type InstalledApp,
} from "@nessa/client/internal"
import { appName } from "../model/app-name"
import type { AppSetupChoice, AppUpdate, AppUpdateApproval } from "./app-update"

export type InstalledAppsCalls = Pick<ClientGroups, "plugins">

export interface InstalledAppsGateway {
  pageStarter(
    appId: string,
    packageVersion: string,
    page: string,
  ): Promise<CheckedAppPackage>
  review(pkg: AppPackage): Promise<AppReview>
  install(
    pkg: AppPackage,
    reviewedDigest: string,
    requestId: string,
    setup: AppSetupChoice,
  ): Promise<InstalledApp>
  update(
    pkg: AppPackage,
    requestId: string,
    approval?: AppUpdateApproval,
  ): Promise<AppUpdate>
  installed(): Promise<readonly InstalledApp[]>
  read(appId: string): Promise<CheckedAppPackage>
  catalogue(): Promise<readonly AppCatalogueEntry[]>
  catalogueRead(appId: string, digest: string): Promise<CheckedAppPackage>
  uninstall(appId: string, requestId: string): Promise<void>
  setMounted(appId: string, sidebar: boolean, requestId: string): Promise<InstalledApp>
  permissions(appId: string): Promise<AppsPermissionsResult>
  setPermission(
    appId: string,
    permission: AppRight,
    on: boolean,
    requestId: string,
  ): Promise<readonly AppRight[]>
  issueCredential(
    appId: string,
    requestId: string,
    digest?: string,
  ): Promise<AppsIssueCredentialResult>
  /** End every credential issued to the app, and the sessions using them. */
  revokeCredentials(appId: string, requestId: string): Promise<number>
  /** Stop every running conversation the app started; how many. */
  stop(appId: string, requestId: string): Promise<number>
}

export function installedAppsGateway(
  connected: () => Promise<InstalledAppsCalls>,
): InstalledAppsGateway {
  const plugins = async () => (await connected()).plugins
  return {
    async pageStarter(appId, packageVersion, page) {
      const calls = await plugins()
      const pageTransfer = await sendAppPage(calls, page)
      return openAppPackage(
        calls,
        await calls.createStarter({ appId, packageVersion, pageTransfer }),
      )
    },
    async review(pkg) {
      const calls = await plugins()
      return calls.review({ transfer: await sendAppPackage(calls, pkg) })
    },
    async install(pkg, reviewedDigest, requestId, setup) {
      const calls = await plugins()
      const { app } = await calls.install(
        {
          transfer: await sendAppPackage(calls, pkg),
          reviewedDigest,
          turnedOff: [...(setup.turnedOff ?? [])],
          mountedSidebar: setup.mountedSidebar ?? false,
        },
        { requestId },
      )
      return app
    },
    async update(pkg, requestId, approval) {
      const calls = await plugins()
      const {
        app,
        review,
        turnedOff = [],
        added = [],
      } = await calls.update(
        {
          transfer: await sendAppPackage(calls, pkg),
          ...(approval === undefined
            ? {}
            : {
                reviewedDigest: approval.reviewedDigest,
                turnedOff: [...(approval.turnedOff ?? [])],
              }),
        },
        { requestId },
      )
      return app
        ? { kind: "updated", app, review }
        : { kind: "asked", review, turnedOff, added }
    },
    installed: async () => (await (await plugins()).list()).apps,
    async read(appId) {
      const calls = await plugins()
      return openAppPackage(calls, await calls.getPackage({ appId }))
    },
    catalogue: async () => (await (await plugins()).listCatalog()).entries,
    async catalogueRead(appId, digest) {
      const calls = await plugins()
      return openAppPackage(calls, await calls.getCatalogPackage({ appId, digest }))
    },
    async uninstall(appId, requestId) {
      await (await plugins()).uninstall({ appId }, { requestId })
    },
    setMounted: async (appId, sidebar, requestId) =>
      (await (await plugins()).setPinned({ appId, sidebar }, { requestId })).app,
    permissions: async (appId) => (await plugins()).getPermissions({ appId }),
    setPermission: async (appId, permission, on, requestId) =>
      (await (await plugins()).setPermission({ appId, permission, on }, { requestId }))
        .turnedOff,
    issueCredential: async (appId, requestId, digest) =>
      (await plugins()).issueCredential(
        { appId, ...(digest === undefined ? {} : { digest }) },
        { requestId },
      ),
    revokeCredentials: async (appId, requestId) =>
      (await (await plugins()).revokeCredentials({ appId }, { requestId })).revoked,
    stop: async (appId, requestId) =>
      (await (await plugins()).stopSessions({ appId }, { requestId })).stopped,
  }
}

export class AppNotPlacedError extends Error {
  readonly appId: string

  constructor(appId: string, cause: unknown) {
    super("The gateway installed the app; this computer did not place it", { cause })
    this.name = "AppNotPlacedError"
    this.appId = appId
  }
}

/** What a refusal means to the person, in a sentence; generic otherwise. */
export function refusalWords(cause: unknown): string {
  if (cause instanceof AppNotPlacedError)
    return `${appName(cause.appId)} is installed, but this computer couldn’t finish setting it up. Open it from Settings › Plugins to try again.`
  switch (refusalCode(cause)) {
    case "app_package_invalid":
      return "That isn’t a valid app id and version. Use lowercase letters, digits, hyphens and underscores, such as my-notes, and a version such as 1.0.0."
    case "app_package_too_large":
      return "This app is too large to install here."
    case "app_review_stale":
      return "The app changed after you reviewed it. Review it again."
    case "app_blocked":
      return "Your team blocked this app, so it can’t be installed, updated or set up here."
    case "app_already_installed":
      return "An app with this id is already installed. Uninstall it first."
    case "apps_limit_reached":
      return "You have as many apps as Nessa keeps. Uninstall one first."
    case "app_not_installed":
      return "This app isn’t installed any more."
    case "apps_not_configured":
    case "apps_storage_unavailable":
    case "apps_audit_unavailable":
    case "app_conversations_unavailable":
      return "Apps aren’t available on this gateway right now."
    default:
      return "That didn’t work. Try again."
  }
}

export function permissionUntouched(cause: unknown): boolean {
  const code = refusalCode(cause)
  return (
    code !== undefined &&
    ["app_permission_not_requested", "app_not_installed", "forbidden"].includes(code)
  )
}

export function permissionRefusalWords(cause: unknown): string {
  switch (refusalCode(cause)) {
    case "app_permission_not_requested":
      return "It doesn’t ask for this any more."
    case "app_not_installed":
      return refusalWords(cause)
    case "forbidden":
      return "Only an administrator can change this."
    default:
      return "That didn’t finish, and it may be signed out. Try again."
  }
}

export function catalogueUnreadWords(cause: unknown): string {
  switch (refusalCode(cause)) {
    case "forbidden":
      return "Only an administrator can see the plugins you could add."
    case "apps_not_configured":
    case "apps_storage_unavailable":
      return "This gateway can’t list plugins to add right now."
    default:
      return "Couldn’t read the plugins you could add."
  }
}

export function unloadedDetails(failure: unknown): string {
  const cause =
    failure instanceof CallFailed && failure.cause instanceof Error
      ? failure.cause
      : failure
  return (
    refusalCode(cause) ??
    (cause instanceof Error && cause.message ? cause.message : "unavailable")
  )
}

export function goneFrom(cause: unknown): boolean {
  return refusalCode(cause) === "app_not_installed"
}

export function addRefusalWords(
  cause: unknown,
  name: string,
  wanted: "added" | "updated",
): string {
  switch (refusalCode(cause)) {
    case "app_not_installed":
      return `${name} isn’t offered any more.`
    case "app_blocked":
      return `Your team blocked ${name}, so it can’t be ${wanted}.`
    case "app_already_installed":
      return `${name} is already installed.`
    default:
      return refusalWords(cause)
  }
}

const folderWords: Readonly<Record<string, string>> = {
  app_folder_no_app:
    "There’s no app in that folder. An app’s folder has a file named manifest.json.",
  app_folder_invalid: "The manifest.json in that folder isn’t one Nessa can read.",
  app_folder_changed:
    "The app’s files have changed since its manifest.json was made. Build the app again, then add it.",
  app_folder_missing_file: "The app’s folder is missing a file its manifest.json names.",
  app_folder_too_large: "This app is too large to install here.",
  app_folder_unreadable: "Nessa couldn’t read that folder.",
}

export class AppUnfinishedError extends Error {
  readonly appId: string

  constructor(appId: string) {
    super("The app is installed, but its setup did not finish")
    this.name = "AppUnfinishedError"
    this.appId = appId
  }
}

export function folderRefusalWords(cause: unknown): string {
  if (cause instanceof AppUnfinishedError)
    return `The setup of ${appName(cause.appId)} didn’t finish. Uninstall it, then add it again.`
  return typeof cause === "string" && Object.hasOwn(folderWords, cause)
    ? (folderWords[cause] ?? refusalWords(cause))
    : refusalWords(cause)
}

export class GatewayReplacedError extends Error {
  constructor() {
    super("The gateway this change was made on has been replaced")
    this.name = "GatewayReplacedError"
  }
}

export type AppChangeGateway = Pick<
  InstalledAppsGateway,
  | "read"
  | "review"
  | "installed"
  | "catalogueRead"
  | "uninstall"
  | "setPermission"
  | "issueCredential"
  | "revokeCredentials"
  | "stop"
> & { readonly ensureLive: () => void; readonly isLive: () => boolean }

export function whileLive(
  gateway: InstalledAppsGateway,
  live: () => boolean,
): AppChangeGateway {
  const ensureLive = () => {
    if (!live()) throw new GatewayReplacedError()
  }
  const checked = async <T>(answer: Promise<T>): Promise<T> => {
    const settled = await answer.then(
      (value) => ({ value }),
      (cause: unknown) => ({ cause }),
    )
    ensureLive()
    if ("cause" in settled) throw settled.cause
    return settled.value
  }
  return {
    ensureLive,
    isLive: live,
    read: (...args) => checked(gateway.read(...args)),
    review: (...args) => checked(gateway.review(...args)),
    installed: (...args) => checked(gateway.installed(...args)),
    setPermission: (...args) => checked(gateway.setPermission(...args)),
    catalogueRead: (...args) => checked(gateway.catalogueRead(...args)),
    uninstall: (...args) => checked(gateway.uninstall(...args)),
    issueCredential: (...args) => checked(gateway.issueCredential(...args)),
    revokeCredentials: (...args) => checked(gateway.revokeCredentials(...args)),
    stop: (...args) => checked(gateway.stop(...args)),
  }
}
