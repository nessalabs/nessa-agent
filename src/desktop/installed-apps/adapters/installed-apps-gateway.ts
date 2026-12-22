/**
 * Installed apps, for Settings › Apps: the window's client (`client.apps`),
 * which checks each answer against the protocol, read as it is. The gateway
 * is the one authority on what is installed; this only asks it.
 */
import {
  NessaRpcError,
  type AppCapability,
  type AppCatalogueEntry,
  type AppPackage,
  type AppSetupChoice,
  type AppReview,
  type AppServerRuntime,
  type AppsApi,
  type AppsIssueCredentialResult,
  type AppsPermissionsResult,
  type AppUpdate,
  type AppUpdateApproval,
  type CheckedAppPackage,
  type InstalledApp,
} from "@nessa/client"
import { appName } from "../model/app-name"

/** What Settings asks of the window's gateway client. */
export interface InstalledAppsClient {
  readonly apps: Pick<
    AppsApi,
    | "starter"
    | "pageStarter"
    | "review"
    | "install"
    | "update"
    | "installed"
    | "read"
    | "catalogue"
    | "catalogueRead"
    | "uninstall"
    | "setMounted"
    | "permissions"
    | "setPermission"
    | "issueCredential"
    | "revokeCredentials"
    | "stop"
  >
}

export interface InstalledAppsGateway {
  starter(
    appId: string,
    packageVersion: string,
    server?: AppServerRuntime,
  ): Promise<CheckedAppPackage>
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
    permission: AppCapability,
    on: boolean,
    requestId: string,
  ): Promise<readonly AppCapability[]>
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
  connected: () => Promise<InstalledAppsClient>,
): InstalledAppsGateway {
  return {
    starter: async (appId, version, server) =>
      (await connected()).apps.starter(appId, version, server),
    pageStarter: async (appId, version, page) =>
      (await connected()).apps.pageStarter(appId, version, page),
    review: async (pkg) => (await connected()).apps.review(pkg),
    install: async (pkg, digest, requestId, setup) =>
      (await connected()).apps.install(pkg, digest, requestId, setup),
    update: async (pkg, requestId, approval) =>
      (await connected()).apps.update(pkg, requestId, approval),
    installed: async () => (await connected()).apps.installed(),
    read: async (appId) => (await connected()).apps.read(appId),
    catalogue: async () => (await connected()).apps.catalogue(),
    catalogueRead: async (appId, digest) =>
      (await connected()).apps.catalogueRead(appId, digest),
    uninstall: async (appId, requestId) =>
      (await connected()).apps.uninstall(appId, requestId),
    setMounted: async (appId, sidebar, requestId) =>
      (await connected()).apps.setMounted(appId, sidebar, requestId),
    permissions: async (appId) => (await connected()).apps.permissions(appId),
    setPermission: async (appId, permission, on, requestId) =>
      (await connected()).apps.setPermission(appId, permission, on, requestId),
    issueCredential: async (appId, requestId, digest) =>
      (await connected()).apps.issueCredential(appId, requestId, digest),
    revokeCredentials: async (appId, requestId) =>
      (await connected()).apps.revokeCredentials(appId, requestId),
    stop: async (appId, requestId) => (await connected()).apps.stop(appId, requestId),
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
    return `${appName(cause.appId)} is installed, but this computer couldn’t finish setting it up. Open it from Settings › Workspace › Apps to try again.`
  const code = cause instanceof NessaRpcError ? cause.code : undefined
  switch (code) {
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
  return (
    cause instanceof NessaRpcError &&
    ["app_permission_not_requested", "app_not_installed", "forbidden"].includes(
      cause.code,
    )
  )
}

export function permissionRefusalWords(cause: unknown): string {
  const code = cause instanceof NessaRpcError ? cause.code : undefined
  switch (code) {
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
  const code = cause instanceof NessaRpcError ? cause.code : undefined
  switch (code) {
    case "forbidden":
      return "Only an administrator can see the plugins you could add."
    case "apps_not_configured":
    case "apps_storage_unavailable":
      return "This gateway can’t list plugins to add right now."
    default:
      return "Couldn’t read the plugins you could add."
  }
}

export function goneFrom(cause: unknown): boolean {
  return cause instanceof NessaRpcError && cause.code === "app_not_installed"
}

export function addRefusalWords(
  cause: unknown,
  name: string,
  wanted: "added" | "updated",
): string {
  const code = cause instanceof NessaRpcError ? cause.code : undefined
  switch (code) {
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
