import assert from "node:assert/strict"
import { readFileSync } from "node:fs"
import { dirname, join } from "node:path"
import test from "node:test"
import { fileURLToPath } from "node:url"
import {
  DESKTOP_PACKAGING_MANIFEST,
  EXEMPT_BINARIES,
  PACKAGING_MANIFESTS,
  binaryPackagingFailures,
  desktopRuntimeBinaries,
  isReferencedInManifests,
  stripManifestComments,
  workspaceCrateBinaries,
} from "./binary-packaging.mjs"

const root = join(dirname(fileURLToPath(import.meta.url)), "..", "..")

const lineComment = (body) => `${"/".repeat(2)} ${body}`
const blockComment = (body) => `${"/"}* ${body} *${"/"}`

const samplePackages = () => [
  {
    name: "nessa-server",
    manifest: "crates/nessa-server/Cargo.toml",
    targets: [
      { name: "nessa-server", kind: ["lib"] },
      { name: "nessa", kind: ["bin"] },
    ],
  },
  {
    name: "nessa-terminal-helper",
    manifest: "crates/nessa-terminal-helper/Cargo.toml",
    targets: [{ name: "nessa-terminal-helper", kind: ["bin"] }],
  },
  {
    name: "nessa-sandbox-runner",
    manifest: "crates/nessa-sandbox-runner/Cargo.toml",
    targets: [{ name: "nessa-sandbox-runner", kind: ["bin"] }],
  },
  {
    name: "nessa-gateway-desk",
    manifest: "crates/nessa-gateway-desk/Cargo.toml",
    targets: [
      { name: "nessa-gateway-desk", kind: ["lib"] },
      { name: "terminal-helper-stub", kind: ["bin"] },
    ],
  },
  {
    name: "nessa-app",
    manifest: "src-tauri/Cargo.toml",
    targets: [{ name: "nessa-app", kind: ["bin"] }],
  },
]

const sampleManifests = () =>
  new Map([
    [
      DESKTOP_PACKAGING_MANIFEST,
      [
        'const buildArgs = ["-p", "nessa-server", "-p", "nessa-terminal-helper"]',
        "const produced = [executables.gateway, executables.terminalHelper]",
      ].join("\n"),
    ],
    [
      "deploy/sandbox-image/Dockerfile",
      "COPY --from=build /src/target/release/nessa-sandbox-runner /usr/local/bin/nessa-sandbox-runner\n",
    ],
  ])

const sampleExempt = () => ({
  "terminal-helper-stub": "Test stub binary for terminal helper integration tests.",
})

test("workspaceCrateBinaries extracts only bin targets under crates/ sorted by name", () => {
  const bins = workspaceCrateBinaries(samplePackages())
  assert.deepEqual(bins, [
    {
      name: "nessa",
      packageName: "nessa-server",
      manifest: "crates/nessa-server/Cargo.toml",
    },
    {
      name: "nessa-sandbox-runner",
      packageName: "nessa-sandbox-runner",
      manifest: "crates/nessa-sandbox-runner/Cargo.toml",
    },
    {
      name: "nessa-terminal-helper",
      packageName: "nessa-terminal-helper",
      manifest: "crates/nessa-terminal-helper/Cargo.toml",
    },
    {
      name: "terminal-helper-stub",
      packageName: "nessa-gateway-desk",
      manifest: "crates/nessa-gateway-desk/Cargo.toml",
    },
  ])
})

test("desktopRuntimeBinaries reads executables directly from runtime-layout.mjs", () => {
  const bins = desktopRuntimeBinaries()
  assert.equal(bins.get("nessa"), "gateway")
  assert.equal(bins.get("nessa-mcp"), "mcp")
  assert.equal(bins.get("nessa-terminal-helper"), "terminalHelper")
  assert.equal(PACKAGING_MANIFESTS.includes("scripts/desktop/runtime-layout.mjs"), false)
})

test("isReferencedInManifests matches exact tokens, strips comments, and preserves string literals", () => {
  const manifests = new Map([
    [
      DESKTOP_PACKAGING_MANIFEST,
      [
        'const BINS = { tool: "nessa-mcp", url: "https:" + "/" + "/nessa-live" }',
        lineComment("nessa-line-comment"),
        blockComment("nessa-block-comment"),
      ].join("\n"),
    ],
    [
      "deploy/sandbox-image/Dockerfile",
      [
        "# COPY --from=build /src/target/release/nessa-docker-comment /usr/local/bin/nessa-docker-comment",
        "RUN echo ok # nessa-inline-comment",
        "COPY --from=build /src/target/release/nessa-sandbox-runner /usr/local/bin/nessa-sandbox-runner",
      ].join("\n"),
    ],
  ])
  assert.equal(isReferencedInManifests("nessa-mcp", manifests), true)
  assert.equal(isReferencedInManifests("nessa-sandbox-runner", manifests), true)
  assert.equal(isReferencedInManifests("nessa", manifests), false)
  assert.equal(isReferencedInManifests("mcp", manifests), false)
  assert.equal(isReferencedInManifests("nessa-line-comment", manifests), false)
  assert.equal(isReferencedInManifests("nessa-block-comment", manifests), false)
  assert.equal(isReferencedInManifests("nessa-docker-comment", manifests), false)
  assert.equal(isReferencedInManifests("nessa-inline-comment", manifests), false)

  const strippedUrl = stripManifestComments(
    DESKTOP_PACKAGING_MANIFEST,
    `const url = "https:${"/".repeat(2)}example.test/nessa-mcp"`,
  )
  assert.match(strippedUrl, /nessa-mcp/)
})

test("[PKG-001] binaries covered by desktop packaging, manifests, or explicit exemptions pass", () => {
  assert.deepEqual(
    binaryPackagingFailures(samplePackages(), sampleManifests(), sampleExempt()),
    [],
  )
})

test("[PKG-001] a commented-out binary name in JS or Dockerfile manifests fails the check", () => {
  const packages = [
    ...samplePackages(),
    {
      name: "nessa-commented-js",
      manifest: "crates/nessa-commented-js/Cargo.toml",
      targets: [{ name: "nessa-commented-js", kind: ["bin"] }],
    },
    {
      name: "nessa-commented-block",
      manifest: "crates/nessa-commented-block/Cargo.toml",
      targets: [{ name: "nessa-commented-block", kind: ["bin"] }],
    },
    {
      name: "nessa-commented-docker",
      manifest: "crates/nessa-commented-docker/Cargo.toml",
      targets: [{ name: "nessa-commented-docker", kind: ["bin"] }],
    },
  ]
  const manifests = sampleManifests()
  manifests.set(
    DESKTOP_PACKAGING_MANIFEST,
    [
      manifests.get(DESKTOP_PACKAGING_MANIFEST),
      lineComment("nessa-commented-js"),
      blockComment("nessa-commented-block"),
    ].join("\n"),
  )
  manifests.set(
    "deploy/sandbox-image/Dockerfile",
    ["# nessa-commented-docker", manifests.get("deploy/sandbox-image/Dockerfile")].join(
      "\n",
    ),
  )

  const failures = binaryPackagingFailures(packages, manifests, sampleExempt())
  assert.equal(failures.length, 3)
  assert.match(failures[0], /nessa-commented-block/)
  assert.match(failures[1], /nessa-commented-docker/)
  assert.match(failures[2], /nessa-commented-js/)
})

test("[PKG-001] desktop binaries in runtimeExecutables must be built and staged in desktop packaging", () => {
  const dockerfileOnly = new Map([
    [
      DESKTOP_PACKAGING_MANIFEST,
      'const buildArgs = ["-p", "nessa-server"]\nconst produced = [executables.gateway]\n',
    ],
    [
      "docs/guides/headless-gateway/Dockerfile",
      "COPY --from=build /src/target/release/nessa-terminal-helper /usr/local/bin/nessa-terminal-helper\n",
    ],
    [
      "deploy/sandbox-image/Dockerfile",
      "COPY --from=build /src/target/release/nessa-sandbox-runner /usr/local/bin/nessa-sandbox-runner\n",
    ],
  ])
  const missingDesktop = binaryPackagingFailures(
    samplePackages(),
    dockerfileOnly,
    sampleExempt(),
  )
  assert.equal(missingDesktop.length, 1)
  assert.match(missingDesktop[0], /^crates\/nessa-terminal-helper\/Cargo\.toml:/)
  assert.match(missingDesktop[0], /desktop binary "nessa-terminal-helper"/)
  assert.match(missingDesktop[0], /runtimeExecutables\.terminalHelper/)

  const commentedDesktop = new Map([
    [
      DESKTOP_PACKAGING_MANIFEST,
      [
        'const buildArgs = ["-p", "nessa-server", "-p", "nessa-terminal-helper"]',
        "const produced = [executables.gateway]",
        lineComment("executables.terminalHelper"),
      ].join("\n"),
    ],
    [
      "deploy/sandbox-image/Dockerfile",
      "COPY --from=build /src/target/release/nessa-sandbox-runner /usr/local/bin/nessa-sandbox-runner\n",
    ],
  ])
  const commentedFailure = binaryPackagingFailures(
    samplePackages(),
    commentedDesktop,
    sampleExempt(),
  )
  assert.equal(commentedFailure.length, 1)
  assert.match(commentedFailure[0], /desktop binary "nessa-terminal-helper"/)
})

test("[PKG-001] an unreferenced, non-exempt binary fails naming its manifest and crate", () => {
  const packages = [
    ...samplePackages(),
    {
      name: "nessa-new-daemon",
      manifest: "crates/nessa-new-daemon/Cargo.toml",
      targets: [{ name: "nessa-new-daemon", kind: ["bin"] }],
    },
  ]
  const failures = binaryPackagingFailures(packages, sampleManifests(), sampleExempt())
  assert.equal(failures.length, 1)
  assert.match(failures[0], /^crates\/nessa-new-daemon\/Cargo\.toml:/)
  assert.match(failures[0], /nessa-new-daemon/)
  assert.match(failures[0], /EXEMPT_BINARIES/)
})

test("[PKG-001] inherited Object.prototype keys do not spoof EXEMPT_BINARIES", () => {
  const packages = [
    ...samplePackages(),
    {
      name: "nessa-proto",
      manifest: "crates/nessa-proto/Cargo.toml",
      targets: [{ name: "toString", kind: ["bin"] }],
    },
  ]
  const failures = binaryPackagingFailures(packages, sampleManifests(), sampleExempt())
  assert.equal(failures.length, 1)
  assert.match(failures[0], /"toString"/)
})

test("[PKG-002] stale exemptions for removed or already-packaged binaries fail", () => {
  const staleRemoved = binaryPackagingFailures(samplePackages(), sampleManifests(), {
    ...sampleExempt(),
    "nessa-deleted-bin": "No longer exists.",
  })
  assert.equal(staleRemoved.length, 1)
  assert.match(staleRemoved[0], /"nessa-deleted-bin".*not a binary target under crates\//)

  const staleDesktop = binaryPackagingFailures(samplePackages(), sampleManifests(), {
    ...sampleExempt(),
    nessa: "Already packaged.",
  })
  assert.equal(staleDesktop.length, 1)
  assert.match(
    staleDesktop[0],
    /"nessa".*already declared in scripts\/desktop\/runtime-layout\.mjs/,
  )

  const staleManifest = binaryPackagingFailures(samplePackages(), sampleManifests(), {
    ...sampleExempt(),
    "nessa-sandbox-runner": "Already packaged.",
  })
  assert.equal(staleManifest.length, 1)
  assert.match(
    staleManifest[0],
    /"nessa-sandbox-runner".*already referenced in packaging manifests/,
  )
})

test("[PKG-002] missing manifests, empty binary lists, and invalid exempt reasons fail closed", () => {
  assert.equal(
    binaryPackagingFailures(samplePackages(), new Map(), sampleExempt()).length,
    1,
  )
  assert.equal(
    binaryPackagingFailures(
      samplePackages(),
      new Map([[DESKTOP_PACKAGING_MANIFEST, undefined]]),
      sampleExempt(),
    ).length,
    1,
  )
  assert.equal(binaryPackagingFailures([], sampleManifests(), sampleExempt()).length, 1)

  for (const badReason of ["", "   ", "line one\nline two", null, 42]) {
    const failures = binaryPackagingFailures(samplePackages(), sampleManifests(), {
      "terminal-helper-stub": badReason,
    })
    assert.equal(failures.length, 1)
    assert.match(failures[0], /must be a non-empty single-line reason/)
  }
})

test("checked-in PACKAGING_MANIFESTS exist and EXEMPT_BINARIES keys are sorted with valid one-line reasons", () => {
  for (const manifestPath of PACKAGING_MANIFESTS) {
    const text = readFileSync(join(root, manifestPath), "utf8")
    assert.ok(text.length > 0, `expected non-empty manifest at ${manifestPath}`)
  }
  const keys = Object.keys(EXEMPT_BINARIES)
  assert.ok(keys.length > 0)
  assert.deepEqual(keys, [...keys].sort())
  for (const name of keys) {
    const reason = Object.hasOwn(EXEMPT_BINARIES, name)
      ? EXEMPT_BINARIES[name]
      : undefined
    assert.equal(typeof reason, "string")
    assert.ok(reason.trim().length > 0)
    assert.equal(reason.includes("\n"), false)
  }
})
