import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import test from "node:test"

test("workflow installs go through the shared pnpm action", () => {
  const action = readFileSync(".github/actions/pnpm-install/action.yml", "utf8")
  assert.match(action, /pnpm install --frozen-lockfile --prefer-offline/)
  assert.match(action, /inputs\.save == 'true'/)
  assert.match(action, /steps\.cache\.outputs\.cache-hit != 'true'/)
  assert.match(action, /continue-on-error: true/)
  const steps = action.split("\n    - name: ").slice(1)
  const install = steps.find((step) => step.startsWith("Install from the lockfile"))
  const save = steps.find((step) => step.startsWith("Save the pnpm store"))
  assert.ok(install)
  assert.ok(save)
  assert.equal(install.includes("continue-on-error"), false)
  assert.match(save, /continue-on-error: true/)

  const setup = readFileSync(".github/actions/pnpm-setup/action.yml", "utf8")
  assert.match(setup, /corepack enable/)
  assert.match(setup, /corepack install/)
  assert.match(action, /uses: \.\/\.github\/actions\/pnpm-setup/)
  assert.equal(action.includes("corepack enable"), false)

  const localAuth = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const release = readFileSync(".github/workflows/release.yml", "utf8")
  const dependencyAudit = readFileSync(".github/workflows/dependency-audit.yml", "utf8")
  assert.match(dependencyAudit, /uses: \.\/\.github\/actions\/pnpm-setup/)
  for (const [path, text] of [
    [".github/workflows/local-auth.yml", localAuth],
    [".github/workflows/release.yml", release],
    [".github/workflows/dependency-audit.yml", dependencyAudit],
  ]) {
    assert.equal(text.includes("corepack enable"), false, path)
    assert.equal(text.includes("pnpm install --frozen-lockfile"), false, path)
  }
  const localSteps = localAuth.split("\n      - ").slice(1)
  const optional = localSteps.find((step) =>
    step.startsWith("name: Install optional desktop measurement dependencies"),
  )
  assert.ok(optional)
  assert.match(optional, /if: env\.NESSA_DESKTOP_PERFORMANCE == 'true'/)
  assert.match(optional, /uses: \.\/\.github\/actions\/pnpm-install/)
  assert.equal(optional.includes("save:"), false)
  assert.equal(
    localSteps.filter(
      (step) =>
        step !== optional && step.includes("uses: ./.github/actions/pnpm-install"),
    ).length,
    5,
  )
  const evalWorld = readFileSync(".github/actions/eval-world/action.yml", "utf8")
  assert.match(evalWorld, /uses: \.\/\.github\/actions\/pnpm-install\n/)
  assert.equal(localAuth.match(/uses: \.\/\.github\/actions\/eval-world/g)?.length, 3)
  const stack = localSteps.find((step) =>
    step.startsWith("name: Install the Nessa stack's own dependencies"),
  )
  assert.ok(stack)
  assert.match(stack, /uses: \.\/\.github\/actions\/pnpm-install/)
  assert.match(stack, /directory: deploy\/aws\/cdk/)
  assert.equal(stack.includes("save:"), false)
  assert.match(action, /working-directory: \$\{\{ inputs\.directory \}\}/)
  assert.match(action, /inputs\.directory != '\.' && '--ignore-workspace'/)
  assert.equal(
    localAuth.match(/save: \$\{\{ github\.ref == 'refs\/heads\/main' \}\}/g)?.length,
    2,
  )
  assert.equal(release.match(/uses: \.\/\.github\/actions\/pnpm-install/g)?.length, 2)
  assert.equal(
    release.match(/save: \$\{\{ github\.ref == 'refs\/heads\/main' \}\}/g)?.length,
    2,
  )

  const smoke = localAuth.slice(
    localAuth.indexOf("Install native desktop smoke dependencies"),
  )
  const step = smoke.slice(0, smoke.indexOf("\n      - "))
  assert.match(step, /uses: \.\/\.github\/actions\/pnpm-install/)
  assert.equal(step.includes("save:"), false)
})

test("desktop performance is manual, Mac-only, and keeps the existing budget", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  assert.match(
    workflow,
    /desktop-performance:\n\s+description: [^\n]+\n\s+type: boolean\n\s+default: false/,
  )
  assert.match(
    workflow,
    /NESSA_DESKTOP_PERFORMANCE: \$\{\{ github\.event_name == 'workflow_dispatch' && inputs\['desktop-performance'\] \}\}/,
  )
  for (const name of [
    "Install optional desktop measurement dependencies",
    "Install the optional desktop measurement browser",
    "Record the desktop measurement host",
    "Measure the desktop frame budget on Mac",
  ]) {
    const step = workflow
      .split("\n      - ")
      .find((entry) => entry.startsWith(`name: ${name}\n`))
    assert.ok(step, name)
    assert.match(step, /if: env\.NESSA_DESKTOP_PERFORMANCE == 'true'/, name)
    assert.equal(step.includes("continue-on-error:"), false, name)
  }
  assert.match(workflow, /pnpm eval --only PERFBUDGET-001/)
  assert.equal(workflow.match(/NESSA_DESKTOP_PERFORMANCE: /g)?.length, 1)
  assert.ok(
    workflow.indexOf("NESSA_DESKTOP_PERFORMANCE: ") >
      workflow.indexOf("\n  macos-tests:"),
  )
})
