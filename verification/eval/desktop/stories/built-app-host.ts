import assert from "node:assert/strict"
import { createHash } from "node:crypto"
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs"
import { createServer } from "node:http"
import type { AddressInfo } from "node:net"
import { join } from "node:path"
import type { World } from "../../src/api.ts"
import { gateway, story, systemProcesses, waitFor } from "../../src/index.ts"
import { APP_HOST, type BuiltApp, builtApp } from "../native-app/built-app.ts"

const HEADING = "Drawn from the launcher's bytes"
const PROBE = "nessa-app-host probe: "
const PAGE = `<!doctype html><title>Static app</title><h1>${HEADING}</h1>`
const DYNAMIC_PAGE = `<!doctype html><title>Dynamic app</title><h1>no answer</h1><script>
  const request = new XMLHttpRequest()
  request.open("GET", window.nessaApp.server + "/hello", false)
  request.setRequestHeader("x-nessa-app-token", window.nessaApp.token)
  request.send()
  document.querySelector("h1").textContent = request.responseText
</script>`
const PROGRAM = `import { createServer } from "node:http"
import { createHash } from "node:crypto"
import { writeFileSync } from "node:fs"
writeFileSync("pid", String(process.pid))
const ready = createHash("sha256").update(process.env.NESSA_APP_TOKEN).digest("hex")
createServer((request, response) => {
  if (request.url === "/.nessa-ready") return response.end(ready)
  response.setHeader("access-control-allow-origin", "*")
  response.setHeader("access-control-allow-headers", "x-nessa-app-token")
  if (request.method === "OPTIONS") return response.writeHead(204).end()
  if (request.headers["x-nessa-app-token"] !== process.env.NESSA_APP_TOKEN)
    return response.writeHead(401).end("refused")
  response.end("answered by " + process.env.NESSA_APP_ID)
}).listen(Number(process.env.NESSA_APP_PORT), process.env.NESSA_APP_HOST)
`

type Probe = {
  readonly heading: string
  readonly reached: boolean
  readonly own: boolean
  readonly rtc: boolean
  readonly opened: boolean
}

type Host = {
  readonly folder: string
  readonly digest: string
  probe(): Promise<Probe>
  launch(): ReturnType<BuiltApp["start"]>
  held(): boolean
  write(name: string, value: unknown): void
}

export default story(
  {
    rule: "BUILTAPP-002",
    scenario: "app-host-contains-one-app",
    needs: ["world.local", "world.window.native"],
    world: { gateway: gateway.local() },
  },
  async ({ world, abort }) => {
    let reached = 0
    const outside = createServer((_, response) => {
      reached += 1
      response.end("reached")
    })
    await new Promise<void>((resolve) => outside.listen(0, "127.0.0.1", resolve))
    const leak = `http://127.0.0.1:${(outside.address() as AddressInfo).port}/leak`
    let kept: readonly string[]
    try {
      const app = await builtApp(world, abort)
      try {
        await staticApp(
          hostOf(world, app, abort, leak, "static-app", { "index.html": PAGE }),
          abort,
        )
        await dynamicApp(
          hostOf(
            world,
            app,
            abort,
            leak,
            "dynamic-app",
            { "index.html": DYNAMIC_PAGE, "server/main.mjs": PROGRAM },
            { entry: "server/main.mjs", runtime: "node" },
          ),
          abort,
        )
        assert.equal(reached, 0, "an app reached a server outside its own")
      } finally {
        kept = await app.stop()
      }
    } finally {
      outside.close()
    }
    assert.deepEqual(kept, [], "an app host left a process behind")
  },
)

function hostOf(
  world: World,
  app: BuiltApp,
  abort: AbortSignal,
  leak: string,
  appId: string,
  files: Readonly<Record<string, string>>,
  server?: { readonly entry: string; readonly runtime: "node" },
): Host {
  const sha256 = (bytes: string) => createHash("sha256").update(bytes).digest("hex")
  const base64 = (text: string) => Buffer.from(text).toString("base64")
  const paths = Object.keys(files).sort()
  const manifest = JSON.stringify({
    schemaVersion: 1,
    appId,
    packageVersion: "1.0.0",
    entrypoint: "index.html",
    ...(server ? { server } : {}),
    requestedCapabilities: server ? ["sessions.read"] : [],
    assets: paths.map((path) => ({
      path,
      sizeBytes: Buffer.byteLength(files[path]),
      sha256: sha256(files[path]),
    })),
  })
  const folder = join(app.root, appId)
  const digest = sha256(manifest)
  const write = (name: string, value: unknown) =>
    writeFileSync(join(folder, name), JSON.stringify(value), { mode: 0o600 })
  mkdirSync(folder)
  write("app.json", {
    recordVersion: 1,
    appId,
    digest,
    manifest: base64(manifest),
    assets: paths.map((path) => ({ path, bytes: base64(files[path]) })),
  })
  return {
    folder,
    digest,
    write,
    launch: () => app.start(APP_HOST, ["--app", folder]),
    held: () =>
      systemProcesses().run(
        "flock",
        ["--nonblock", join(folder, "running.lock"), "true"],
        app.env,
        world.id,
      ).status !== 0,
    probe: async () => {
      const { stdout, stderr } = await systemProcesses().runUntil(
        {
          command: app.binary(APP_HOST),
          args: ["--app", folder],
          env: { ...app.env, NESSA_APP_HOST_PROBE: leak },
          cwd: app.root,
          tag: world.id,
        },
        abort,
      )
      const line = `${stdout}\n${stderr}`
        .split("\n")
        .find((each) => each.startsWith(PROBE))
      assert.ok(line, `the host reported no probe:\n${stdout}\n${stderr}`)
      return JSON.parse(line.slice(PROBE.length)) as Probe
    },
  }
}

async function staticApp(host: Host, abort: AbortSignal): Promise<void> {
  const { heading, reached, own, rtc, opened } = await host.probe()
  assert.deepEqual(
    { heading, reached, own, rtc, opened },
    { heading: HEADING, reached: false, own: true, rtc: false, opened: false },
  )

  const first = host.launch()
  await waitFor(
    () => existsSync(join(host.folder, "running.pid")) && host.held(),
    (held) => held,
    abort,
    "the app to hold its lock",
  )
  assert.equal(Number(readFileSync(join(host.folder, "running.pid"), "utf8")), first.pid)
  assert.equal((await host.launch().exited).code, 0, "a second launch leaves at once")
  assert.equal(first.exitStatus(), undefined, "a second launch ended the first")

  systemProcesses().signal(first.pid, "SIGTERM")
  await first.exited
  assert.equal(host.held(), false, "Stop did not free the app's lock")

  const record = JSON.parse(readFileSync(join(host.folder, "app.json"), "utf8"))
  record.assets[0].bytes = Buffer.from("<h1>changed</h1>").toString("base64")
  host.write("app.json", record)
  assert.equal((await host.launch().exited).code, 1, "changed bytes opened a window")
}

async function dynamicApp(host: Host, abort: AbortSignal): Promise<void> {
  const pid = join(host.folder, "server/pid")
  const program = () => (existsSync(pid) ? Number(readFileSync(pid, "utf8")) : 0)
  const runs = (id: number) => id > 0 && systemProcesses().alive(id)
  const allow = (granted: readonly string[]) =>
    host.write("grants.json", { recordVersion: 1, digest: host.digest, granted })

  host.write("credential.json", { credential: "unused-here", stage: "ci" })
  assert.equal((await host.probe()).heading, "dynamic-app could not start")
  assert.equal(existsSync(pid), false, "a program ran before it was granted")

  allow(["localCode"])
  assert.equal((await host.probe()).heading, "answered by dynamic-app")
  await waitFor(
    () => runs(program()),
    (alive) => !alive,
    abort,
    "the program to end with its app",
  )
  const granted = program()

  const running = host.launch()
  await waitFor(
    () => program() !== granted && runs(program()),
    (started) => started,
    abort,
    "the program to start again",
  )
  allow([])
  await waitFor(
    () => runs(program()),
    (alive) => !alive,
    abort,
    "the program to end once its grant is taken back",
  )
  await running.exited
}
