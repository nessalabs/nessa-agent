import assert from "node:assert/strict"
import { spawnSync } from "node:child_process"
import { createServer, request } from "node:http"
import type { AddressInfo } from "node:net"
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import { test } from "node:test"
import WebSocket from "ws"
import { boxesIn, endBox, prepareBoxCloud } from "./boxes.ts"
import { PretendMachines, type MachineSettings, type Order } from "./machines.ts"
import { pricesWith, wouldHaveCost } from "./prices.ts"
import { sshProgram } from "./programs.ts"
import { SERVICES, startOutside, type Service } from "./world.ts"

const ORDER: Order = {
  cloud: "boat",
  shape: "small",
  name: "one",
  region: null,
  tags: {},
  endsAfterMs: null,
}
const COMMAND = { input: Buffer.alloc(0), timeMs: 5000, keep: 1000 }

function machinesIn(folder: string, settings: Partial<MachineSettings> = {}) {
  const now = { ms: 1000 }
  const chosen = { most: null, startSeconds: 0, stopSeconds: 0, ...settings }
  return {
    now,
    machines: new PretendMachines(
      folder,
      () => now.ms,
      () => chosen,
    ),
  }
}

async function inFolder(use: (folder: string) => Promise<void>) {
  const folder = mkdtempSync(join(tmpdir(), "nessa-outside-"))
  try {
    await use(folder)
  } finally {
    rmSync(folder, { recursive: true, force: true })
  }
}

test("[STANDIN-001|test|machine-life] a machine starts, stops and ends by itself as the settings say", () =>
  inFolder(async (folder) => {
    const { now, machines } = machinesIn(folder, {
      most: 2,
      startSeconds: 3,
      stopSeconds: 2,
    })
    const one = machines.make({ ...ORDER, endsAfterMs: 60_000 }, "one")
    assert.ok(one !== "full")
    assert.equal(machines.state(one), "starting")
    now.ms += 3000
    assert.equal(machines.state(one), "ready")
    assert.ok(machines.make(ORDER, "two") !== "full")
    assert.equal(machines.make(ORDER, "three"), "full")
    assert.equal(machines.stop("modal", "two"), false)
    assert.equal(machines.stop("boat", "two"), true)
    assert.equal(machines.running().length, 2)
    now.ms += 2000
    assert.deepEqual(
      machines.running().map(({ id }) => id),
      ["one"],
    )
    now.ms += 60_000
    assert.equal(machines.running().length, 0)
    const later = machinesIn(folder, { startSeconds: 600, stopSeconds: 600 })
    later.now.ms = now.ms
    assert.equal(later.machines.running().length, 0)
    assert.equal(machinesIn(folder).machines.all().length, 2)
  }))

test("[STANDIN-002|test|ends-what-it-ran] what a machine still runs ends with it", () =>
  inFolder(async (folder) => {
    const { machines } = machinesIn(folder)
    machines.make(ORDER, "one")
    const started = await machines.run("one", {
      ...COMMAND,
      argv: ["bash", "-c", "setsid sleep 60 >/dev/null 2>&1 & echo $!; cat"],
      input: Buffer.from([0, 255, 10]),
    })
    const [pid] = started.stdout.bytes.toString("latin1").split("\n")
    assert.deepEqual([...started.stdout.bytes.subarray(-3)], [0, 255, 10])
    process.kill(Number(pid), 0)
    machines.stop("boat", "one")
    for (let tries = 0; ; tries += 1) {
      const state = spawnSync("ps", ["-o", "stat=", "-p", pid], { encoding: "utf8" })
      if (state.stdout.trim() === "" || state.stdout.startsWith("Z")) break
      assert.ok(tries < 100, "the job outlived its machine")
      await new Promise((done) => setTimeout(done, 20))
    }
  }))

test("[STANDIN-002|test|ends-by-itself] a machine that reaches its end is ended without being asked", () =>
  inFolder(async (folder) => {
    const machines = new PretendMachines(folder, Date.now)
    machines.make({ ...ORDER, endsAfterMs: 300 }, "one")
    const ran = await machines.run("one", { ...COMMAND, argv: ["sleep", "30"] })
    assert.deepEqual([ran.code, ran.timedOut], [137, false])
    assert.equal(existsSync(machines.homeOf("one")), false)
    const away = machinesIn(folder)
    away.machines.make({ ...ORDER, endsAfterMs: 1000 }, "two")
    away.machines.endAll()
    new PretendMachines(folder, () => 5000)
    assert.equal(existsSync(away.machines.homeOf("two")), false)
  }))

test("[STANDIN-002|test|time-limit] a command past its time is ended and its output is cut", () =>
  inFolder(async (folder) => {
    const { machines } = machinesIn(folder)
    machines.make(ORDER, "one")
    const argv = ["bash", "-c", "head -c 5000 /dev/zero; sleep 30"]
    const ended = await machines.run("one", { ...COMMAND, argv, timeMs: 300 })
    assert.equal(ended.timedOut, true)
    assert.deepEqual([ended.stdout.bytes.length, ended.stdout.cut], [1000, true])
    const kept = ["bash", "-c", "setsid sleep 30 & sleep 30"]
    const left = await machines.run("one", { ...COMMAND, argv: kept, timeMs: 300 })
    assert.equal(left.timedOut, true)
    machines.endAll()
  }))

test("[STANDIN-003|test|changed-prices] the price list is the released one with the changes, and says what it cost", () => {
  const released = {
    checkedOn: "2026-12-23",
    prices: [
      { cloud: "boat", shape: "small", microsPerHour: 18_000 },
      { cloud: "modal", shape: "small", microsPerHour: 5 },
    ],
  } as const
  const prices = pricesWith(released, [
    { cloud: "boat", shape: "small", dollarsPerHour: 1.5 },
  ])
  assert.deepEqual(
    prices.prices.map(({ microsPerHour }) => microsPerHour),
    [1_500_000, 5],
  )
  const machine = {
    ...ORDER,
    id: "one",
    place: 1,
    madeAtMs: 0,
    readyAtMs: 0,
    stopped: true,
    endsAtMs: 1_800_000,
  }
  const unknown = { ...machine, shape: "odd" }
  assert.deepEqual(wouldHaveCost([machine, unknown], prices, 9_000_000), {
    dollars: 0.75,
    withoutAPrice: 1,
  })
})

async function freePorts(count: number): Promise<number[]> {
  const servers = Array.from({ length: count }, () => createServer())
  await Promise.all(
    servers.map((one) => new Promise<void>((done) => one.listen(0, "127.0.0.1", done))),
  )
  const ports = servers.map((one) => (one.address() as AddressInfo).port)
  await Promise.all(servers.map((one) => new Promise((done) => one.close(done))))
  return ports
}

async function outsideIn(folder: string) {
  const [control, website, ...free] = await freePorts(SERVICES.length + 2)
  const each = <T>(value: (port: number) => T) =>
    Object.fromEntries(SERVICES.map((name, at) => [name, value(free[at])])) as Record<
      Service,
      T
    >
  const settings = join(folder, "settings.json")
  const outside = await startOutside(
    {
      folder: join(folder, "outside"),
      settings,
      gatewayData: join(folder, "gateway"),
      realAgents: false,
      website: `http://127.0.0.1:${website}`,
      control,
      ports: each((port) => port),
      addresses: each((port) => `http://127.0.0.1:${port}`),
    },
    Date.now,
  )
  const at = (port: number) => `http://127.0.0.1:${port}`
  return {
    ...outside,
    website,
    settings: (value: object) => writeFileSync(settings, JSON.stringify(value)),
    act: async (body: object) => {
      const response = await fetch(`${at(control)}/do`, {
        method: "POST",
        body: JSON.stringify(body),
      })
      return { status: response.status, body: (await response.json()) as object }
    },
    state: async () =>
      (await (await fetch(`${at(control)}/state`)).json()) as {
        readonly machines: readonly { readonly id: string; readonly state: string }[]
      },
  }
}

test("[STANDIN-004|test|modal-calls] Modal's stand-in starts, runs, refuses a wrong key and obeys the limit", () =>
  inFolder(async (folder) => {
    const outside = await outsideIn(folder)
    try {
      const program = outside.environment.gateway.NESSA_COMPUTE_MODAL_NODE
      const token = { id: "ak-local", secret: "as-local" }
      const ask = async (body: object) => {
        const child = spawnAsync(
          program,
          ["helper.mjs"],
          JSON.stringify({ token, ...body }),
        )
        return JSON.parse((await child).stdout) as Record<string, never>
      }
      const start = { op: "start", name: "a", group: "g", index: "0", shape: "none" }
      const more = { ask: "x", until: "9", region: null, timeMs: 60_000 }
      outside.settings({ machines: { most: 1, startSeconds: 0, stopSeconds: 0 } })
      const { ok } = await ask({ ...start, ...more })
      const { id, state } = ok as { id: string; state: string }
      assert.equal(state, "ready")
      assert.deepEqual((await ask({ ...start, ...more })).ok, ok)
      assert.equal(
        ((await ask({ ...start, ...more, name: "b" })).error as { kind: string }).kind,
        "quota",
      )
      const script = "cat; exit 3"
      const input = Buffer.from("hi").toString("base64")
      const run = { op: "run", id, script, input, timeMs: 5000, keep: 100 }
      const stdout = { bytes: input, cut: false }
      assert.deepEqual((await ask(run)).ok, {
        code: 3,
        stdout,
        stderr: { bytes: "", cut: false },
      })
      await ask({ op: "stop", ids: [id] })
      assert.deepEqual((await ask({ op: "list", group: null })).ok, [])
      const wrong = await ask({
        op: "list",
        group: null,
        token: { id: "a", secret: "b" },
      })
      assert.equal((wrong.error as { kind: string }).kind, "keyRefused")
    } finally {
      await outside.close()
    }
  }))

test("[STANDIN-005|test|lambda-calls] Lambda's stand-in is reached over its API and its ssh", () =>
  inFolder(async (folder) => {
    const outside = await outsideIn(folder)
    try {
      const api = outside.environment.gateway.NESSA_COMPUTE_LAMBDA_API
      const headers = { authorization: "Bearer local-lambda-key" }
      const call = async (path: string, body?: object) => {
        const init = body && { method: "POST", body: JSON.stringify(body) }
        return (await (await fetch(`${api}${path}`, { headers, ...init })).json()) as {
          readonly data: never
        }
      }
      const launch = {
        region_name: "us-west-1",
        instance_type_name: "gpu_1x_a100",
        tags: [],
      }
      const { instance_ids } = (await call("/instance-operations/launch", launch))
        .data as {
        instance_ids: string[]
      }
      const [{ ip, status }] = (await call("/instances")).data as {
        ip: string
        status: string
      }[]
      assert.equal(status, "active")
      const ssh = outside.environment.gateway.NESSA_SSH_PROGRAM
      const ran = await spawnAsync(
        ssh,
        [
          "-T",
          "-i",
          "key",
          "--",
          `ubuntu@${ip}`,
          "echo nessa-reached >&2; exec sh -c 'cat; exit 4'",
        ],
        "bytes",
      )
      assert.deepEqual(ran, { code: 4, stdout: "bytes", stderr: "nessa-reached\n" })
      await call("/instance-operations/terminate", { instance_ids })
      const after = await spawnAsync(ssh, ["--", `ubuntu@${ip}`, "true"], "")
      assert.equal(after.code, 255)
      const programs = join(folder, "it's a folder")
      const usual = join(folder, "usual")
      mkdirSync(programs)
      mkdirSync(usual)
      writeFileSync(join(usual, "ssh"), '#!/bin/sh\necho "real $*"\n')
      chmodSync(join(usual, "ssh"), 0o755)
      const elsewhere = ["-N", "--", "me@host", "ubuntu@203.0.113.1"]
      const real = await spawnAsync(
        sshProgram(programs, "http://127.0.0.1:1"),
        elsewhere,
        "",
        usual,
      )
      assert.equal(real.stdout, "real -N -- me@host ubuntu@203.0.113.1\n")
      const pretend = await spawnAsync(
        sshProgram(folder, "http://127.0.0.1:1"),
        ["--", "ubuntu@203.0.113.1"],
        "",
      )
      assert.equal(pretend.code, 255)
      const { port } = new URL(api)
      const foreign: readonly Record<string, string>[] = [
        { origin: "https://a.example" },
        { host: `a.example:${port}` },
      ]
      for (const from of foreign) assert.equal(await statusFrom(Number(port), from), 403)
    } finally {
      await outside.close()
    }
  }))

test("[STANDIN-006|test|github-installs-and-sends] GitHub's stand-in installs the app and signs what it sends", () =>
  inFolder(async (folder) => {
    const outside = await outsideIn(folder)
    const got: (string | undefined)[] = []
    const website = createServer((request, response) => {
      got.push(request.headers["x-hub-signature-256"] as string, request.url)
      request.resume()
      response.end("{}")
    })
    await new Promise<void>((done) => website.listen(outside.website, "127.0.0.1", done))
    try {
      const { NESSA_GITHUB_WEB_URL: web, GITHUB_APP_SLUG: slug } =
        outside.environment.website
      const page = await (
        await fetch(`${web}/apps/${slug}/installations/new?state=s`)
      ).text()
      const link =
        /href="([^"]*installation_id=42[^"]*)"/
          .exec(page)?.[1]
          .replaceAll("&#38;", "&") ?? ""
      const back = new URL(link).searchParams
      assert.deepEqual([back.get("state"), back.get("installation_id")], ["s", "42"])
      const exchange = async () =>
        (await (
          await fetch(`${web}/login/oauth/access_token`, {
            method: "POST",
            headers: { "content-type": "application/json" },
            body: JSON.stringify({ code: back.get("code") }),
          })
        ).json()) as { readonly access_token?: string }
      assert.ok((await exchange()).access_token)
      assert.equal((await exchange()).access_token, undefined)
      assert.equal((await outside.act({ do: "github-event", event: "push" })).status, 200)
      assert.match(got[0] ?? "", /^sha256=[0-9a-f]{64}$/)
      assert.equal(got[1], "/api/github/webhook")
      assert.equal((await outside.act({ do: "github-event", event: "x" })).status, 400)
    } finally {
      website.close()
      await outside.close()
    }
  }))

test("[STANDIN-007|test|voice-call] a call hears what is said for it, and a secret opens one call", () =>
  inFolder(async (folder) => {
    const outside = await outsideIn(folder)
    try {
      const file = outside.environment.gateway.NESSA_VOICE_REALTIME
      const { apiBase, callUrl } = JSON.parse(readFileSync(file, "utf8")) as Record<
        string,
        string
      >
      const minted = await fetch(`${apiBase}/v1/realtime/client_secrets`, {
        method: "POST",
        headers: { authorization: "Bearer sk-local" },
        body: JSON.stringify({
          expires_after: { seconds: 60 },
          session: { tools: [{ name: "send_to_agent" }] },
        }),
      })
      const { value } = (await minted.json()) as { readonly value: string }
      const types: string[] = []
      const tools: string[] = []
      const call = new WebSocket(`${callUrl}/?secret=${value}`)
      call.on("message", (raw) =>
        types.push((JSON.parse(String(raw)) as { type: string }).type),
      )
      await new Promise((done, fail) => call.once("message", done).once("error", fail))
      const done = new Promise<void>((finished) =>
        call.on("message", (raw) => {
          tools.push(...(/"name":"(\w+)"/.exec(String(raw))?.slice(1) ?? []))
          if (String(raw).includes("response.done")) finished()
        }),
      )
      assert.deepEqual((await outside.act({ do: "say", words: "Fix it" })).body, {
        calls: 1,
      })
      await done
      assert.deepEqual([types[0], types.at(-1)], ["session.created", "response.done"])
      await outside.act({ do: "say", words: "Yes", tool: { name: "pick_choice" } })
      await until(() => types.filter((type) => type === "response.done").length === 2)
      assert.deepEqual(tools, ["send_to_agent"])
      const again = new WebSocket(`${callUrl}/?secret=${value}`)
      await assert.rejects(
        new Promise((open, fail) => again.once("open", open).once("error", fail)),
      )
      call.close()
    } finally {
      await outside.close()
    }
  }))

async function until(done: () => boolean) {
  for (let tries = 0; !done(); tries += 1) {
    assert.ok(tries < 200, "it took too long")
    await new Promise((next) => setTimeout(next, 10))
  }
}

const statusFrom = (port: number, headers: Readonly<Record<string, string>>) =>
  new Promise<number | undefined>((done, fail) =>
    request({ port, path: "/ssh", method: "POST", headers }, (answer) => {
      answer.resume()
      done(answer.statusCode)
    })
      .once("error", fail)
      .end("{}"),
  )

async function spawnAsync(
  program: string,
  args: readonly string[],
  input: string,
  path = process.env.PATH ?? "",
) {
  const { systemProcesses } = await import("../src/process.ts")
  const ran = await systemProcesses().runUntil(
    {
      command: program,
      args,
      env: { PATH: path },
      stdin: input,
      tag: "outside-test",
    },
    new AbortController().signal,
  )
  return { code: ran.status, stdout: ran.stdout, stderr: ran.stderr }
}

test("[STANDIN-009|test|boxes-follow-the-settings] the machines for agents follow the settings, and are listed and stopped here", () =>
  inFolder(async (folder) => {
    const outside = await outsideIn(folder)
    const boxes = join(folder, "outside", "boxes")
    const says = (name: string) =>
      existsSync(join(boxes, name)) ? readFileSync(join(boxes, name), "utf8") : null
    try {
      assert.equal(outside.environment.gateway.NESSA_CLOUD_BOX_HOST, boxes)
      assert.equal(readFileSync(join(boxes, "env"), "utf8").includes("BOX_HOST"), false)
      assert.match(readFileSync(join(boxes, "config.json"), "utf8"), /"agents"/)
      outside.settings({
        machines: { most: 2, startSeconds: 3, stopSeconds: 4 },
        dials: { boat: { delayMs: 50, away: true } },
      })
      await outside.state()
      const names = ["most", "slow-starts", "slow-stops", "slow-removals", "slow"]
      assert.deepEqual(names.map(says), ["2", "3000", "4000", "4000", "50"])
      assert.notEqual(says("away"), null)
      outside.settings({ machines: { most: null, startSeconds: 0, stopSeconds: 0 } })
      await outside.state()
      assert.deepEqual([...names, "away"].map(says), Array(6).fill(null))

      mkdirSync(join(boxes, "vms", "one"))
      const running = spawnSync("sh", ["-c", "sleep 60 >/dev/null 2>&1 & echo $!"], {
        env: { ...process.env, NESSA_EVAL_WORLD: join(boxes, "vms", "one") },
      })
      const pid = running.stdout.toString().trim()
      assert.match(pid, /^\d+$/)
      process.kill(Number(pid), 0)
      const states = async () =>
        (await outside.state()).machines.map(({ state }) => state)
      assert.deepEqual(await states(), ["ready"])
      assert.equal((await outside.act({ do: "stop-machine", id: "one" })).status, 200)
      assert.deepEqual(await states(), ["stopped"])
      const left = spawnSync("ps", ["-o", "stat=", "-p", pid], { encoding: "utf8" })
      assert.match(left.stdout.trim(), /^(Z.*)?$/)
    } finally {
      await outside.close()
    }
  }))

test("[STANDIN-009|test|boxes-stay-over-a-restart] what is on a machine for agents is there after a restart", () =>
  inFolder(async (folder) => {
    const plan = { root: join(folder, "boxes") }
    writeFileSync(join(folder, "package.json"), JSON.stringify({ type: "module" }))
    prepareBoxCloud(plan)
    const unpacked = spawnSync(join(plan.root, "bin/zstd"), [
      join(plan.root, "bundle.tar.zst"),
    ])
    assert.deepEqual(unpacked.stdout, readFileSync(join(plan.root, "bundle.tar")))
    mkdirSync(join(plan.root, "vms", "one"))
    writeFileSync(join(plan.root, "vms", "one", "kept.txt"), "kept")
    await endBox(plan.root, "one")
    prepareBoxCloud(plan)
    assert.deepEqual(
      boxesIn(plan.root).map(({ id, state }) => [id, state]),
      [["one", "stopped"]],
    )
    assert.equal(readFileSync(join(plan.root, "vms", "one", "kept.txt"), "utf8"), "kept")
    for (const [platform, shims] of [
      ["linux", false],
      ["darwin", true],
    ] as const) {
      const root = join(folder, platform)
      prepareBoxCloud({ ...plan, root, platform })
      assert.equal(existsSync(join(root, "bin", "setsid")), shims)
    }
  }))

test("[STANDIN-009|test|an-agent-asks-for-a-machine] a mock agent is told to use a new machine, from a git project of its own", () =>
  inFolder(async (folder) => {
    const git = (cwd: string, ...args: string[]) =>
      spawnSync("git", ["-C", cwd, ...args], {
        encoding: "utf8",
        env: { ...process.env, ...outside.environment.gateway },
      })
    spawnSync("git", ["init", "-q", folder])
    const outside = await outsideIn(folder)
    try {
      const asks = (agent: string) =>
        outside.act({ do: "next-turn-on-a-new-machine", agent })
      assert.equal((await asks("claude")).status, 200)
      assert.equal((await asks("nobody")).status, 400)
      const gateway = join(folder, "gateway")
      assert.equal(git(join(gateway, "workspace"), "rev-parse", "HEAD").status, 0)
      const machine = join(folder, "outside", "boxes", "vms", "one")
      mkdirSync(machine)
      for (const place of [join(gateway, "dev"), machine])
        assert.notEqual(git(place, "rev-parse", "--git-dir").status, 0, place)
    } finally {
      await outside.close()
    }
  }))
