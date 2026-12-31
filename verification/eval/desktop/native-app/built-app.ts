import { chmodSync, existsSync, mkdirSync, writeFileSync } from "node:fs"
import { delimiter, join } from "node:path"
import type { ChildProcessHandle, World } from "../../src/api.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { freePort, gatewayExecutable } from "../../src/gateway-env.ts"
import { systemProcesses, waitFor } from "../../src/index.ts"
import { nativeAppDirectory, nativePackages } from "../../src/native-app.ts"
import { type InspectedPage, inspectPage } from "./inspector.ts"
import { type NativePage, openNativePage } from "./webdriver.ts"

export const NESSA = "Nessa"
export const PANEL = "nessa-panel"
export const APP_HOST = "nessa-app-host"
export const VAULT_SETUP = '[data-vault-dialog="setup"]'

const STOP_MS = 10_000

export type BuiltApp = {
  readonly root: string
  readonly env: Readonly<Record<string, string>>
  binary(name: string): string
  start(name: string, args?: readonly string[]): ChildProcessHandle
  drive(name: string): Promise<NativePage>
  inspected(name: string): Promise<(title: string) => Promise<InspectedPage>>
  running(name: string): readonly number[]
  output(): string
  stop(): Promise<readonly string[]>
}

export async function builtApp(world: World, abort: AbortSignal): Promise<BuiltApp> {
  const gateway = world.gateway
  if (gateway === undefined) throw new Error("the built app needs the world's gateway")
  const processes = systemProcesses()
  const packages = nativePackages(nativeAppDirectory(process.env, repoRoot))
  const root = join(gateway.directory, "built-app")
  const installed = join(root, "installed")
  const tools = join(root, "tools")
  const config = join(root, "config")
  for (const directory of [installed, tools, config])
    mkdirSync(directory, { recursive: true, mode: 0o700 })
  const bus = join(root, "bus")
  const busConfig = join(root, "bus.conf")
  writeFileSync(
    busConfig,
    `<busconfig><type>session</type><listen>unix:path=${bus}</listen><policy context="default"><allow send_destination="*" eavesdrop="true"/><allow eavesdrop="true"/><allow own="*"/></policy></busconfig>`,
  )
  const port = Number(new URL(gateway.url).port)
  const env: Record<string, string> = {
    PATH: [tools, process.env.PATH].filter(Boolean).join(delimiter),
    DISPLAY: process.env.DISPLAY ?? "",
    XAUTHORITY: process.env.XAUTHORITY ?? "",
    HOME: root,
    XDG_CONFIG_HOME: config,
    XDG_DATA_HOME: join(root, "data"),
    XDG_CACHE_HOME: join(root, "cache"),
    DBUS_SESSION_BUS_ADDRESS: `unix:path=${bus}`,
    NESSA_STAGE: "ci",
    NESSA_DATA_DIR: gateway.directory,
    NESSA_INSTANCE: "eval",
    NESSA_PORT: String(port),
    NESSA_VAULT_BINARY: gatewayExecutable(undefined, process.env, repoRoot),
    NESSA_EVAL_INSTALLED: installed,
    WEBKIT_DISABLE_DMABUF_RENDERER: "1",
    WEBKIT_DISABLE_COMPOSITING_MODE: "1",
  }
  const settings = join(config, "so.nessa.app/ci")
  mkdirSync(settings, { recursive: true, mode: 0o700 })
  writeFileSync(
    join(settings, "settings.json"),
    JSON.stringify({
      onboarding: { completed: true },
      service: { dataRoot: gateway.directory, instance: "eval", port },
    }),
    { mode: 0o600 },
  )
  const install = join(tools, "pkexec")
  writeFileSync(
    install,
    [
      "#!/bin/sh",
      "set -eu",
      '[ "$#" -eq 3 ] && [ "$1" = dpkg ] && [ "$2" = -i ]',
      'rm -rf "$NESSA_EVAL_INSTALLED/usr"',
      'dpkg-deb --extract "$3" "$NESSA_EVAL_INSTALLED"',
      'echo "$3" >> "$NESSA_EVAL_INSTALLED/installs"',
      "",
    ].join("\n"),
  )
  chmodSync(install, 0o700)

  const started: ChildProcessHandle[] = []
  const spawn = (
    command: string,
    args: readonly string[],
    extra: Readonly<Record<string, string>> = {},
  ) => {
    const child = processes.spawn({
      command,
      args,
      env: { ...env, ...extra },
      cwd: root,
      tag: world.id,
    })
    started.push(child)
    return child
  }
  const left = () => processes.left({ tag: `${world.id}-none`, root })
  const binary = (name: string) => join(installed, "usr/bin", name)
  const output = () => started.map((child) => child.output()).join("\n")
  const stop = async () => {
    for (const child of started) processes.signalGroup(child.pid, "SIGTERM")
    await waitFor(
      left,
      (running) => running.length === 0,
      AbortSignal.timeout(STOP_MS),
      "every process of the built app to end",
    ).catch(() => {})
    const kept = left()
    for (const { pid } of kept) processes.signal(pid, "SIGKILL")
    return kept.map(({ command }) => command)
  }

  const unpacked = processes.run(
    "dpkg-deb",
    ["--extract", packages.older, installed],
    env,
    world.id,
  )
  if (unpacked.status !== 0)
    throw new Error(`could not unpack the built app: ${unpacked.stderr}`)
  spawn("dbus-daemon", [`--config-file=${busConfig}`, "--nofork", "--nopidfile"])
  try {
    await waitFor(
      () => existsSync(bus),
      (present) => present,
      abort,
      "the private session bus to listen",
    )
  } catch (error) {
    await stop()
    throw error
  }
  return {
    root,
    env,
    binary,
    start: (name, args = []) => spawn(binary(name), args),
    drive: async (name) => {
      const port = await freePort()
      const origin = `http://127.0.0.1:${port}`
      spawn("WebKitWebDriver", ["--host=127.0.0.1", `--port=${port}`], {
        TAURI_AUTOMATION: "true",
        TAURI_WEBVIEW_AUTOMATION: "true",
      })
      await waitFor(
        () =>
          fetch(`${origin}/status`, { signal: abort }).then(
            (response) => response.ok,
            () => false,
          ),
        (ready) => ready,
        abort,
        "WebKitWebDriver to answer",
      )
      return openNativePage(origin, binary(name), abort)
    },
    inspected: async (name) => {
      const at = `127.0.0.1:${await freePort()}`
      spawn(binary(name), [], { WEBKIT_INSPECTOR_HTTP_SERVER: at })
      return (title) => inspectPage(`http://${at}/`, title, abort)
    },
    running: (name) =>
      left()
        .filter(({ command }) => command.split(" ")[0] === binary(name))
        .map(({ pid }) => pid),
    output,
    stop,
  }
}
