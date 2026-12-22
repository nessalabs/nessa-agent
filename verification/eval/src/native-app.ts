import { join } from "node:path"

export const NATIVE_BUILD_COMMAND = "pnpm eval:native"
export const NATIVE_APP_VARIABLE = "NESSA_EVAL_NATIVE"
const UPDATE_ORIGIN = "http://127.0.0.1:7430"
export const UPDATE_MANIFEST = new URL("/latest.json", UPDATE_ORIGIN)
export const UPDATE_PACKAGE = new URL("/release", UPDATE_ORIGIN)
export const NATIVE_VERSIONS = { older: "0.0.1", newer: "0.0.2" } as const
export const VERSION_QUESTION = "running"

export const localUpdater = () => ({
  endpoints: [`${UPDATE_MANIFEST}?${VERSION_QUESTION}={{current_version}}`],
  dangerousInsecureTransportProtocol: true,
})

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
