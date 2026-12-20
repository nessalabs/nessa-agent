/**
 * Installed apps, for Settings › Apps: the window's client (`client.apps`),
 * which checks each answer against the protocol, read as it is. The gateway
 * is the one authority on what is installed; this only asks it.
 */
import {
  NessaRpcError,
  type AppCapability,
  type AppPackage,
  type AppProjectDefaults,
  type AppReview,
  type AppServerRuntime,
  type AgentsApi,
  type AppsApi,
  type AppsIssueCredentialResult,
  type CheckedAppPackage,
  type InstalledApp,
} from "@nessa/client"

/** What Settings asks of the window's gateway client. */
export interface InstalledAppsClient {
  readonly apps: Pick<
    AppsApi,
    | "starter"
    | "pageStarter"
    | "review"
    | "install"
    | "installed"
    | "read"
    | "uninstall"
    | "setMounted"
    | "setPermission"
    | "issueCredential"
    | "revokeCredentials"
    | "stop"
  >
  readonly agents: Pick<AgentsApi, "list">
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
    project?: AppProjectDefaults,
  ): Promise<InstalledApp>
  installed(): Promise<readonly InstalledApp[]>
  read(appId: string): Promise<CheckedAppPackage>
  uninstall(appId: string, requestId: string): Promise<void>
  setMounted(appId: string, sidebar: boolean, requestId: string): Promise<InstalledApp>
  /** Turn one of what the app asks for off or on; what is off now. */
  setPermission(
    appId: string,
    permission: AppCapability,
    on: boolean,
    requestId: string,
  ): Promise<readonly AppCapability[]>
  issueCredential(appId: string, requestId: string): Promise<AppsIssueCredentialResult>
  /** End every credential issued to the app, and the sessions using them. */
  revokeCredentials(appId: string, requestId: string): Promise<number>
  /** Stop every running conversation the app started; how many. */
  stop(appId: string, requestId: string): Promise<number>
  /** What an app's own project starts on: the gateway's default agent and its model. */
  projectDefaults(): Promise<AppProjectDefaults>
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
    install: async (pkg, digest, requestId, project) =>
      (await connected()).apps.install(pkg, digest, requestId, project),
    installed: async () => (await connected()).apps.installed(),
    read: async (appId) => (await connected()).apps.read(appId),
    uninstall: async (appId, requestId) =>
      (await connected()).apps.uninstall(appId, requestId),
    setMounted: async (appId, sidebar, requestId) =>
      (await connected()).apps.setMounted(appId, sidebar, requestId),
    setPermission: async (appId, permission, on, requestId) =>
      (await connected()).apps.setPermission(appId, permission, on, requestId),
    issueCredential: async (appId, requestId) =>
      (await connected()).apps.issueCredential(appId, requestId),
    revokeCredentials: async (appId, requestId) =>
      (await connected()).apps.revokeCredentials(appId, requestId),
    stop: async (appId, requestId) => (await connected()).apps.stop(appId, requestId),
    projectDefaults: async () => {
      const catalog = await (await connected()).agents.list()
      const agent = catalog.agents.find((entry) => entry.agent === catalog.defaultAgent)
      if (!agent) throw new Error("The gateway has no agent to start an app's project on")
      return { agent: agent.agent, model: agent.defaultModel }
    },
  }
}

/** What a refusal means to the person, in a sentence; generic otherwise. */
export function refusalWords(cause: unknown): string {
  const code = cause instanceof NessaRpcError ? cause.code : undefined
  switch (code) {
    case "app_package_invalid":
      return "That isn’t a valid app id and version. Use lowercase letters, digits, hyphens and underscores, such as my-notes, and a version such as 1.0.0."
    case "app_package_too_large":
      return "This app is too large to install here."
    case "app_review_stale":
      return "The app changed after you reviewed it. Review it again."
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
