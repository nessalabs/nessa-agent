export type StartupStep = "preparing" | "replacing" | "launching"

export type GatewayStartup =
  | { readonly revision: number; readonly state: "unmanaged" }
  | { readonly revision: number; readonly state: "starting"; readonly step: StartupStep }
  | { readonly revision: number; readonly state: "ready" }
  | { readonly revision: number; readonly state: "failed"; readonly message: string }

export interface GatewayStartupSource {
  snapshot(): Promise<GatewayStartup>
  subscribe(handler: (startup: GatewayStartup) => void): Promise<() => void>
  retry(): Promise<void>
}

export type HostStartup =
  | { readonly state: "ready" }
  | { readonly state: "install-required" }
  | { readonly state: "refused"; readonly details: string }

export type AppInstallOutcome = "installed" | "existing" | "failed" | "uncertain"

export type InstallSnapshot =
  | { readonly revision: number; readonly state: "idle" | "copying" | "closing" }
  | {
      readonly revision: number
      readonly state: "settled"
      readonly outcome: AppInstallOutcome
    }
