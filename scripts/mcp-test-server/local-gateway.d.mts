export const STOP_GRACE_MS: number
export const STOP_KILL_WAIT_MS: number

export function freePort(): Promise<number>

export function gatewayExecutable(
  explicit?: string,
  variables?: Readonly<Record<string, string | undefined>>,
): string

export function gatewayEnvironment(
  o: {
    readonly signedOut?: boolean
    readonly path?: string | null
    readonly environment?: Readonly<Record<string, string>>
    readonly port: number
    readonly instance: string
  },
  directory: string,
  stage: "ci" | "dev",
): Record<string, string>

export function provisionOwner(
  executable: string,
  env: Readonly<Record<string, string>>,
  directory: string,
  run?: (
    command: string,
    args: readonly string[],
    env: Readonly<Record<string, string>>,
  ) => { readonly status: number | null; readonly stderr: string },
): string
