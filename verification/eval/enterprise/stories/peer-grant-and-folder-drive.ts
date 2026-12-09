import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs"
import { tmpdir } from "node:os"
import { join } from "node:path"
import {
  gateway,
  mock,
  person,
  story,
  systemProcesses,
  waitFor,
  type PersonClient,
} from "../../src/index.ts"
import { repoRoot } from "../../src/capabilities.ts"
import { freePort } from "../../src/gateway-env.ts"
import { settleTurn } from "../group-turns.ts"

type PeerOutcome = {
  readonly successful?: boolean
  readonly refusal?: unknown
  readonly enrollment?: {
    readonly phase?: string
    readonly credentialId?: string
    readonly accessEpoch?: number
  }
}

function peerOutcome(text: string): PeerOutcome | null {
  const lines = text.trim().split("\n")
  for (let index = lines.length - 1; index >= 0; index -= 1) {
    const line = lines[index] ?? ""
    if (!line.startsWith("{")) continue
    try {
      return JSON.parse(line) as PeerOutcome
    } catch {
      return null
    }
  }
  return null
}

async function runPeerExample(
  binary: string,
  args: readonly string[],
  abort: AbortSignal,
): Promise<{
  readonly status: number | null
  readonly outcome: PeerOutcome | null
  readonly stderr: string
}> {
  const result = await systemProcesses().runUntil(
    {
      command: binary,
      args,
      env: { PATH: process.env.PATH ?? "" },
      tag: `eval-peer-${args[0] ?? "cmd"}`,
    },
    AbortSignal.any([abort, AbortSignal.timeout(60_000)]),
  )
  return {
    status: result.status,
    outcome: peerOutcome(result.stdout),
    stderr: result.stderr.trim(),
  }
}

async function enrollPeer(
  owner: PersonClient,
  binary: string,
  profile: string,
  code: string,
  invitationId: number[],
  abort: AbortSignal,
): Promise<{ readonly credentialId: string; readonly accessEpoch?: number }> {
  const processes = systemProcesses()
  const child = processes.spawn({
    command: binary,
    args: ["pair", profile, "peer"],
    env: { PATH: process.env.PATH ?? "" },
    tag: "eval-peer-pair",
    stdin: `${code}\n`,
  })
  try {
    const deviceKey = await waitFor(
      async () => {
        try {
          return (await owner.pairing.status(invitationId)).claimedDeviceKey ?? null
        } catch {
          return null
        }
      },
      (key) => key !== null,
      AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
      "peer to claim pairing invitation",
    )
    assert.ok(deviceKey)
    const approved = await owner.pairing.approve(invitationId, deviceKey)
    assert.equal(approved.activationStopped, undefined)
    await child.exited
    const enrollment = await waitFor(
      async () => {
        const read = await runPeerExample(binary, ["status", profile], abort)
        return read.outcome?.enrollment?.phase === "active" &&
          read.outcome.enrollment.credentialId
          ? read.outcome.enrollment
          : null
      },
      (found) => found !== null,
      AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
      "peer enrollment to become active",
    )
    assert.ok(enrollment?.credentialId)
    return {
      credentialId: enrollment.credentialId,
      accessEpoch: enrollment.accessEpoch,
    }
  } finally {
    if (child.exitStatus() === undefined && child.pid > 0) {
      processes.signalGroup(child.pid, "SIGKILL")
      await child.exited
    }
  }
}

export default story(
  {
    rule: "SHARE-008",
    scenario: "peer-grant-comment-drive-and-folder",
    needs: ["world.local", "world.window.chromium", "agent.mock"],
    world: {
      gateway: gateway.local(),
      people: { owner: person({ role: "owner" }) },
      agents: { codex: mock.codex() },
    },
  },
  async ({ world, people, agents, seed, abort }) => {
    const binary = join(repoRoot, "target/debug/examples/read_only_sync")
    assert.ok(
      existsSync(binary),
      `build peer example first (cargo build -p nessa-client-core --example read_only_sync): ${binary}`,
    )

    const nativePort = await freePort()
    const nativeAddress = `127.0.0.1:${nativePort}`
    await world.server.restart({
      env: {
        NESSA_NATIVE_ENABLED: "1",
        NESSA_NATIVE_LISTEN_ADDRESS: nativeAddress,
      },
    })
    assert.ok(world.gateway, "world has a gateway")

    const owner = await people.owner.client()
    const conversationId = randomUUID()
    const root = mkdtempSync(join(tmpdir(), "nessa-eval-peer-"))
    try {
      await owner.conversation.create({
        conversationId,
        agent: agents.codex.kind,
      })
      const stateRoot = join(root, "state")
      const cache = join(root, "cache")
      mkdirSync(stateRoot, { mode: 0o700 })
      mkdirSync(cache, { mode: 0o700 })
      const profile = join(root, "profile.json")
      writeFileSync(
        profile,
        JSON.stringify({
          stateRoot,
          stateDirectory: "device",
          cache,
          gatewayAddress: nativeAddress,
        }),
        { mode: 0o600 },
      )

      const { code, status } = await owner.pairing.create({ enrollee: "gateway" })
      const enrollment = await enrollPeer(
        owner,
        binary,
        profile,
        code,
        status.invitationId,
        abort,
      )

      await owner.conversation.share(conversationId, enrollment.credentialId, [
        "read",
        "comment",
      ])
      await owner.conversation.share(
        conversationId,
        enrollment.credentialId,
        ["read", "comment", "drive"],
        { preset: "read_only_tools" },
      )

      const note = `peer note ${seed}`
      const drive = `peer drive ${seed}`
      const commented = await runPeerExample(
        binary,
        ["comment", profile, conversationId, note],
        abort,
      )
      assert.equal(commented.outcome?.successful, true)

      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: [`peer reply ${seed}`] }, { do: "end" }],
      })
      const driven = await runPeerExample(
        binary,
        ["drive", profile, conversationId, drive],
        abort,
      )
      assert.equal(driven.outcome?.successful, true)
      assert.equal(await settleTurn(owner, conversationId, drive, abort), "completed")

      const view = await owner.conversation.read(conversationId)
      const saved = view.notes.find((each) => each.text === note)
      assert.equal(saved?.author.kind, "grant")

      const window = await people.owner.window()
      try {
        const page = window.page
        const row = page.locator(`[data-session-row="${conversationId}"]`).first()
        await row.waitFor({ timeout: 30_000 })
        await row.click()
        await waitFor(
          async () => {
            const text = (await page.locator(".workspace-transcript").textContent()) ?? ""
            return text.includes(note) && text.includes(drive)
          },
          (shown) => shown,
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
          "peer note and driven turn to appear in window",
        )
        assert.ok((await page.locator('[data-note-author="grant"]').count()) >= 1)
      } finally {
        await window.close()
      }

      const usesDir = join(world.gateway.namespace, "access-grants", "grant-uses")
      const records = existsSync(usesDir)
        ? readdirSync(usesDir).map(
            (name) =>
              JSON.parse(readFileSync(join(usesDir, name), "utf8")) as {
                readonly target?: {
                  readonly conversationId?: string
                  readonly action?: string
                }
                readonly grant?: { readonly principalId?: string }
              },
          )
        : []
      const mine = records.filter(
        (record) => record.target?.conversationId === conversationId,
      )
      for (const action of ["conversation.comment", "conversation.drive"]) {
        const recorded = mine.find((record) => record.target?.action === action)
        assert.ok(
          recorded?.grant?.principalId?.startsWith("gateway:"),
          `grant audit record for ${action} names peer`,
        )
      }

      await owner.conversation.share(
        conversationId,
        enrollment.credentialId,
        ["read", "comment", "drive"],
        { allow: [], deny: ["*"] },
      )
      const deniedPrompt = `peer deny all ${seed}`
      await agents.codex.queueTurn({
        steps: [{ do: "text", chunks: ["denied ok"] }, { do: "end" }],
      })
      const deniedDrive = await runPeerExample(
        binary,
        ["drive", profile, conversationId, deniedPrompt],
        abort,
      )
      assert.equal(deniedDrive.outcome?.successful, true)
      assert.equal(
        await settleTurn(owner, conversationId, deniedPrompt, abort),
        "completed",
      )
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  },
)
