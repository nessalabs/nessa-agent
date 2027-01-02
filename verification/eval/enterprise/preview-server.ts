import { repoRoot } from "../src/capabilities.ts"
import { freePort } from "../src/gateway-env.ts"
import { systemProcesses, waitFor } from "../src/index.ts"

export const FIRST_PAGE_MS = 60_000
const READY_TIMEOUT_MS = 45_000
const STOP_TIMEOUT_MS = 5_000

export type PreviewServer = {
  readonly url: string
  close(): Promise<void>
}

export async function startPreviewServer(abort: AbortSignal): Promise<PreviewServer> {
  const port = await freePort()
  const url = `http://127.0.0.1:${port}`
  const processes = systemProcesses()
  const child = processes.spawn({
    command: "pnpm",
    args: ["exec", "vite", "--host", "127.0.0.1", "--port", String(port), "--strictPort"],
    cwd: repoRoot,
    env: {
      PATH: process.env.PATH ?? "",
      HOME: process.env.HOME ?? "",
    },
    tag: "eval-vite-preview",
  })

  const close = async () => {
    if (child.exitStatus() === undefined && child.pid > 0) {
      processes.signalGroup(child.pid, "SIGTERM")
      let timer: ReturnType<typeof setTimeout> | undefined
      const exited = await Promise.race([
        child.exited.then(() => true),
        new Promise<boolean>((resolve) => {
          timer = setTimeout(() => resolve(false), STOP_TIMEOUT_MS)
        }),
      ])
      if (timer !== undefined) clearTimeout(timer)
      if (!exited && child.exitStatus() === undefined) {
        processes.signalGroup(child.pid, "SIGKILL")
        await child.exited
      }
    }
  }

  try {
    await waitFor(
      async () => {
        if (child.exitStatus() !== undefined) {
          throw new Error(`vite preview exited early:\n${child.output()}`)
        }
        try {
          const response = await fetch(`${url}/`, {
            signal: AbortSignal.any([abort, AbortSignal.timeout(2_000)]),
          })
          return response.status < 500
        } catch {
          return false
        }
      },
      (ready) => ready,
      AbortSignal.any([abort, AbortSignal.timeout(READY_TIMEOUT_MS)]),
      `vite preview server at ${url}`,
    )
  } catch (error) {
    await close()
    throw error
  }

  return { url, close }
}
