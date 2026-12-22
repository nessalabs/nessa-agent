import { join } from "node:path"

export const NATIVE_BUILD_COMMAND = "pnpm eval:native"
export const NATIVE_APP_VARIABLE = "NESSA_EVAL_NATIVE"
export const NATIVE_UPDATE_PORT = 7430
export const NATIVE_VERSIONS = { older: "0.0.1", newer: "0.0.2" } as const
export const VERSION_QUESTION = "running"

export type NativePackages = {
  readonly older: string
  readonly newer: string
  readonly signature: string
  readonly strangerSignature: string
  readonly packageWindows: string
}

export function nativeAppDirectory(
  host: Readonly<Record<string, string | undefined>>,
  root: string,
): string {
  return host[NATIVE_APP_VARIABLE] ?? join(root, "target/eval/native")
}

export function nativePackages(directory: string): NativePackages {
  return {
    older: join(directory, "older.deb"),
    newer: join(directory, "newer.deb"),
    signature: join(directory, "newer.deb.sig"),
    strangerSignature: join(directory, "newer.deb.stranger.sig"),
    packageWindows: join(directory, "app_package_acceptance"),
  }
}
