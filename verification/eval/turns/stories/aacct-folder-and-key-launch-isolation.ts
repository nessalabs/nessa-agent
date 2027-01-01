import assert from "node:assert/strict"
import { join } from "node:path"
import { repoRoot } from "../../src/capabilities.ts"
import { story, systemProcesses } from "../../src/index.ts"

const LAUNCH_TESTS = [
  "a_launch_on_a_folder_account_runs_in_that_accounts_folder",
  "a_launch_on_a_key_account_is_handed_its_own_key_read_at_each_start",
] as const

type AccountLaunchEvidence = {
  readonly home: string
  readonly folder: string
  readonly leaked: readonly string[]
  readonly defaultHome: string
  readonly defaultSignIns: readonly string[]
}

type AccountKeyLaunchEvidence = {
  readonly home: string
  readonly folder: string
  readonly first: readonly string[]
  readonly second: readonly string[]
  readonly removed: readonly string[]
}

export default story(
  {
    rule: "AACCT-003",
    scenario: "folder-account-turn-is-isolated",
    needs: ["world.local"],
    world: {},
  },
  async ({ world, abort }) => {
    const processes = systemProcesses()
    const built = process.env.NESSA_ACCOUNT_LAUNCH_TESTS
    const crate = join(repoRoot, "crates/nessa-server")
    const result = await processes.runUntil(
      {
        command: built ?? "cargo",
        args: [
          ...(built === undefined ? ["test", "-p", "nessa-server", "--lib", "--"] : []),
          "--exact",
          ...LAUNCH_TESTS.map(
            (name) => `composition::agent::launch_configuration_tests::${name}`,
          ),
          "--nocapture",
        ],
        cwd: built === undefined ? repoRoot : crate,
        env: {
          ...(process.env as Record<string, string>),
          ...(built === undefined ? {} : { CARGO_MANIFEST_DIR: crate }),
        },
        tag: `account-launch-${world.id}`,
      },
      abort,
    )

    const lines = result.stdout.split("\n")
    const folderLine = lines.find((line) => line.startsWith("account-launch "))
    assert.ok(
      folderLine,
      `the launch test printed no evidence (exit ${result.status}): ${result.stderr.slice(-600)}`,
    )
    const evidence = JSON.parse(
      folderLine.slice("account-launch ".length),
    ) as AccountLaunchEvidence
    assert.equal(
      evidence.home,
      evidence.folder,
      `the agent ran in ${evidence.home}, not the account's folder ${evidence.folder}`,
    )
    assert.deepEqual(
      evidence.leaked,
      [],
      `a launch on the account was handed ${evidence.leaked.join(", ")}`,
    )
    assert.equal(
      evidence.defaultHome,
      "default",
      `a launch on default ran in ${evidence.defaultHome}, not the agent's own home`,
    )
    assert.ok(
      evidence.defaultSignIns.length > 0,
      "the control launch on default was handed no sign-in",
    )

    const keyLine = lines.find((line) => line.startsWith("account-key-launch "))
    assert.ok(
      keyLine,
      `the key launch test printed no evidence (exit ${result.status}): ${result.stderr.slice(-600)}`,
    )
    const keyEvidence = JSON.parse(
      keyLine.slice("account-key-launch ".length),
    ) as AccountKeyLaunchEvidence
    assert.equal(
      keyEvidence.home,
      keyEvidence.folder,
      `a key account's agent ran in ${keyEvidence.home}, not its folder ${keyEvidence.folder}`,
    )
    assert.equal(keyEvidence.first.length, 1)
    assert.ok(
      keyEvidence.first[0]?.endsWith(":1111"),
      `the first start on a key account was handed ${keyEvidence.first.join(", ") || "nothing"}`,
    )
    assert.equal(keyEvidence.second.length, 1)
    assert.ok(
      keyEvidence.second[0]?.endsWith(":2222"),
      `the start after the key changed was handed ${keyEvidence.second.join(", ") || "nothing"}`,
    )
    assert.deepEqual(
      keyEvidence.removed,
      [],
      `a start after the key was deleted was handed ${keyEvidence.removed.join(", ")}`,
    )
    assert.equal(
      result.status,
      0,
      `the launch tests failed (exit ${result.status}): ${result.stderr.slice(-600)}`,
    )
  },
)
