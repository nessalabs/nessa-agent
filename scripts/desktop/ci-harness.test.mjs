import assert from "node:assert/strict"
import { readdirSync, readFileSync } from "node:fs"
import test from "node:test"
import { productOutputs, protocolOutputs } from "../product-protocol/outputs.mjs"
import { RELEASE_TARGETS, releaseBundles } from "./release-assets.mjs"
import { checkLinuxBuildPrerequisites } from "./workflow-prerequisites.mjs"

test("local-auth integration harness is locked to its declared tools", () => {
  const manifest = JSON.parse(
    readFileSync(".github/harnesses/local-auth/package.json", "utf8"),
  )
  const lock = JSON.parse(
    readFileSync(".github/harnesses/local-auth/package-lock.json", "utf8"),
  )
  assert.deepEqual(lock.packages[""].dependencies, manifest.dependencies)
  assert.deepEqual(manifest.dependencies, {
    "@nessa/client": "file:./packages/nessa-client",
    tsx: "4.23.13",
    ws: "8.18.3",
  })
  assert.deepEqual(lock.packages["node_modules/@nessa/client"], {
    resolved: "packages/nessa-client",
    link: true,
  })
  for (const dependency of ["tsx", "ws"]) {
    const installed = lock.packages[`node_modules/${dependency}`]
    assert.equal(installed.version, manifest.dependencies[dependency])
    assert.match(installed.integrity, /^sha512-/)
  }
})

test("gateway staging covers canonical source paths consumed by protocol generation fixtures", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const start = workflow.indexOf("      - name: Prepare gateway contract harness")
  const end = workflow.indexOf("      - run: npm install --ignore-scripts", start)
  assert.ok(start >= 0 && end > start, "gateway staging boundary is present")
  const stage = workflow.slice(start, end)
  const trees = [...stage.matchAll(/shutil\.copytree\('([^']+)'/g)].map(
    (match) => match[1],
  )
  const files = new Set([...stage.matchAll(/'([^'\r\n]+)'/g)].map((match) => match[1]))
  const inputs = new Set()
  for (const name of [
    "scripts/generate-product-protocol.mjs",
    "scripts/product-protocol/protocol-generation.test.mjs",
  ])
    for (const match of readFileSync(name, "utf8").matchAll(
      /["'](crates\/[^"'\r\n]+\.(?:rs|json))["']/g,
    ))
      inputs.add(match[1])
  assert.ok(inputs.size > 0, "generation declares canonical source inputs")
  for (const input of [
    ...inputs,
    ...Object.values(protocolOutputs).map(({ path }) => path),
    ...Object.values(productOutputs),
  ])
    assert.ok(
      files.has(input) || trees.some((tree) => input.startsWith(`${tree}/`)),
      `gateway cut is missing ${input}`,
    )
})

test("local and CI aggregate the same named frontend and native checks", () => {
  const root = JSON.parse(readFileSync("package.json", "utf8"))
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  assert.match(root.scripts.check, /pnpm frontend:check/)
  for (const script of ["server:fmt:check", "server:clippy", "server:test"]) {
    assert.ok(
      root.scripts[script].includes("-p nessa-device-client"),
      `${script} covers native bindings`,
    )
    assert.ok(
      root.scripts[script].includes("-p nessa-vault"),
      `${script} covers the vault security contract`,
    )
  }
  for (const [aggregate, script, command] of [
    ["sdk:check", "sdk:docs:check", "node scripts/check-sdk-docs.mjs"],
    ["check", "mcp:check", "node scripts/check-mcp.mjs"],
    ["check", "desktop:check", "node scripts/check-desktop.mjs"],
  ]) {
    assert.ok(root.scripts[aggregate].includes(`pnpm ${script}`))
    assert.ok(workflow.includes(`run: ${command}`), `CI is missing ${script}`)
  }
  const parts = root.scripts["frontend:check"].split(" && ")
  assert.deepEqual(parts, [
    "pnpm frontend:static",
    "pnpm test",
    "pnpm build",
    "pnpm bundle:check",
  ])
  for (const run of [parts[0], parts[1], `${parts[2]} && ${parts[3]}`])
    assert.ok(
      workflow.replaceAll("\r\n", "\n").includes(`run: ${run}\n`),
      `CI is missing ${run}`,
    )
  assert.match(
    workflow,
    /cargo fmt -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-conversation -p nessa-conversation-stores -p nessa-gateway -p nessa-gateway-frame-core -p nessa-gateway-frame -p nessa-gateway-people -p nessa-gateway-machines -p nessa-gateway-sessions -p nessa-gateway-work -p nessa-gateway-desk -p nessa-gateway-follows -p nessa-protocol -p nessa-projection -p nessa-types -p nessa-product-values -p nessa-catalog -p nessa-client-core -p nessa-device-client -p nessa-agent-domain -p nessa-agent-engine -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk -p nessa-timer -p nessa-vault -p nessa-cloud-contract -p nessa-cloud-sealing -p nessa-cloud-client-core -p nessa-cloud-client -p nessa-publish -p nessa-publish-core -p nessa-account-key-core -p nessa-account-key -p nessa-copies-core -p nessa-copies -p nessa-builders-core -p nessa-builders -p nessa-https-archives -p nessa-artifacts -p nessa-attachments -p nessa-peer-gateways -p nessa-mcp-authorization -p nessa-webhooks -p nessa-device-pairing -p nessa-backup -p nessa-telemetry -p nessa-issues -p nessa-docs -p nessa-shared-docs-core -p nessa-shared-docs -p nessa-ssh-forward -p nessa-host-core -p nessa-login-shell -p nessa-artifacts-core -p nessa-auth-core -p nessa-catalog-core -p nessa-agent-core -p nessa-conversation-core -p nessa-deployment-core -p nessa-docs-core -p nessa-egress-core -p nessa-enterprise-core -p nessa-issues-core -p nessa-mcp-auth-core -p nessa-projection-core -p nessa-routing-core -p nessa-sandbox-core -p nessa-vault-core -p nessa-hpke -- --check/,
  )
  assert.equal(
    root.scripts.architecture,
    "node --test scripts/architecture/*.test.mjs && node scripts/check-architecture.mjs",
  )
  assert.match(workflow, /node --test scripts\/architecture\/\*\.test\.mjs/)
  assert.match(workflow, /node scripts\/check-architecture\.mjs/)
  // A deadlocked test fails the step in minutes, not at the job's six-hour
  // limit (#366). The package list is one build; the runner overlaps binaries.
  assert.match(
    workflow,
    /run: node scripts\/cargo-test-parallel\.mjs --concurrency 2 --partition \$\{\{ matrix\.partition \}\} -- -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-conversation -p nessa-conversation-stores -p nessa-gateway -p nessa-gateway-frame-core -p nessa-gateway-frame -p nessa-gateway-people -p nessa-gateway-machines -p nessa-gateway-sessions -p nessa-gateway-work -p nessa-gateway-desk -p nessa-gateway-follows -p nessa-protocol -p nessa-projection -p nessa-types -p nessa-product-values -p nessa-catalog -p nessa-client-core -p nessa-device-client -p nessa-agent-domain -p nessa-agent-engine -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk -p nessa-timer -p nessa-vault -p nessa-cloud-contract -p nessa-cloud-sealing -p nessa-cloud-client-core -p nessa-cloud-client -p nessa-publish -p nessa-publish-core -p nessa-account-key-core -p nessa-account-key -p nessa-copies-core -p nessa-copies -p nessa-builders-core -p nessa-builders -p nessa-https-archives -p nessa-artifacts -p nessa-attachments -p nessa-peer-gateways -p nessa-mcp-authorization -p nessa-webhooks -p nessa-device-pairing -p nessa-backup -p nessa-telemetry -p nessa-issues -p nessa-docs -p nessa-shared-docs-core -p nessa-shared-docs -p nessa-ssh-forward -p nessa-host-core -p nessa-login-shell -p nessa-artifacts-core -p nessa-auth-core -p nessa-catalog-core -p nessa-agent-core -p nessa-conversation-core -p nessa-deployment-core -p nessa-docs-core -p nessa-egress-core -p nessa-enterprise-core -p nessa-issues-core -p nessa-mcp-auth-core -p nessa-projection-core -p nessa-routing-core -p nessa-sandbox-core -p nessa-vault-core -p nessa-hpke\r?\n\s+timeout-minutes: \d+\r?\n/,
  )
  assert.doesNotMatch(
    workflow,
    /run: cargo test -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-conversation -p nessa-conversation-stores -p nessa-gateway -p nessa-gateway-frame-core -p nessa-gateway-frame -p nessa-gateway-people -p nessa-gateway-machines -p nessa-gateway-sessions -p nessa-gateway-work -p nessa-gateway-desk -p nessa-gateway-follows -p nessa-protocol -p nessa-projection -p nessa-types -p nessa-product-values -p nessa-catalog -p nessa-client-core -p nessa-device-client -p nessa-agent-domain -p nessa-agent-engine -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk -p nessa-timer -p nessa-vault -p nessa-cloud-contract -p nessa-cloud-sealing -p nessa-cloud-client-core -p nessa-cloud-client -p nessa-publish -p nessa-publish-core -p nessa-account-key-core -p nessa-account-key -p nessa-copies-core -p nessa-copies -p nessa-builders-core -p nessa-builders -p nessa-https-archives -p nessa-artifacts -p nessa-attachments -p nessa-peer-gateways -p nessa-mcp-authorization -p nessa-webhooks -p nessa-device-pairing -p nessa-backup -p nessa-telemetry -p nessa-issues -p nessa-docs -p nessa-shared-docs-core -p nessa-shared-docs -p nessa-ssh-forward -p nessa-host-core -p nessa-login-shell -p nessa-artifacts-core -p nessa-auth-core -p nessa-catalog-core -p nessa-agent-core -p nessa-conversation-core -p nessa-deployment-core -p nessa-docs-core -p nessa-egress-core -p nessa-enterprise-core -p nessa-issues-core -p nessa-mcp-auth-core -p nessa-projection-core -p nessa-routing-core -p nessa-sandbox-core -p nessa-vault-core -p nessa-hpke\b/,
  )
  // Both Windows partitions compile the same package graph; the remaining
  // partition owns dependency crates' tests, including the vault's regressions.
  assert.match(
    workflow,
    /run: node scripts\/cargo-test-parallel\.mjs --concurrency 2 --partition \$\{\{ matrix\.partition \}\} -- -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-conversation -p nessa-conversation-stores -p nessa-gateway -p nessa-gateway-frame-core -p nessa-gateway-frame -p nessa-gateway-people -p nessa-gateway-machines -p nessa-gateway-sessions -p nessa-gateway-work -p nessa-gateway-desk -p nessa-gateway-follows -p nessa-protocol -p nessa-projection -p nessa-types -p nessa-product-values -p nessa-catalog -p nessa-client-core -p nessa-device-client -p nessa-agent-domain -p nessa-agent-engine -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk -p nessa-timer -p nessa-vault -p nessa-cloud-contract -p nessa-cloud-sealing -p nessa-cloud-client-core -p nessa-cloud-client -p nessa-publish -p nessa-publish-core -p nessa-account-key-core -p nessa-account-key -p nessa-copies-core -p nessa-copies -p nessa-builders-core -p nessa-builders -p nessa-https-archives -p nessa-artifacts -p nessa-attachments -p nessa-peer-gateways -p nessa-mcp-authorization -p nessa-webhooks -p nessa-device-pairing -p nessa-backup -p nessa-telemetry -p nessa-issues -p nessa-docs -p nessa-shared-docs-core -p nessa-shared-docs -p nessa-ssh-forward -p nessa-host-core -p nessa-login-shell -p nessa-artifacts-core -p nessa-auth-core -p nessa-catalog-core -p nessa-agent-core -p nessa-conversation-core -p nessa-deployment-core -p nessa-docs-core -p nessa-egress-core -p nessa-enterprise-core -p nessa-issues-core -p nessa-mcp-auth-core -p nessa-projection-core -p nessa-routing-core -p nessa-sandbox-core -p nessa-vault-core -p nessa-hpke\r?\n/,
  )
  // The coverage gate runs the same SDK tests again, instrumented, in its own job.
  assert.match(
    workflow,
    /run: bash scripts\/check-sdk-domain-coverage\.sh\r?\n\s+timeout-minutes: \d+\r?\n/,
  )
  assert.match(
    workflow,
    /cargo clippy -p nessa-local-storage -p nessa-auth -p nessa-server -p nessa-conversation -p nessa-conversation-stores -p nessa-gateway -p nessa-gateway-frame-core -p nessa-gateway-frame -p nessa-gateway-people -p nessa-gateway-machines -p nessa-gateway-sessions -p nessa-gateway-work -p nessa-gateway-desk -p nessa-gateway-follows -p nessa-protocol -p nessa-projection -p nessa-types -p nessa-product-values -p nessa-catalog -p nessa-client-core -p nessa-device-client -p nessa-agent-domain -p nessa-agent-engine -p nessa-session-store -p nessa-mcp-client -p nessa-acp -p nessa-sdk -p nessa-timer -p nessa-vault -p nessa-cloud-contract -p nessa-cloud-sealing -p nessa-cloud-client-core -p nessa-cloud-client -p nessa-publish -p nessa-publish-core -p nessa-account-key-core -p nessa-account-key -p nessa-copies-core -p nessa-copies -p nessa-builders-core -p nessa-builders -p nessa-https-archives -p nessa-artifacts -p nessa-attachments -p nessa-peer-gateways -p nessa-mcp-authorization -p nessa-webhooks -p nessa-device-pairing -p nessa-backup -p nessa-telemetry -p nessa-issues -p nessa-docs -p nessa-shared-docs-core -p nessa-shared-docs -p nessa-ssh-forward -p nessa-host-core -p nessa-login-shell -p nessa-artifacts-core -p nessa-auth-core -p nessa-catalog-core -p nessa-agent-core -p nessa-conversation-core -p nessa-deployment-core -p nessa-docs-core -p nessa-egress-core -p nessa-enterprise-core -p nessa-issues-core -p nessa-mcp-auth-core -p nessa-projection-core -p nessa-routing-core -p nessa-sandbox-core -p nessa-vault-core -p nessa-hpke --all-targets -- -D warnings/,
  )
  // The database opener's privacy checks answer differently on each OS, so
  // they run in the matrix, as `pnpm check` runs them locally.
  assert.match(root.scripts.check, /pnpm database:check/)
  assert.match(workflow, /run: cargo test -p nessa-local-database/)
  assert.match(
    workflow,
    /run: cargo clippy -p nessa-local-database --all-targets -- -D warnings/,
  )
  assert.match(workflow, /npm ci --ignore-scripts/)
})

test("Linux coverage is its own job, and assembly stays with the native smoke in theirs", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  // Hosted Windows checks this file out with CRLF. A search that requires a
  // bare LF after the job key misses every header there, and check-desktop
  // fails the matrix leg after the Rust tests have already passed.
  const asWindowsCheckout = workflow.replace(/\r\n/g, "\n").replace(/\n/g, "\r\n")
  for (const checkout of [workflow, asWindowsCheckout]) {
    const jobAt = (name) => checkout.search(new RegExp(`\\n  ${name}:\\r?\\n`))
    const desktopStart = jobAt("linux-desktop")
    const localAuthStart = jobAt("local-auth")
    const coverageStart = jobAt("sdk-domain-coverage")
    const checksStart = jobAt("required-checks")
    assert.ok(desktopStart !== -1, "linux-desktop job")
    assert.ok(localAuthStart > desktopStart, "local-auth follows linux-desktop")
    assert.ok(coverageStart > localAuthStart, "sdk-domain-coverage follows local-auth")
    assert.ok(checksStart > coverageStart, "required-checks follows sdk-domain-coverage")
    const desktop = checkout.slice(desktopStart, localAuthStart)
    const localAuth = checkout.slice(localAuthStart, coverageStart)
    const coverage = checkout.slice(coverageStart, checksStart)
    assertCoverageJobSplit(desktop, localAuth, coverage, checkout)
  }
})

function assertCoverageJobSplit(desktop, localAuth, coverage, workflow) {
  // Assembly and the smoke share a runner of their own, so the Rust tests do
  // not wait in front of them and they do not wait behind the Rust tests.
  assert.match(desktop, /name: Assemble the Linux desktop runtime/)
  assert.match(desktop, /pnpm desktop:smoke/)
  assert.match(desktop, /needs: changes\r?\n/)
  assert.doesNotMatch(desktop, /cargo-test-parallel/)
  assert.doesNotMatch(
    localAuth,
    /run: [^\n]*(prepare\.mjs|desktop:smoke|install-linux-build-deps)/,
  )
  assert.doesNotMatch(localAuth, /run: bash scripts\/check-sdk-domain-coverage\.sh/)
  assert.match(coverage, /bash scripts\/check-sdk-domain-coverage\.sh/)
  assert.match(coverage, /NESSA_SDK_COVERAGE_TARGET: target\/sdk-domain-coverage/)
  assert.match(coverage, /prefix-key: sdk-domain-coverage/)
  assert.match(coverage, /cache-workspace-crates: "true"/)
  assert.doesNotMatch(coverage, /prepare\.mjs|desktop:smoke/)
  const evalWorld = readFileSync(".github/actions/eval-world/action.yml", "utf8")
  assert.equal(workflow.match(/uses: Swatinem\/rust-cache@v2/g)?.length, 8)
  assert.equal(
    workflow.match(/github\.event\.inputs\.rust-cache != 'cold'/g)?.length,
    8,
    "a cold measurement skips the cache and nothing else",
  )
  assert.equal(
    workflow.match(
      /uses: \.\/\.github\/actions\/eval-world\r?\n\s+with:\r?\n\s+rust-cache: \$\{\{ github\.event\.inputs\.rust-cache \|\| 'restore' \}\}/g,
    )?.length,
    3,
  )
  assert.match(
    evalWorld,
    /uses: Swatinem\/rust-cache@v2\r?\n\s+if: inputs\.rust-cache != 'cold'/,
  )
  assert.match(workflow, /options:\s+- restore\s+- cold\s+default: restore/)
}

test("the Linux desktop job uniquely owns direct runtime assembly", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  assert.equal(workflow.match(/run: node scripts\/desktop\/prepare\.mjs/g)?.length, 1)
  assert.match(
    workflow,
    /name: Assemble the Linux desktop runtime\s+id: runtime\s+if: \$\{\{ !cancelled\(\) \}\}\s+env:\s+NESSA_RUNTIME_PROFILE: \$\{\{ needs\.changes\.outputs\.packaging != 'false' && 'release' \|\| 'dev' \}\}\s+run: node scripts\/desktop\/prepare\.mjs/,
  )
  // The release assembles the runtime only inside the bundle build, through
  // the config's beforeBuildCommand, so what it verifies is what it packaged.
  const releaseWorkflow = readFileSync(".github/workflows/release.yml", "utf8")
  assert.doesNotMatch(releaseWorkflow, /scripts\/desktop\/prepare\.mjs/)
  assert.match(
    releaseWorkflow,
    /target: x86_64-unknown-linux-gnu\s+updater-target: linux-x86_64\s/,
  )
  assert.match(
    releaseWorkflow,
    /run: pnpm app:build --target \$\{\{ matrix\.target \}\} \$\{\{ matrix\.bundles && format\('--bundles \{0\}', matrix\.bundles\) \|\| '' \}\}/,
  )
})

test("native Linux verification matches the release distribution and retains smoke commands", () => {
  const integration = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const release = readFileSync(".github/workflows/release.yml", "utf8")
  for (const newline of ["\n", "\r\n"]) {
    const checkout = (text) => text.replace(/\r?\n/g, newline)
    const jobs = workflowJobs(checkout(integration))
    const native = jobs.find(([name]) => name === "linux-desktop")?.[1]
    const tests = jobs.find(([name]) => name === "local-auth")?.[1]
    const shipping = workflowJobs(checkout(release)).find(
      ([name]) => name === "build",
    )?.[1]
    assert.ok(
      native && tests && shipping,
      "native verification, the test matrix and the release build jobs exist",
    )
    const linux = shipping.match(
      /- runner: (ubuntu-\d{2}\.\d{2})\r?\n\s+target: x86_64-unknown-linux-gnu/,
    )
    assert.ok(linux, "the Linux release declares an explicit Ubuntu baseline")
    assert.ok(
      native.includes(`runs-on: ${linux[1]}${newline}`),
      "native verification must use the release's Linux distribution",
    )
    assert.ok(
      native.includes(`key: ${linux[1]}${newline}`),
      "Linux Rust cache must distinguish the selected distribution's ABI",
    )
    const matrix = tests.match(/matrix:\s+os: \[([^\]]+)\]/)
    assert.ok(matrix, "the test matrix declares its platforms")
    assert.deepEqual(
      matrix[1].split(",").map((name) => name.trim()),
      ["windows-latest"],
    )
    const linuxTests = jobs.find(([name]) => name === "linux-tests")?.[1]
    assert.ok(linuxTests, "the Linux tests have a job")
    assert.ok(
      linuxTests.includes(
        `os: [${linux[1]}]${newline}        partition: [all]${newline}`,
      ),
      "the Linux tests must use the release's Linux distribution",
    )
    assert.ok(
      tests.includes("key: ${{ runner.os == 'Linux' && matrix.os || '' }}"),
      "Linux Rust cache must distinguish the selected distribution's ABI",
    )
    assert.match(
      native,
      /run: bash scripts\/desktop\/install-linux-build-deps\.sh webkit2gtk-driver xvfb/,
    )
    assert.match(native, /run: node scripts\/check-desktop\.mjs/)
    assert.match(native, /run: node scripts\/desktop\/prepare\.mjs/)
    assert.match(native, /run: xvfb-run --auto-servernum pnpm desktop:smoke/)
    assert.match(native, /run: pnpm eval:native/)
    assert.match(
      native,
      /pnpm eval --tier pr --require world\.window\.native --require agent\.mock\.claude/,
    )
    for (const rule of ["APPUPDATE-001", "BUILTAPP-001", "BUILTAPP-002", "BUILTAPP-003"])
      assert.ok(native.includes(`--only ${rule}`), `${rule} runs in linux-desktop`)
  }
})

function assertLinuxBuildPrerequisites(workflow, name) {
  const normalized = workflow.replaceAll("\r\n", "\n")
  const jobs = workflowJobs(normalized)
  assert.ok(jobs.length > 0, `${name} has an unsupported jobs mapping`)
  checkLinuxBuildPrerequisites(jobs, name)
}

test("every Linux build installs the one list of host build dependencies", () => {
  for (const name of readdirSync(".github/workflows").filter((file) =>
    /\.ya?ml$/.test(file),
  )) {
    const workflow = readFileSync(`.github/workflows/${name}`, "utf8")
    // Continuation lines joined, so a package list below `apt-get install \`
    // is on the same line as the command that installs it.
    // A development package installed by hand is a second list of what the
    // host builds against.
    assert.doesNotMatch(
      workflow.replace(/\\\r?\n\s*/g, " "),
      /apt-get install[^\n]*-dev\b/,
      `${name} installs its own list`,
    )
    for (const newline of ["\n", "\r\n"])
      assertLinuxBuildPrerequisites(workflow.replace(/\r?\n/g, newline), name)
  }
})

test("the host dependency gate exempts known non-Linux runners and guarded steps", () => {
  const guard = "runner.os != 'Linux'"
  const expression = `\${{ ${guard} }}`
  const mac = `jobs:
  package:
    runs-on: "macos-15" # Hosted runner.
    steps:
      - run: pnpm app:build
`
  const mixed = `jobs:
  verify:
    strategy:
      matrix:
        os: [macos-latest, ubuntu-latest, windows-latest]
    runs-on: \${{ matrix.os }}
    steps:
      - run: echo setup
      -
        run: node scripts/check-desktop.mjs
        if: ${expression}
`
  for (const fixture of [
    mac,
    mac.replace('"macos-15"', "windows-11-arm"),
    mixed,
    mixed.replace("      -\n", "      - # The guard belongs to this step.\n"),
    mixed.replace(expression, `"${expression}" # Elsewhere`),
    mixed.replace(expression, `'${guard.replaceAll("'", "''")}' # Elsewhere`),
    mixed.replace(expression, `${guard} # Elsewhere`),
  ])
    for (const newline of ["\n", "\r\n"])
      assertLinuxBuildPrerequisites(fixture.replaceAll("\n", newline), "fixture.yml")
})

test("the host dependency gate reads a shared step list in every job that uses it", () => {
  const shared = (step, alias = "*shared") => `jobs:
  mac:
    runs-on: macos-latest
    steps: &shared
      - ${step}
  linux:
    runs-on: ubuntu-latest
    steps: ${alias}
`
  const build = "run: node scripts/check-desktop.mjs"
  const guarded = `${build}\n        if: \${{ !cancelled() && runner.os != 'Linux' }}`
  assertLinuxBuildPrerequisites(shared(guarded), "fixture.yml")
  assert.throws(
    () => assertLinuxBuildPrerequisites(shared(build), "fixture.yml"),
    /fixture\.yml:linux builds the host without the list/,
  )
  for (const alias of ["*missing", "&shared", "*shared\n      - run: echo extra"])
    assert.throws(
      () => assertLinuxBuildPrerequisites(shared(guarded, alias), "fixture.yml"),
      /fixture\.yml:linux has an unsupported steps list/,
    )
  const either = guarded.replace("&&", "||")
  assert.throws(
    () => assertLinuxBuildPrerequisites(shared(either), "fixture.yml"),
    /builds the host without the list/,
  )
})

test("Linux-capable builds need their own earlier dependency step", () => {
  const mixed = `    strategy:
      matrix:
        include:
          - runner: macos-latest
          - runner: ubuntu-latest
    runs-on: \${{ matrix.runner }}`
  const installer = "run: bash scripts/desktop/install-linux-build-deps.sh"
  const build = "run: pnpm app:build"
  const workflow = (runner, steps, sibling = "") => `jobs:
  package:
${runner}
    steps:
${steps.map((step) => `      - ${step}`).join("\n")}
${sibling}`
  const linux = "    runs-on: ubuntu-latest"
  for (const [scenario, fixture] of [
    ["Linux", workflow(linux, [build])],
    ["explicit pnpm run", workflow(linux, ["run: pnpm run app:build"])],
    ["quoted script argument", workflow(linux, ["run: pnpm run 'app:build'"])],
    ["redirected build", workflow(linux, ["run: pnpm app:build>/tmp/build.log"])],
    ["subshell build", workflow(linux, ["run: (pnpm app:build)"])],
    ["relative native check", workflow(linux, ["run: node ./scripts/check-desktop.mjs"])],
    [
      "real build following heredoc",
      workflow(linux, [
        "run: |\n          cat <<EOF\n          data\n          EOF\n          pnpm app:build",
      ]),
    ],
    [
      "wrapped native check",
      workflow(linux, ["run: xvfb-run --auto-servernum node scripts/check-desktop.mjs"]),
    ],
    [
      "continued shell indentation",
      workflow(linux, ["run: |\n          pnpm\\\n            app:build"]),
    ],
    [
      "folded Linux build",
      workflow(linux, ["run: >\n          pnpm\n          app:build"]),
    ],
    [
      "multiline Linux build",
      workflow(linux, ["run: |\n          pnpm \\\n            app:build"]),
    ],
    [
      "quoted Linux build with a continued word",
      workflow(linux, ['run: "pnpm app:\\\n          build"']),
    ],
    [
      "heredoc opener inside a comment",
      workflow(linux, ["run: |\n          # Example: <<EOF\n          pnpm app:build"]),
    ],
    ["node end of options", workflow(linux, ["run: node -- scripts/check-desktop.mjs"])],
    [
      "node options before the check",
      workflow(linux, ["run: node --enable-source-maps scripts/check-desktop.mjs"]),
    ],
    ["pnpm options before the build", workflow(linux, ["run: pnpm --silent app:build"])],
    [
      "plain scalar broken by a blank line",
      workflow(linux, ["run: echo setup\n\n          pnpm app:build"]),
    ],
    ["quoted command substitution", workflow(linux, ['run: echo "$(pnpm app:build)"'])],
    ["command substitution", workflow(linux, ["run: echo $(pnpm app:build)"])],
    ["backtick substitution", workflow(linux, ["run: echo `pnpm app:build`"])],
    ["mixed", workflow(mixed, [build])],
    ["unresolved runner", workflow("    runs-on: \${{ inputs.runner }}", [build])],
    ["ambiguous labels", workflow("    runs-on: [self-hosted, macos-latest]", [build])],
    ["unknown macOS-like label", workflow("    runs-on: macos-9999", [build])],
    ["unknown Windows-like label", workflow("    runs-on: windows-9999", [build])],
    ["missing runner", workflow("", [build])],
    ["late installer", workflow(linux, [build, installer])],
    [
      "commented installer",
      workflow(linux, [`run: echo setup\n        # ${installer}`, build]),
    ],
    [
      "installer excludes Linux",
      workflow(mixed, [`${installer}\n        if: runner.os != 'Linux'`, build]),
    ],
    [
      "skipped installer with a spaced key",
      workflow(linux, [`${installer}\n        if : \${{ false }}`, build]),
    ],
    [
      "continued installer condition excludes Linux",
      workflow(mixed, [
        `${installer}\n        if: runner.os == 'Linux'\n          && false`,
        build,
      ]),
    ],
    [
      "continued build condition includes Linux",
      workflow(mixed, [`${build}\n        if: runner.os != 'Linux'\n          || true`]),
    ],
    [
      "continued macOS-looking runner is unresolved",
      workflow("    runs-on: macos-latest\n      custom-runner", [build]),
    ],
    [
      "guard on another step",
      workflow(mixed, ["run: echo ok\n        if: runner.os != 'Linux'", build]),
    ],
    [
      "guard on another step with a bare dash between them",
      workflow(mixed, [
        "run: echo ok\n        if: runner.os != 'Linux'",
        `\n        ${build}`,
      ]).replace("- \n", "-\n"),
    ],
    [
      "installer in another job",
      workflow(
        linux,
        [build],
        `  "_Setup": # A sibling's dependencies are not inherited.
    runs-on: ubuntu-latest
    steps:
      - ${installer}`,
      ),
    ],
  ])
    assert.throws(
      () => assertLinuxBuildPrerequisites(fixture, "fixture.yml"),
      { message: "fixture.yml:package builds the host without the list" },
      scenario,
    )

  assertLinuxBuildPrerequisites(workflow(linux, [installer, build]), "fixture.yml")
  assertLinuxBuildPrerequisites(
    "name: Compare desktop:smoke outputs\n" + workflow(linux, ["run: echo ok"]),
    "fixture.yml",
  )
  for (const [scenario, run] of [
    ["echoed command", 'run: echo "pnpm app:build; pnpm desktop:smoke"'],
    [
      "literal heredoc",
      "run: |\n          cat <<'EOF'\n          pnpm app:build\n          EOF",
    ],
    [
      "redirected heredoc",
      "run: |\n          cat <<EOF>/dev/null\n          pnpm app:build\n          EOF",
    ],
    ["commented build", "run: |\n          # pnpm app:build\n          echo ok"],
    ["substitution with a separator", 'run: echo "$(pnpm app:build; echo done)"'],
    ["substitution with an and-list", 'run: echo "$(pnpm app:build&&true)"'],
    ["escaped word", "run: pn\\pm app\\:build"],
    ["path-qualified pnpm", "run: /usr/local/bin/pnpm app:build"],
    ["local pnpm", "run: ./node_modules/.bin/pnpm app:build"],
    [
      "absolute check script",
      "run: node /workspace/nessa-agent/scripts/check-desktop.mjs",
    ],
    ["quoted pieces of a word", "run: pn''pm app:bu\"\"ild"],
    [
      "expanding heredoc",
      "run: |\n          cat <<EOF\n          $(pnpm app:build)\n          EOF",
    ],
  ])
    assert.throws(
      () => assertLinuxBuildPrerequisites(workflow(linux, [run]), "fixture.yml"),
      { message: "fixture.yml:package builds the host without the list" },
      scenario,
    )
  assertLinuxBuildPrerequisites(
    workflow(linux, [installer.replace("run: ", "run: >-\n          "), build]),
    "fixture.yml",
  )
  assertLinuxBuildPrerequisites(
    workflow(linux, [
      installer.replace("run: bash ", "run: |\n          bash \\\n            "),
      build,
    ]),
    "fixture.yml",
  )
  assert.throws(
    () =>
      assertLinuxBuildPrerequisites(
        `jobs:\n  linux: &linux\n    runs-on: ubuntu-latest\n    steps:\n      - ${build}\n  mac:\n    runs-on: macos-latest\n    steps:\n      - ${build}\n`,
        "fixture.yml",
      ),
    /unsupported job boundary/,
  )
  assert.throws(
    () =>
      assertLinuxBuildPrerequisites(
        workflow(linux, [`${installer}\n        ? if\n        : \${{ false }}`, build]),
        "fixture.yml",
      ),
    /unsupported or duplicate field/,
  )
  assert.throws(
    () =>
      assertLinuxBuildPrerequisites(
        workflow(linux, [build]).replace(
          /steps:[\s\S]*/,
          "steps: [{ run: pnpm app:build }]",
        ),
        "fixture.yml",
      ),
    /unsupported steps list/,
  )
  assertLinuxBuildPrerequisites(
    workflow(linux, [
      "name: Prepare pnpm app:build artifacts\n        run: mkdir -p dist",
      `${installer} # Use the shared list.`,
      build,
    ]),
    "fixture.yml",
  )
  assertLinuxBuildPrerequisites(
    workflow(mixed, [`${installer}\n        if: runner.os == 'Linux'`, build]),
    "fixture.yml",
  )
  assert.throws(
    () =>
      assertLinuxBuildPrerequisites(
        workflow(
          "    runs-on: macos-latest",
          ["run: echo ok"],
          `  _Build: &build_job
    runs-on: ubuntu-latest
    steps:
      - ${build}`,
        ),
        "fixture.yml",
      ),
    { message: "fixture.yml:package has an unsupported job boundary" },
  )
})

/**
 * Job keys sit at two spaces. A job timeout sits at four, which is what keeps
 * it distinct from a step timeout further in.
 *
 * GitHub's job id is a letter or `_`, then letters, digits, `_`, or `-`.
 * There is no YAML parser in the dev dependencies, so this is that syntax.
 * A narrower `[a-z][a-z0-9-]*` class folds `sdk_coverage`, `Build`, and
 * `_hidden` into the previous job, and a missing timeout on them passes.
 */
function workflowJobs(workflow) {
  const jobsAt = /^jobs:[ \t]*(?:#[^\r\n]*)?\r?\n/m.exec(workflow)
  if (!jobsAt) return []
  // `on:` uses the same two-space keys (`push:`, `pull_request:`). Jobs are
  // only what follows `jobs:`.
  const jobs = workflow.slice(jobsAt.index + jobsAt[0].length).split(/^(?=[^\s#])/m)[0]
  const headers = [
    ...jobs.matchAll(
      /^ {2}(["']?)([A-Za-z_][A-Za-z0-9_-]*)\1:[ \t]*(?:#[^\r\n]*)?\r?$/gm,
    ),
  ]
  if (/^[ \t]*[^\s#]/m.test(jobs.slice(0, headers[0]?.index ?? jobs.length)))
    throw new Error("unsupported job boundary before the first job")
  return headers.map((header, index) => {
    const start = header.index
    const end = headers[index + 1]?.index ?? jobs.length
    return [header[2], jobs.slice(start, end)]
  })
}

function jobTimeoutMinutes(body) {
  return [...body.matchAll(/^    timeout-minutes: (\d+)\r?$/gm)].map((match) =>
    Number(match[1]),
  )
}

/**
 * Worst case of install-linux-build-deps.sh, in minutes. Each `timeout`
 * duration is followed by its kill-after when the command ignores SIGTERM,
 * and the backoff sleeps run between update attempts, not after the last one.
 */
function aptScriptBudgetMinutes(script) {
  const update = script.match(
    /timeout --kill-after=(\d+)s (\d+)m apt-get "\$\{apt_options\[@\]\}" update/,
  )
  const install = script.match(
    /timeout --kill-after=(\d+)s (\d+)m apt-get "\$\{apt_options\[@\]\}" install/,
  )
  assert.ok(update, "update timeout")
  assert.ok(install, "install timeout")
  const killSec = Number(update[1])
  assert.equal(Number(install[1]), killSec)
  const attempts = script
    .match(/for attempt in ([0-9 ]+);/)[1]
    .trim()
    .split(/\s+/)
    .map(Number)
  const backoffFactor = Number(script.match(/sleep \$\(\(attempt \* (\d+)\)\)/)[1])
  const backoffSec = attempts
    .slice(0, -1)
    .reduce((sum, attempt) => sum + attempt * backoffFactor, 0)
  return (
    attempts.length * (Number(update[2]) + killSec / 60) +
    backoffSec / 60 +
    Number(install[2]) +
    killSec / 60
  )
}

test("apt installs and every CI job are bounded", () => {
  // #653. A silent mirror used to hold the install step until GitHub's
  // six-hour job limit, because nothing around apt-get had a bound.
  const script = readFileSync("scripts/desktop/install-linux-build-deps.sh", "utf8")
  assert.match(script, /Acquire::Retries=3/)
  assert.match(script, /Acquire::http::Timeout=30/)
  assert.match(script, /Acquire::https::Timeout=30/)
  assert.doesNotMatch(script, /sudo\s+-E\b/)
  assert.equal(script.match(/apt-get "\$\{apt_options\[@\]\}"/g)?.length, 2)
  // `update` is the command the mirror stalled in, so it is the one that is
  // retried. `install` stays after the loop: one attempt, its own ceiling.
  // Ubuntu 26.04 names the WebKit driver webkitgtk-webdriver. `apt-cache show`
  // still exits 0 for the old name, so the install reads the candidate.
  assert.match(
    script,
    /for attempt in 1 2 3; do\r?\n {2}if sudo DEBIAN_FRONTEND=noninteractive timeout --kill-after=30s 5m apt-get "\$\{apt_options\[@\]\}" update; then\r?\n {4}break\r?\n {2}fi\r?\n {2}if \[ "\$attempt" -eq 3 \]; then\r?\n {4}echo "apt-get update failed on all three attempts" >&2\r?\n {4}exit 1\r?\n {2}fi\r?\n {2}sleep \$\(\(attempt \* 15\)\)\r?\ndone\r?\n/,
  )
  assert.match(
    script,
    /candidate="\$\(LC_ALL=C apt-cache policy webkit2gtk-driver \| awk '\/\^  Candidate:\/ \{ candidate=\$2 \} END \{ if \(candidate != ""\) print candidate \}'\)"\r?\n {4}if \[ -z "\$candidate" \] \|\| \[ "\$candidate" = "\(none\)" \]; then\r?\n {6}resolved\+=\(webkitgtk-webdriver\)/,
  )
  assert.match(
    script,
    /sudo DEBIAN_FRONTEND=noninteractive timeout --kill-after=30s 45m apt-get "\$\{apt_options\[@\]\}" install -y \\\r?\n {2}"\$\{resolved\[@\]\}"/,
  )
  // 3×(5m+30s) + 15s + 30s + 45m + 30s. The install step has to cover it.
  const scriptBudget = aptScriptBudgetMinutes(script)
  assert.equal(scriptBudget, 62.75)

  // Minutes, from 21 green local-auth runs on 2026-10-07 and the four release
  // runs that exist. local-auth stays 140, set when it also held the 65
  // minute apt step: its 60 minute Rust test step is the bound that has to
  // elapse inside it now. linux-desktop is 120 because that apt step and at
  // most 17 minutes of everything else (run 43811777001) have to fit. The
  // release build is 120 because 65 + 25.7 does too.
  // windows-server-tests is 95 because its test step is 90 and setup is at
  // most 4 minutes. Run 41947356093 was still inside server-other at 70.
  const bounds = {
    "local-auth.yml": {
      workflows: 10,
      changes: 10,
      "gateway-contract": 45,
      frontend: 60,
      "conversation-checks": 100,
      evals: 140,
      "linux-desktop": 120,
      "live-world": 75,
      "local-auth": 140,
      "linux-tests": 140,
      "macos-tests": 140,
      "windows-server-tests": 95,
      "windows-compile": 60,
      "sdk-domain-coverage": 60,
      "state-models": 45,
      "model-controls": 90,
      "required-checks": 10,
      "every-check": 15,
    },
    "release.yml": {
      version: 10,
      "updater-key": 30,
      build: 120,
      "host-bundle": "host-bundle.yml",
      release: 15,
    },
    "host-bundle.yml": { build: 120, manifest: 30 },
  }
  for (const [file, expected] of Object.entries(bounds)) {
    const original = readFileSync(`.github/workflows/${file}`, "utf8")
    // Hosted Windows checks the workflow out with CRLF. A job split or a
    // timeout line that requires a bare LF passes here and fails that leg.
    const asWindowsCheckout = original.replace(/\r\n/g, "\n").replace(/\n/g, "\r\n")
    for (const workflow of [original, asWindowsCheckout]) {
      const jobs = workflowJobs(workflow)
      assert.deepEqual(
        jobs.map(([name]) => name).sort(),
        Object.keys(expected).sort(),
        `${file} jobs`,
      )
      for (const [name, body] of jobs) {
        const called = body.match(/^\s+uses: \.\/\.github\/workflows\/(\S+)\s*$/m)?.[1]
        if (called) {
          assert.equal(expected[name], called, `${file} ${name}`)
          assert.ok(Object.hasOwn(bounds, called), `${called} jobs are bounded`)
          continue
        }
        assert.deepEqual(jobTimeoutMinutes(body), [expected[name]], `${file} ${name}`)
      }
    }
  }

  const localAuth = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const release = readFileSync(".github/workflows/release.yml", "utf8")
  for (const workflow of [localAuth, release]) {
    const asWindowsCheckout = workflow.replace(/\r\n/g, "\n").replace(/\n/g, "\r\n")
    const step =
      workflow === localAuth
        ? /run: bash scripts\/desktop\/install-linux-build-deps\.sh webkit2gtk-driver xvfb\r?\n\s+timeout-minutes: (\d+)\r?\n/
        : /run: bash scripts\/desktop\/install-linux-build-deps\.sh\r?\n\s+timeout-minutes: (\d+)\r?\n/
    for (const checkout of [workflow, asWindowsCheckout]) {
      const found = checkout.match(step)
      assert.ok(found, "install step timeout")
      const stepTimeout = Number(found[1])
      assert.equal(stepTimeout, 65)
      // Script budget, then the step, then the job. The step has to be able
      // to elapse; the job has to still be running when it does.
      const jobTimeout =
        workflow === localAuth
          ? bounds["local-auth.yml"]["linux-desktop"]
          : bounds["release.yml"].build
      assert.ok(scriptBudget <= stepTimeout, `${scriptBudget} <= ${stepTimeout}`)
      assert.ok(stepTimeout < jobTimeout, `${stepTimeout} < ${jobTimeout}`)
    }
  }

  const evalWorld = readFileSync(".github/actions/eval-world/action.yml", "utf8")
  assert.match(evalWorld, /Acquire::Retries "3"/)
  assert.match(evalWorld, /Acquire::https::Timeout "30"/)
  assert.match(evalWorld, /default: chromium webkit\r?\n/)
  assert.match(
    evalWorld,
    /pnpm exec playwright install --with-deps "\$\{browsers\[@\]\}"/,
  )
  assert.ok(45 < bounds["local-auth.yml"]["conversation-checks"])
  assert.ok(45 < bounds["local-auth.yml"]["live-world"])
})

test("an underscore or uppercase job with no timeout is not absorbed by the previous job", () => {
  const fixture = [
    "name: Fixture",
    "on:",
    "  push:",
    "  pull_request:",
    "jobs:",
    "  local-auth:",
    "    timeout-minutes: 130",
    "    steps:",
    "      - run: echo ok",
    "  sdk_coverage:",
    "    runs-on: ubuntu-latest",
    "    steps:",
    "      - run: echo missing",
    "  Build:",
    "    runs-on: ubuntu-latest",
    "    steps:",
    "      - run: echo also missing",
    "  _hidden:",
    "    runs-on: ubuntu-latest",
    "    steps:",
    "      - run: echo leading underscore",
    "",
  ].join("\n")
  for (const checkout of [fixture, fixture.replace(/\n/g, "\r\n")]) {
    const jobs = workflowJobs(checkout)
    assert.deepEqual(
      jobs.map(([name]) => name),
      ["local-auth", "sdk_coverage", "Build", "_hidden"],
    )
    const missing = jobs
      .filter(([, body]) => jobTimeoutMinutes(body).length !== 1)
      .map(([name]) => name)
    assert.deepEqual(missing, ["sdk_coverage", "Build", "_hidden"])
  }
})

test("the existing Windows matrix leg uniquely owns the Task Scheduler model proof", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const proof = "./scripts/desktop/check-windows-task-scheduler.ps1"
  // Same job split as the timeout check. A narrower class would swallow a
  // following `sdk_coverage` into this body and the proof would still look unique.
  const localAuth = workflowJobs(workflow).find(([name]) => name === "local-auth")?.[1]
  assert.ok(localAuth, "local-auth job")
  assert.match(localAuth, /matrix:\s+os: \[[^\]]*\bwindows-latest\b[^\]]*\]/)
  assert.equal(localAuth.split(proof).length - 1, 1)
  assert.match(
    localAuth,
    /name: Prove the Windows Task Scheduler gateway model\s+if: \$\{\{ !cancelled\(\) && runner\.os == 'Windows' \}\}\s+shell: powershell\s+run: \.\/scripts\/desktop\/check-windows-task-scheduler\.ps1 -CallerContext Administrator\r?\n/,
  )
  const invocations = readdirSync(".github/workflows")
    .filter((name) => /\.ya?ml$/.test(name))
    .map((name) => readFileSync(`.github/workflows/${name}`, "utf8"))
    .reduce(
      (count, contents) =>
        count + (contents.match(/check-windows-task-scheduler\.ps1/g)?.length ?? 0),
      0,
    )
  assert.equal(
    invocations,
    1,
    "the native proof must run once in the existing Windows matrix leg",
  )
})

test("the Windows scheduler proof binds identity and cleanup to one exact owned task", () => {
  const script = readFileSync("scripts/desktop/check-windows-task-scheduler.ps1", "utf8")
  assert.match(script, /CreateDirectoryW/)
  assert.match(script, /SECURITY_ATTRIBUTES/)
  assert.match(script, /FILE_FLAG_OPEN_REPARSE_POINT/)
  assert.doesNotMatch(script, /FILE_SHARE_DELETE/)
  assert.match(script, /DirectoryIdentity\(\$runRootHandle\)/)
  assert.match(script, /MarkDirectoryForDeletion\(\$runRootHandle\)/)
  assert.doesNotMatch(script, /Directory\]::CreateDirectory|Directory\.CreateDirectory/)
  assert.match(script, /RegisterTaskDefinition\(\$taskName, \$definition, 2 -bor 16,/)
  assert.match(script, /MultipleInstances = 2/)
  assert.equal(script.match(/\$ownedTask\.Run\(\$null\)/g)?.length, 2)
  assert.match(script, /ActionPid', 'EnginePid'/)
  assert.match(script, /PlannedActionId', 'CurrentAction'/)
  assert.match(script, /OpenProcessForObservation\(\[uint32\]\$instance\.EnginePID\)/)
  assert.match(
    script,
    /OpenProcess\(PROCESS_QUERY_LIMITED_INFORMATION \| SYNCHRONIZE, false, processId\)/,
  )
  assert.match(
    script,
    /\$caller = \[NessaWindowsProofNative\]::ReadCurrentProcessTokenFacts\(\)/,
  )
  assert.match(
    script,
    /\[ValidateSet\('StandardUser', 'Administrator'\)\]\s+\[string\] \$CallerContext = 'StandardUser'/,
  )
  assert.match(
    script,
    /if \(\$CallerContext -eq 'StandardUser' -and \$caller\.Elevated\) \{ throw /,
  )
  assert.match(
    script,
    /if \(\$CallerContext -eq 'Administrator' -and -not \$caller\.Elevated\) \{ throw /,
  )
  assert.doesNotMatch(
    script,
    /LogonType\s*=\s*(1|2|5|6)\b|TASK_LOGON_(PASSWORD|S4U|GROUP)/,
  )
  assert.doesNotMatch(script, /Xml -match/)
  assert.match(script, /Test-TaskXmlCarriesNoCredential -Xml \$observedTask\.Xml/)
  assert.match(script, /^Assert-CredentialFieldProbes\r?$/m)
  assert.doesNotMatch(script, /OpenProcessForObservation[^\r\n]*\$PID/)
  assert.doesNotMatch(script, /\$callerHandle\s*=/)
  assert.match(script, /OpenProcessToken failed for current-process pseudo-handle/)
  const tokenInformationBoundary =
    /private const int ERROR_BAD_LENGTH = 24;\s+private const int ERROR_INSUFFICIENT_BUFFER = 122;[\s\S]*?\[DllImport\("advapi32\.dll", SetLastError = true\)\]\s+private static extern bool GetTokenInformation\(\s*IntPtr token, int informationClass, IntPtr information, int length, out int returnLength\);[\s\S]*?private static byte\[\] TokenInformation\(IntPtr token, int informationClass, string fact\)\s*\{\s*int needed;\s*bool sized = GetTokenInformation\(token, informationClass, IntPtr\.Zero, 0, out needed\);\s*int error = Marshal\.GetLastWin32Error\(\);\s*if \(needed <= 0 \|\| \(!sized && error != ERROR_BAD_LENGTH && error != ERROR_INSUFFICIENT_BUFFER\)\)\s*throw new Win32Exception\(error, "GetTokenInformation size query failed for " \+ fact\);\s*var bytes = new byte\[needed\];\s*var pinned = GCHandle\.Alloc\(bytes, GCHandleType\.Pinned\);\s*try\s*\{\s*if \(!GetTokenInformation\(token, informationClass, pinned\.AddrOfPinnedObject\(\), bytes\.Length, out needed\)\)\s*throw new Win32Exception\(Marshal\.GetLastWin32Error\(\), "GetTokenInformation fill failed for " \+ fact\);\s*return bytes;\s*\}\s*finally \{ pinned\.Free\(\); \}\s*\}/g
  assert.equal(
    script.match(tokenInformationBoundary)?.length,
    1,
    "one native token-information boundary must own sizing, allocation, fill, and release",
  )
  assert.match(script, /ReadTokenFacts\(\$engineProcess\)/)
  assert.match(script, /ProcessHasExited\(\$engineProcess\)/)
  assert.match(script, /ActionCreationTime', 'PidBoundCreationTime'/)
  assert.doesNotMatch(script, /ReadTokenFacts\(\[uint32\]/)
  assert.match(script, /Get-NativeException/)
  assert.match(script, /MethodInvocationException/)
  assert.match(script, /Assert-HResultClassification/)
  assert.match(script, /AceSids = \[string\]::Join/)
  assert.match(script, /ObjectAceCount/)
  assert.match(script, /confirmed-created-contradictory/)
  assert.match(script, /observed-matching-after-\$Acknowledgement-reply/)
  assert.match(script, /Assert-LifecycleStateProbes/)
  assert.match(script, /New-RunAttemptObservation/)
  assert.match(script, /function Invoke-RunAttemptObservation/)
  assert.match(script, /Assert-RunObservationAccepted/)
  assert.match(script, /Test-StabilizedRunSnapshot/)
  assert.equal(
    script.match(/Test-StabilizedRunSnapshot -Accepted/g)?.length,
    1,
    "the single observation owner must enforce the complete stabilized process vector",
  )
  assert.equal(
    script.match(/Test-CompleteAgreement -Evidence/g)?.length,
    1,
    "the single observation owner must enforce the broader accepted vector",
  )
  assert.match(
    script,
    /Invoke-RunAttemptObservation -Observation \$firstRunObservation -Instances \$instances/,
  )
  assert.match(
    script,
    /Invoke-RunAttemptObservation -Observation \$firstRunObservation -Instances \$firstInstances[^\r\n]+-Snapshot \$firstSnapshot -CompleteAcceptance -Final/,
  )
  assert.match(
    script,
    /Invoke-RunAttemptObservation -Observation \$secondRunObservation -Instances \$instances/,
  )
  assert.match(
    script,
    /Invoke-RunAttemptObservation -Observation \$secondRunObservation -Instances \$secondInstances[^\r\n]+-Snapshot \$secondSnapshot -CompleteAcceptance -Final/,
  )
  assert.match(script, /first run 2 to 1/)
  assert.match(script, /second run contradiction to match/)
  assert.match(script, /matching poll followed by a contradictory final snapshot/)
  assert.match(
    script,
    /matching final observation omitted its complete process vector without rejection/,
  )
  assert.match(
    script,
    /complete observation owner accepted mutation of \$\(\$entry\.Key\)/,
  )
  assert.match(script, /retained action process exited before proof completion/)
  assert.match(script, /Invoke-StopSettlement/)
  assert.match(script, /\$runEffectsSettled = \$stopSettlement\.Settled/)
  assert.match(script, /function Invoke-DependencyOrderedCleanup/)
  assert.match(script, /\$taskSettledBeforeDelete = Test-CreateEffectSettled/)
  assert.match(script, /\$folderSettledBeforeDelete = Test-CreateEffectSettled/)
  assert.match(script, /preserved task create effect/)
  assert.match(script, /uncertain folder create effect/)
  assert.match(script, /lost stop reply with confirmed settlement/)
  assert.match(script, /Invoke-DeleteSettlement/)
  assert.match(script, /DeleteOutcome = \$deleteOutcome/)
  assert.match(script, /ObservationDiagnostic = \$observationDiagnostic/)
  assert.match(script, /\$ownedTask\.Stop\(0\)/)
  assert.match(script, /exact owned task instance collection to become empty/)
  assert.doesNotMatch(script, /Stop-Process|\.Kill\(|TerminateProcess/)
  assert.match(script, /primary failure:/)
  assert.match(script, /cleanup failure:/)
})

test("the disposable user manager proves the same session bus and cleans its exact runtime", () => {
  const script = readFileSync("scripts/desktop/check-systemd-user-service.sh", "utf8")
  assert.match(script, /systemctl --user show-environment/)
  assert.match(script, /systemd-run --user --pipe --wait --collect --quiet/)
  assert.match(script, /--unit="\$transient_unit"/)
  assert.match(script, /-p Delegate=yes -p Type=exec -d/)
  assert.match(script, /export XDG_RUNTIME_DIR="\$RUN_DIR"/)
  assert.match(script, /export XDG_CONFIG_HOME="\$RUN_DIR\/config"/)
  assert.match(script, /export XDG_DATA_HOME="\$RUN_DIR\/data"/)
  assert.match(script, /export XDG_STATE_HOME="\$RUN_DIR\/state"/)
  assert.match(script, /export XDG_CACHE_HOME="\$RUN_DIR\/cache"/)
  assert.match(
    script,
    /export SYSTEMD_ENVIRONMENT_GENERATOR_PATH="\$RUN_DIR\/empty-environment-generators"/,
  )
  assert.match(script, /export SYSTEMD_GENERATOR_PATH="\$RUN_DIR\/empty-generators"/)
  assert.match(script, /export SYSTEMD_UNIT_PATH="\$RUN_DIR\/systemd\/user:/)
  assert.match(script, /systemd --user --unit=basic\.target/)
  assert.match(script, /unset DBUS_SESSION_BUS_ADDRESS/)
  assert.match(script, /systemctl --user start dbus\.socket/)
  assert.match(
    script,
    /export DBUS_SESSION_BUS_ADDRESS="unix:path=\$XDG_RUNTIME_DIR\/bus"/,
  )
  assert.doesNotMatch(script, /dbus-run-session/)
  assert.match(script, /disposable systemd user manager ready at/)
  assert.match(script, /disposable systemd gateway lifecycle completed/)
  assert.match(script, /SYSTEMD_LOG_LEVEL=debug SYSTEMD_LOG_TARGET=console/)
  assert.match(script, /kill -0 "\$manager_pid"/)
  assert.match(script, /manager exited before readiness with status \$manager_status/)
  assert.match(script, /-S "\$XDG_RUNTIME_DIR\/systemd\/private"/)
  assert.match(script, /busctl --address="\$DBUS_SESSION_BUS_ADDRESS"/)
  assert.match(script, /status org\.freedesktop\.systemd1/)
  assert.match(script, /2>"\$bus_error"/)
  assert.doesNotMatch(script, /busctl --user/)
  assert.doesNotMatch(script, /loginctl|enable-linger/)
  assert.match(
    script,
    /inaccessible_directory="\$runtime_directory\/systemd\/inaccessible\/dir"/,
  )
  assert.match(script, /chmod 700 "\$inaccessible_directory"/)
  assert.doesNotMatch(script, /chmod -R|find .* -delete/)
  assert.match(script, /primary_status=\$\?/)
  assert.match(script, /if \[ "\$primary_status" -eq 0 \]/)
  assert.equal(script.match(/print_manager_diagnostics/g)?.length, 5)
})

test("linger acceptance uses a throwaway user and does not enable linger for the runner", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const script = readFileSync("scripts/desktop/check-linux-linger.sh", "utf8")
  assert.match(workflow, /bash scripts\/desktop\/check-linux-linger\.sh/)
  assert.match(script, /useradd -m lt/)
  assert.match(script, /loginctl disable-linger lt/)
  assert.match(script, /-p User=lt/)
  assert.match(script, /NESSA_LINGER_ACCEPTANCE=1/)
  assert.match(script, /linger_live/)
  assert.match(script, /refusing to enable linger for the account running this script/)
  assert.doesNotMatch(script, /loginctl enable-linger/)
  assert.match(script, /loginctl show-user lt -p State --value/)
  assert.match(script, /systemctl is-active "user@\$\{lt_uid\}\.service"/)
  assert.match(script, /pgrep -u lt -f 'sleep infinity'/)
  assert.match(script, /loginctl terminate-user lt/)
  assert.doesNotMatch(script, /systemctl --user -M/)
})

test("the frontend job owns top-level script and verification-script tests, and their just dependency", () => {
  const root = JSON.parse(readFileSync("package.json", "utf8"))
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const gatewayStart = workflow.indexOf("  gateway-contract:")
  const frontendStart = workflow.indexOf("  frontend:")
  const localAuthStart = workflow.indexOf("  local-auth:")
  for (const boundary of [gatewayStart, frontendStart, localAuthStart])
    assert.notEqual(boundary, -1, "expected CI job boundary is missing")
  const gateway = workflow.slice(gatewayStart, frontendStart)
  const frontend = workflow.slice(frontendStart, localAuthStart)

  assert.equal(
    root.scripts["scripts:test"],
    "node --test scripts/*.test.mjs scripts/workspaces/*.test.mjs scripts/subagent-contracts/*.test.mjs scripts/process-cleanup/*.test.mjs scripts/visual-review/*.test.mjs",
  )
  assert.equal(
    root.scripts["frontend:static"],
    "node scripts/run-each.mjs format:check lint lint:rules scripts:test architecture protocol:check client:docs:check client:typecheck modal-client:typecheck typecheck",
  )
  assert.equal(
    root.scripts["scripts:cloud:test"],
    "node --test scripts/cloud/startup.test.mjs",
  )
  assert.doesNotMatch(root.scripts["frontend:check"], /scripts:cloud:test/)
  assert.doesNotMatch(root.scripts.check, /scripts:cloud:test/)
  assert.equal(workflow.match(/run: pnpm scripts:cloud:test/g)?.length, 1)
  assert.match(
    frontend,
    /if: \$\{\{ !cancelled\(\) \}\}\r?\n\s+run: pnpm scripts:cloud:test/,
  )
  assert.doesNotMatch(workflow, /run: node --test scripts\/\*\.test\.mjs/)
  assert.doesNotMatch(gateway, /node --test scripts\/\*\.test\.mjs/)
  assert.doesNotMatch(gateway, /install-action@just/)
  assert.equal(workflow.match(/install-action@just/g)?.length, 1)
  assert.match(
    frontend,
    /install-action@just[\s\S]*run: pnpm frontend:static/,
    "the suite's just prerequisite must be installed before its owning aggregate",
  )
})

test("nothing in a release is built or published before the key pairing gate", () => {
  // The one release failure with no remedy: ship a build whose trusted public
  // key is not the other half of the signing key, and every update it will ever
  // see is rejected forever. The gate that settles it must stay ahead of the
  // builds, and must stay in its demanding mode — its default when no key is
  // reachable is a *skip*, which in a release would read as a pass.
  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  assert.match(
    workflow,
    /^\s*- run: cargo test -p nessa-app --test updater_key_pairing --no-default-features\s*$/m,
  )
  assert.match(workflow, /NESSA_REQUIRE_UPDATER_KEY_PAIRING: "1"/)
  assert.match(workflow, /needs: \[version, updater-key\]/)
  assert.match(workflow, /needs: \[version, build, host-bundle\]/)
  assert.match(
    workflow,
    /host-bundle:\r?\n\s+name: Host bundle\r?\n\s+needs: \[version, updater-key\]\r?\n/,
  )
})

test("a release builds every release target and only the bundles it publishes", () => {
  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  // One matrix row per target the manifest requires: a target built nowhere is
  // a manifest that can never be written, and a row for a target the manifest
  // does not know is a build whose output is thrown away. Separate runners,
  // because neither prepare script cross-compiles and there is no universal
  // build.
  const rows = [
    ...workflow.matchAll(
      /target: (\S+)\s+updater-target: \S+(?:\s+bundles: ([^\s#]+))?/g,
    ),
  ]
  assert.deepEqual(
    rows.map(([, target]) => target),
    RELEASE_TARGETS,
  )
  // The shipped config says "all" and stays that way for local macOS builds; a
  // release row narrows it to what an update installs and a person downloads.
  // A Linux row names none: the build command makes exactly the release's
  // bundles there and refuses to be told otherwise.
  const config = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8"))
  assert.equal(config.bundle.targets, "all")
  for (const [, target, bundles] of rows)
    assert.equal(
      bundles,
      target.endsWith("-linux-gnu") ? undefined : releaseBundles(target),
      `${target} builds bundles its release does not publish`,
    )
})

test("a release is staged as a draft, never published by the workflow", () => {
  // `releases/latest/download/latest.json` resolves only to a published,
  // non-prerelease release, so a draft offers nothing to anyone until a person
  // publishes it. Publishing is the deliberate act that offers the update, and
  // it stays a person's.
  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  assert.match(workflow, /gh release create "\$TAG" --draft/)
  assert.doesNotMatch(workflow, /--draft=false|gh release edit .*--draft/)
})

/**
 * The notes say where to look, rather than asserting a fact about signing.
 *
 * They used to state flatly that the artifacts were not notarized, which was
 * true when nothing had ever been built and false the moment the secrets were
 * set — and nothing would have corrected it. What is actually true of every
 * build is that the build says which of the two it did.
 */
test("the draft's notes point at the build's own account of what it signed with", () => {
  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  assert.match(workflow, /Choose what this build signs with/)
  assert.doesNotMatch(
    workflow,
    /\*\*These artifacts are not notarized\.\*\*/,
    "the notes state something about signing that no build checked",
  )
})

test("a release builds the commit its tag names, not a branch of the same name", () => {
  // `actions/checkout` takes an unqualified ref and looks for a branch before a
  // tag, so a branch called `v0.1.0` would be what got built. Comparing declared
  // versions cannot catch it: both commits can say the same version. The tag is
  // resolved to a commit once, and every job builds that commit.
  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  assert.match(workflow, /git\/ref\/tags\//)
  assert.doesNotMatch(
    workflow,
    /ref: \$\{\{ (needs\.version\.outputs\.tag|steps\.resolve\.outputs\.tag) \}\}/,
    "a job is still checking out a name rather than the resolved commit",
  )
  for (const match of workflow.matchAll(/ref: \$\{\{ ([^}]+) \}\}/g))
    assert.match(match[1], /\.sha\b/, `checkout of ${match[1].trim()} is not a commit`)
})

test("publication names the tagged or checked commit and states the channel", () => {
  // `gh release create` creates a missing tag from the default branch, which
  // would publish code nobody tagged; `--verify-tag` refuses instead. And
  // GitHub keeps pre-release apart from the tag's spelling, so an rc published
  // without the flag is an ordinary release — the one the updater serves.
  const workflow = readFileSync(".github/workflows/release.yml", "utf8")
  assert.match(workflow, /gh release create "\$TAG" --draft "\$\{where\[@\]\}"/)
  assert.match(workflow, /where=\(--verify-tag\)/)
  // Without a tag only an explicit commit is built, and the draft targets it,
  // so publishing makes the tag on that commit and never on the default branch.
  assert.match(workflow, /where=\(--target "\$SHA"\)/)
  assert.match(workflow, /grep -Eq '\^\[0-9a-f\]\{40\}\$'/)
  // gh prints a 404's body on stdout, so the tag lookup is judged by its exit
  // status. Run 47169018827 read that body as a tag and refused to build.
  assert.match(
    workflow,
    /if object="\$\(gh api "repos\/\$\{GITHUB_REPOSITORY\}\/git\/ref\/tags\/\$\{TAG\}"/,
  )
  assert.doesNotMatch(
    workflow,
    /git\/ref\/tags\/\$\{TAG\}" \\\n\s+--jq '[^']*' 2>\/dev\/null \|\| true/,
  )
  assert.match(workflow, /\$\{PRERELEASE:\+--prerelease\}/)
  // A draft from a run before the channel was set is corrected rather than left.
  assert.match(workflow, /gh release edit "\$TAG" --prerelease=/)
})

test("the eval checks job uses the shared eval-world setup and runs each check once", () => {
  const workflow = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const jobs = Object.fromEntries(workflowJobs(workflow))
  const checks = jobs["conversation-checks"]
  assert.ok(checks, "conversation-checks job exists")
  assert.equal(
    jobs["conversation-stress"],
    undefined,
    "legacy conversation-stress job is gone",
  )
  const evalWorld = readFileSync(".github/actions/eval-world/action.yml", "utf8")
  const gatewayBuild = (indent) =>
    new RegExp(
      [
        'ghostty="\\$\\(scripts\\/terminal\\/ghostty\\.sh\\)"',
        'eval "\\$ghostty"',
        "cargo build -p nessa-terminal-helper --features engine",
        "scripts\\/terminal\\/assert-server-omits-ghostty\\.sh",
        "cargo build -p nessa-server --features nessa-server\\/terminals -p nessa-mcp",
      ].join(`\\r?\\n${indent}`),
    )
  assert.match(evalWorld, gatewayBuild(" {8}"))
  assert.match(
    checks,
    /- id: gateway-build\r?\n\s+uses: \.\/\.github\/actions\/eval-world\r?\n/,
  )
  const browsers = /pnpm exec playwright install --with-deps/
  assert.match(evalWorld, browsers)
  assert.doesNotMatch(checks, browsers)
  assert.match(checks, /needs: changes\r?\n/)
  for (const job of [checks, jobs.evals])
    assert.match(
      job,
      /- id: fixture-builds\r?\n\s+uses: \.\/\.github\/actions\/eval-fixtures\r?\n/,
    )
  assert.match(
    readFileSync(".github/actions/eval-fixtures/action.yml", "utf8"),
    /cargo build -p nessa-client-core --example read_only_sync/,
  )
  assert.doesNotMatch(checks, /pnpm test:e2e:stress -- /)
  for (const check of ["--only GHACCT-001", "pnpm test:e2e:chaos"])
    assert.equal(workflow.split(check).length - 1, 1, check)
  assert.doesNotMatch(checks, /--devices\b/)
  assert.ok(checks.includes("pnpm test:e2e:chaos"))
  assert.match(
    evalWorld,
    /shared-key: conversation-stress\r?\n\s+save-if: \$\{\{ github\.ref == 'refs\/heads\/main' && inputs\.save-cache != 'false' \}\}/,
  )
})

test("desktop release and Linux native smoke jobs build and cache Ghostty before runtime assembly", () => {
  const release = readFileSync(".github/workflows/release.yml", "utf8")
  const releaseBuild = Object.fromEntries(workflowJobs(release)).build
  assert.ok(releaseBuild, "release build job exists")
  const releasePin = releaseBuild.indexOf(
    'echo "rev=$(scripts/terminal/ghostty.sh --pin)" >> "$GITHUB_OUTPUT"',
  )
  const releaseCache = releaseBuild.indexOf(
    "key: ghostty-${{ matrix.target }}-${{ steps.ghostty-pin.outputs.rev }}-${{ hashFiles('scripts/terminal/ghostty.sh') }}",
  )
  const releaseExport = releaseBuild.indexOf(
    'echo "PTY_RUNTIME_GHOSTTY_SOURCE=$PTY_RUNTIME_GHOSTTY_SOURCE" >> "$GITHUB_ENV"',
  )
  const releaseAppBuild = releaseBuild.indexOf("pnpm app:build")
  assert.ok(
    releasePin >= 0 &&
      releaseCache > releasePin &&
      releaseExport > releaseCache &&
      releaseAppBuild > releaseExport,
    "release build job must pin, cache per target, and export Ghostty before pnpm app:build",
  )
  assert.match(releaseBuild, /path: \.vendor\/pty-runtime/)

  const integration = readFileSync(".github/workflows/local-auth.yml", "utf8")
  const linuxDesktop = Object.fromEntries(workflowJobs(integration))["linux-desktop"]
  assert.ok(linuxDesktop, "linux-desktop job exists")
  const smokePin = linuxDesktop.indexOf(
    'echo "rev=$(scripts/terminal/ghostty.sh --pin)" >> "$GITHUB_OUTPUT"',
  )
  const smokeCache = linuxDesktop.indexOf("path: .vendor/pty-runtime")
  const smokeExport = linuxDesktop.indexOf(
    'echo "PTY_RUNTIME_GHOSTTY_SOURCE=$PTY_RUNTIME_GHOSTTY_SOURCE" >> "$GITHUB_ENV"',
  )
  const smokePrepare = linuxDesktop.indexOf("node scripts/desktop/prepare.mjs")
  assert.ok(
    smokePin >= 0 &&
      smokeCache > smokePin &&
      smokeExport > smokeCache &&
      smokePrepare > smokeExport,
    "linux-desktop job must pin, cache, and export Ghostty before prepare.mjs",
  )
})
