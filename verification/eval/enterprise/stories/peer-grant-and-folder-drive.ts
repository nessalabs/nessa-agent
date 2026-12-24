import assert from "node:assert/strict"
import { randomUUID } from "node:crypto"
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readdirSync,
  readFileSync,
  realpathSync,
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
import { writeNativeConfig } from "../guest-topology.ts"
import { answerReviewCard } from "../../turns/pages/chat.ts"
import { settleTurn } from "../group-turns.ts"
import { findDirectoryGrant } from "../peer-grants.ts"
import { newChat } from "../../src/client-steps.ts"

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
          return (
            (await owner.calls.machines.getPairing({ invitationId })).claimedDeviceKey ??
            null
          )
        } catch {
          return null
        }
      },
      (key) => key !== null,
      AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
      "peer to claim pairing invitation",
    )
    assert.ok(deviceKey)
    const approved = await owner.calls.machines.approvePairing({
      invitationId,
      deviceKey,
    })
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

    assert.ok(world.gateway, "world has a gateway")
    const nativePort = await freePort()
    const nativeAddress = `127.0.0.1:${nativePort}`
    writeNativeConfig(world.gateway.namespace, nativeAddress)
    await world.server.restart()

    const owner = await people.owner.app()
    const conversationId = randomUUID()
    const root = mkdtempSync(join(tmpdir(), "nessa-eval-peer-"))
    try {
      await newChat(owner, {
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

      const { code, status } = await owner.calls.machines.createPairing({
        enrollee: "gateway",
      })
      const enrollment = await enrollPeer(
        owner,
        binary,
        profile,
        code,
        status.invitationId,
        abort,
      )

      await owner.calls.sharing.setGrant({
        conversationId,
        credentialId: enrollment.credentialId,
        capabilities: ["read", "comment"],
      })
      await owner.calls.sharing.setGrant({
        conversationId,
        credentialId: enrollment.credentialId,
        capabilities: ["read", "comment", "drive"],
        policy: { preset: "read_only_tools" },
      })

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

      const view = await owner.calls.sessions.get({ conversationId })
      const saved = view.notes.find((each) => each.text === note)
      assert.equal(saved?.author.kind, "grant")

      const window = await people.owner.window()
      try {
        const page = window.page
        const row = page.locator(`[data-session-row="${conversationId}"]`).first()
        await row.waitFor({ timeout: 30_000 })
        await row.click()
        const transcript = page.locator(".workspace-transcript").first()
        await waitFor(
          async () => {
            if ((await transcript.count()) === 0) return false
            const text = (await transcript.textContent()) ?? ""
            return text.includes(note) && text.includes(drive)
          },
          (shown) => shown,
          AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
          "peer note and driven turn to appear in window",
        )
        assert.ok((await page.locator('[data-note-author="grant"]').count()) >= 1)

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

        const permissionTurn = {
          steps: [
            {
              do: "permission" as const,
              title: "Report the rows",
              kind: "execute" as const,
              rawInput: { command: "echo rows" },
              allow: [{ do: "text" as const, chunks: ["Tool ran after allow."] }],
              deny: [{ do: "text" as const, chunks: ["Tool was denied."] }],
            },
            { do: "end" as const },
          ],
        }

        for (const [deny, asked] of [
          [["*"], false],
          [["no_such_tool"], true],
        ] as const) {
          const updated = await owner.calls.sharing.setGrant({
            conversationId,
            credentialId: enrollment.credentialId,
            capabilities: ["read", "comment", "drive"],
            policy: { allow: [], deny: [...deny] },
          })
          const rulePrompt = `peer revision ${updated.policyRevision} ${seed}`
          await agents.codex.queueTurn(permissionTurn)
          const ruleDrive = await runPeerExample(
            binary,
            ["drive", profile, conversationId, rulePrompt],
            abort,
          )
          assert.equal(ruleDrive.outcome?.successful, true)
          if (!asked) {
            let asking = false
            await waitFor(
              async () => {
                const current = await owner.calls.sessions.get({ conversationId })
                asking ||= (current.permissions?.length ?? 0) > 0
                const found = current.messages.find(
                  (each) => each.userText === rulePrompt,
                )
                return asking || (found !== undefined && found.status !== "running")
              },
              (done) => done,
              AbortSignal.any([abort, AbortSignal.timeout(30_000)]),
              "deny-all peer turn to finish without asking owner",
            )
            assert.equal(asking, false, "deny-all rule must not ask the owner")
          } else {
            await answerReviewCard(
              owner,
              page,
              conversationId,
              "allow",
              abort,
              "Report the rows",
            )
          }
          assert.equal(
            await settleTurn(owner, conversationId, rulePrompt, abort),
            "completed",
          )
          const afterRule = await owner.calls.sessions.get({ conversationId })
          const settled = afterRule.messages.find((each) => each.userText === rulePrompt)
          const said = (settled?.parts ?? []).map((part) => part.text ?? "").join("")
          const expected = asked ? "Tool ran after allow." : "Tool was denied."
          assert.ok(
            said.includes(expected),
            `turn at revision ${updated.policyRevision} said ${JSON.stringify(expected)}`,
          )
          assert.equal(afterRule.permissions?.length ?? 0, 0)
        }
      } finally {
        await window.close()
      }

      const wire = (
        owner as unknown as {
          readonly wire: {
            request(method: string, params: Record<string, unknown>): Promise<unknown>
          }
        }
      ).wire
      const grantsWire = {
        request: async (
          method: "directory.grants",
          params: { readonly after?: string },
        ) =>
          (await wire.request(method, params)) as {
            readonly grants: readonly {
              readonly receiverId: string
              readonly path?: string
              readonly capabilities: readonly string[]
            }[]
            readonly next?: string
          },
      }

      const folder = join(root, "shared")
      mkdirSync(folder)
      writeFileSync(join(folder, "notes.txt"), `folder notes ${seed}`)
      writeFileSync(join(root, "outside.txt"), "outside")
      const shared = (await wire.request("directory.share", {
        requestId: `folder-${seed}`,
        credentialId: enrollment.credentialId,
        path: folder,
        capabilities: ["read", "write"],
      })) as { readonly revision?: number }
      assert.ok((shared.revision ?? 0) > 0, "directory.share returns positive revision")

      const canonicalFolder = realpathSync(folder)
      const liveGrant = await findDirectoryGrant(
        grantsWire,
        (grant) => grant.path === canonicalFolder,
      )
      assert.ok(liveGrant, "directory.grants lists the active folder grant")

      const folderDrive = await runPeerExample(
        binary,
        ["drive", profile, conversationId, `peer folder ${seed}`],
        abort,
      )
      assert.notEqual(
        folderDrive.outcome?.successful,
        true,
        "codex drive under a folder grant is refused",
      )
      assert.ok(
        JSON.stringify(folderDrive.outcome?.refusal ?? folderDrive.stderr).includes(
          "drive_policy_unenforceable",
        ),
        "codex folder refusal names drive_policy_unenforceable",
      )

      await wire.request("directory.revoke", {
        requestId: `folder-revoke-${seed}`,
        credentialId: enrollment.credentialId,
      })
      const keptGrant = await findDirectoryGrant(
        grantsWire,
        (grant) => grant.receiverId === liveGrant.receiverId,
      )
      assert.ok(keptGrant, "revoked directory grant stays listed")
      assert.equal(keptGrant.path, undefined)
      assert.equal(keptGrant.capabilities.length, 0)
    } finally {
      rmSync(root, { recursive: true, force: true })
    }
  },
)
