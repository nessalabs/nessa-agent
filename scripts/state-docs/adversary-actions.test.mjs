import { test } from "node:test"
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { fileURLToPath } from "node:url"
import { probes as cellRouting } from "./probes/cell-routing.mjs"
import { probes as connectorRefresh } from "./probes/connector-refresh.mjs"
import { probes as costLimits } from "./probes/cost-limits.mjs"
import { probes as usageReconcile } from "./probes/usage-reconcile.mjs"
import { probes as hostedRestore } from "./probes/hosted-restore.mjs"
import { probes as egressLedgerHold } from "./probes/egress-ledger-hold.mjs"
import { probes as budgetExhausted } from "./probes/budget-exhausted.mjs"
import { probes as modelAccountKeys } from "./probes/model-account-keys.mjs"
import { probes as agentAccounts } from "./probes/agent-accounts.mjs"
import { probes as conversationAccount } from "./probes/conversation-account.mjs"
import { probes as agentAccountSignIn } from "./probes/agent-account-sign-in.mjs"
import { probes as githubInstallationTokens } from "./probes/github-installation-tokens.mjs"
import { probes as githubAppRegistration } from "./probes/github-app-registration.mjs"
import { probes as deploymentSecrets } from "./probes/deployment-secrets.mjs"
import { probes as modelEgress } from "./probes/model-egress.mjs"
import { probes as sandboxController } from "./probes/sandbox-controller.mjs"
import { probes as sandboxLifecycle } from "./probes/sandbox-lifecycle.mjs"
import { probes as sandboxLostLease } from "./probes/sandbox-lost-lease.mjs"
import { probes as sandboxEgressRefresh } from "./probes/sandbox-egress-refresh.mjs"
import { probes as sandboxMcpChannels } from "./probes/sandbox-mcp-channels.mjs"
import { probes as sandboxBoatKey } from "./probes/sandbox-boat-key.mjs"
import { probes as sandboxEc2Key } from "./probes/sandbox-ec2-key.mjs"
import { probes as sandboxProviderKey } from "./probes/sandbox-provider-key.mjs"
import { probes as sandboxRunner } from "./probes/sandbox-runner.mjs"
import { probes as sandboxRuns } from "./probes/sandbox-runs.mjs"
import { probes as sandboxTurn } from "./probes/sandbox-turn.mjs"
import { probes as teamProfile } from "./probes/team-profile.mjs"

const probes = [
  ...cellRouting,
  ...connectorRefresh,
  ...costLimits,
  ...usageReconcile,
  ...hostedRestore,
  ...egressLedgerHold,
  ...budgetExhausted,
  ...modelAccountKeys,
  ...agentAccounts,
  ...conversationAccount,
  ...agentAccountSignIn,
  ...githubInstallationTokens,
  ...githubAppRegistration,
  ...deploymentSecrets,
  ...modelEgress,
  ...sandboxController,
  ...sandboxLifecycle,
  ...sandboxLostLease,
  ...sandboxEgressRefresh,
  ...sandboxMcpChannels,
  ...sandboxBoatKey,
  ...sandboxEc2Key,
  ...sandboxProviderKey,
  ...sandboxRunner,
  ...sandboxRuns,
  ...sandboxTurn,
  ...teamProfile,
]

const pages = [
  "services/cells/cell-routing.md",
  "services/gateway/connector-refresh.md",
  "services/gateway/cost-limits.md",
  "services/gateway/usage-reconcile.md",
  "services/gateway/egress-ledger-hold.md",
  "services/gateway/budget-exhausted.md",
  "services/gateway/model-account-keys.md",
  "services/gateway/agent-accounts.md",
  "services/gateway/conversation-account.md",
  "services/gateway/agent-account-sign-in.md",
  "services/gateway/github-installation-tokens.md",
  "services/gateway/github-app-registration.md",
  "services/gateway/deployment-secrets.md",
  "services/gateway/hosted-restore.md",
  "services/gateway/model-egress.md",
  "services/gateway/model-egress-budget.md",
  "services/gateway/sandbox-controller.md",
  "services/gateway/sandbox-controller-restore.md",
  "services/gateway/sandbox-controller-lost.md",
  "services/gateway/sandbox-controller-forfeit.md",
  "services/gateway/sandbox-boat-key.md",
  "services/gateway/sandbox-ec2-key.md",
  "services/gateway/sandbox-egress-refresh.md",
  "services/gateway/sandbox-lifecycle.md",
  "services/gateway/sandbox-lost-lease.md",
  "services/gateway/sandbox-lost-wake.md",
  "services/gateway/sandbox-mcp-channels.md",
  "services/gateway/sandbox-provider-key.md",
  "services/gateway/sandbox-runner.md",
  "services/gateway/sandbox-runs.md",
  "services/gateway/sandbox-turn.md",
  "services/gateway/sandbox-turn-defences.md",
  "services/gateway/team-profile.md",
]

const read = (path) =>
  readFileSync(
    fileURLToPath(new URL(`../../docs/state/${path}`, import.meta.url)),
    "utf8",
  )

const withoutModuleLine = (text) => text.replace(/^-+ MODULE \w+ -+$/m, "")

const page = (path) => {
  const text = read(path)
  const id = text.match(/^id: (\S+)$/m)[1]
  const spec = read(text.match(/^ {2}spec: (\S+)$/m)[1])
  const section = text.split(/^## Adversary actions$/m)[1]?.split(/^## /m)[0]
  return { id, spec, section }
}

const ticked = (cell) => [...cell.matchAll(/`([^`]+)`/g)].map((match) => match[1])

const rows = (section) =>
  section
    .split("\n")
    .filter((line) => line.startsWith("| "))
    .slice(2)
    .map((line) => line.slice(2, -2).split(" | "))

const documents = new Map(pages.map(page).map((entry) => [entry.id, entry]))

test("every contract model page lists its adversary actions, each with a control that removes its defence and breaks a named rule", () => {
  for (const path of pages) {
    const { spec, section } = page(path)
    assert.ok(section, `${path} has no "## Adversary actions" section`)
    const table = rows(section)
    assert.ok(table.length > 0, `${path} lists no adversary action`)
    for (const [action, defence, control, breaks] of table) {
      const name = ticked(action)[0]
      assert.match(
        spec,
        new RegExp(`^${name}(\\(.*\\))? ==$`, "m"),
        `${path}: ${name} is not an action of the model`,
      )
      const flags = ticked(defence)
      assert.ok(flags.length > 0, `${path}: ${name} names no defence`)
      const probe = probes.find(
        (candidate) =>
          candidate.name === control &&
          documents.has(candidate.document) &&
          withoutModuleLine(documents.get(candidate.document).spec) ===
            withoutModuleLine(spec),
      )
      assert.ok(probe, `${path}: no probe named "${control}" runs against this model`)
      const mutated = probe.mutate(spec)
      for (const flag of flags) {
        const choice = new RegExp(`^${flag} == .*$`, "m")
        const chosen = spec.match(choice)
        assert.ok(chosen, `${path}: ${flag} is not a design choice of the model`)
        assert.notEqual(
          mutated.match(choice)?.[0],
          chosen[0],
          `${path}: "${control}" keeps ${flag}`,
        )
      }
      const rules = ticked(breaks)
      assert.ok(rules.length > 0, `${path}: "${control}" names no broken rule`)
      for (const rule of rules) {
        assert.ok(
          probe.expectedRules.includes(rule),
          `${path}: "${control}" is not expected to break ${rule}`,
        )
      }
    }
  }
})
