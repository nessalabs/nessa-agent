import assert from "node:assert/strict"
import test from "node:test"
import { workflowSecurityViolations } from "./workflow-security.mjs"

test("accepts SHA-pinned external actions, local actions, and step-scoped secrets", () => {
  const workflow = [
    "name: Release",
    "on: push",
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      PUBLIC_FLAG: '1'",
    "    steps:",
    "      - uses: actions/checkout@11d5960a326750d5838078e36cf38b85af677262 # v4",
    "      - uses: ./.github/actions/pnpm-install",
    "      - name: Sign",
    "        env:",
    "          TAURI_SIGNING_PRIVATE_KEY: ${{ secrets.TAURI_SIGNING_PRIVATE_KEY }}",
    "        run: echo sign",
  ].join("\n")

  assert.deepEqual(
    workflowSecurityViolations(".github/workflows/release.yml", workflow),
    [],
  )
})

test("rejects unpinned external actions in workflows and composite actions", () => {
  const workflow = [
    "jobs:",
    "  check:",
    "    steps:",
    "      - uses: actions/checkout@v4",
    "      - uses: dtolnay/rust-toolchain@stable",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/ci.yml", workflow)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /actions\/checkout@v4/)
  assert.match(violations[1], /dtolnay\/rust-toolchain@stable/)

  const action = [
    "runs:",
    "  using: composite",
    "  steps:",
    "    - uses: actions/cache/restore@v4",
  ].join("\n")
  const actionViolations = workflowSecurityViolations(
    ".github/actions/pnpm-install/action.yml",
    action,
  )
  assert.equal(actionViolations.length, 1)
  assert.match(actionViolations[0], /actions\/cache\/restore@v4/)
})

test("rejects workflow-level and job-level env blocks that reference secrets", () => {
  const workflow = [
    "env:",
    "  TOP_SECRET: ${{ secrets.TOP_SECRET }}",
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      JOB_SECRET: ${{ secrets.JOB_SECRET }}",
    "    steps:",
    "      - name: Safe step",
    "        env:",
    "          STEP_SECRET: ${{ secrets.STEP_SECRET }}",
    "        run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /workflow-level env/)
  assert.match(violations[1], /job-level env/)
})

test("rejects conditional, function-wrapped, and bracket-indexed secrets in job-level env", () => {
  const workflow = [
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      COND: ${{ github.ref == 'refs/heads/main' && secrets.SIGNING_KEY || '' }}",
    "      FMT: ${{ format('{0}', secrets.TOKEN) }}",
    "      IDX: ${{ secrets['KEY'] }}",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 3)
  assert.match(violations[0], /job-level env/)
  assert.match(violations[1], /job-level env/)
  assert.match(violations[2], /job-level env/)
})

test("rejects multiline folded and literal YAML secret expressions in env blocks", () => {
  const workflow = [
    "env:",
    "  TOP_FOLDED: >-",
    "    ${{",
    "      secrets.TOP_KEY",
    "    }}",
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      JOB_FOLDED: >-",
    "        ${{",
    "          github.ref == 'refs/heads/main' &&",
    "          secrets.SIGNING_KEY || ''",
    "        }}",
    "      JOB_PLAIN:",
    "        ${{",
    "          secrets.SECOND_KEY",
    "        }}",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 3)
  assert.match(violations[0], /workflow-level env/)
  assert.match(violations[1], /job-level env/)
  assert.match(violations[2], /job-level env/)
})

test("rejects flow-style env mappings with secrets at workflow and job scope", () => {
  const workflow = [
    "env: { TOP_TOKEN: '${{ secrets.TOP_TOKEN }}' }",
    "jobs:",
    "  inline:",
    "    runs-on: ubuntu-latest",
    "    env: { JOB_TOKEN: '${{ secrets.JOB_TOKEN }}' }",
    "    steps:",
    "      - run: echo ok",
    "  multiline_flow:",
    "    runs-on: ubuntu-latest",
    "    env: {",
    "      MULTI_TOKEN: '${{ secrets.MULTI_TOKEN }}'",
    "    }",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 3)
  assert.match(violations[0], /workflow-level env/)
  assert.match(violations[1], /job-level env/)
  assert.match(violations[2], /job-level env/)
})

test("detects job-level env secrets regardless of indentation width", () => {
  const workflow = [
    "jobs:",
    "    four_space_flow:",
    "        runs-on: ubuntu-latest",
    "        env: { TOKEN: '${{ secrets.TOKEN }}' }",
    "        steps:",
    "            - run: echo ok",
    "    four_space_block:",
    "        runs-on: ubuntu-latest",
    "        env:",
    "            TOKEN: ${{ secrets.TOKEN }}",
    "        steps:",
    "            - env:",
    "                STEP_TOKEN: ${{ secrets.STEP_TOKEN }}",
    "              run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /job-level env/)
  assert.match(violations[1], /job-level env/)
})

test("rejects whole-context secrets references such as toJSON(secrets) and ignores string literals", () => {
  const workflow = [
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      ALL_SECRETS: ${{ toJSON(secrets) }}",
    "      SAFE_LABEL: ${{ 'secrets' }}",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 1)
  assert.match(violations[0], /job-level env/)
})

test("ignores quoted }} delimiters when scanning expression blocks for secrets", () => {
  const workflow = [
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      QUOTED_BRACES: ${{ format('prefix}}{0}', secrets.TOKEN) }}",
    "      ESCAPED_QUOTE: ${{ format('it''s }}{0}', secrets.OTHER) }}",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /job-level env/)
  assert.match(violations[1], /job-level env/)
})

test("rejects YAML aliases in workflow-level and job-level env blocks", () => {
  const workflow = [
    "jobs:",
    "  producer:",
    "    runs-on: ubuntu-latest",
    "    steps:",
    "      - env: &credentials",
    "          TOKEN: ${{ secrets.TOKEN }}",
    "        run: echo ok",
    "  direct_alias:",
    "    runs-on: ubuntu-latest",
    "    env: *credentials",
    "    steps:",
    "      - run: echo ok",
    "  merge_alias:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      <<: *credentials",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /YAML aliases/)
  assert.match(violations[1], /YAML aliases/)
})

test("matches the secrets context case-insensitively", () => {
  const workflow = [
    "jobs:",
    "  build:",
    "    runs-on: ubuntu-latest",
    "    env:",
    "      UPPER: ${{ SECRETS.TOKEN }}",
    "      MIXED: ${{ Secrets.OTHER }}",
    "    steps:",
    "      - run: echo ok",
  ].join("\n")

  const violations = workflowSecurityViolations(".github/workflows/release.yml", workflow)
  assert.equal(violations.length, 2)
  assert.match(violations[0], /job-level env/)
  assert.match(violations[1], /job-level env/)
})
