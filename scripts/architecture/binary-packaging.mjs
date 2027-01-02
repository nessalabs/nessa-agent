import { runtimeExecutables } from "../desktop/runtime-layout.mjs"
import { isPlainObject } from "./size-budget.mjs"

export const DESKTOP_PACKAGING_MANIFEST = "scripts/desktop/prepare-runtime.mjs"

export const PACKAGING_MANIFESTS = Object.freeze([
  DESKTOP_PACKAGING_MANIFEST,
  "scripts/desktop/runtime-signing.mjs",
  "docs/guides/headless-gateway/Dockerfile",
  "deploy/sandbox-image/Dockerfile",
])

export const EXEMPT_BINARIES = Object.freeze({
  "eval-clock-fixture":
    "Evaluation clock fixture binary gated by the active feature; not shipped.",
  "nessa-backup-plan":
    "Standalone operator CLI for planning server backups; not bundled in desktop or container images.",
  "nessa-backup-restore":
    "Standalone operator CLI for restoring server backups; not bundled in desktop or container images.",
  "nessa-backup-verify":
    "Standalone operator CLI for verifying server backups; not bundled in desktop or container images.",
  "nessa-device-bindgen":
    "UniFFI binding generator CLI gated by the bindgen feature; dev-only codegen tool.",
  "nessa-fake-cloudformation":
    "Fake AWS CloudFormation server gated by the fake feature for tests; not shipped.",
  "nessa-fake-kms":
    "Fake AWS KMS server gated by the fake feature for tests; not shipped.",
  "nessa-find-servers":
    "The program that looks for servers alone, for its own tests; the shipped nessa runs it as `nessa find-servers`.",
  "nessa-local-sandbox-host":
    "Contract-test sandbox host binary gated by the contract-tests feature; not shipped.",
  "nessa-messages":
    "The messages reader alone, for its own tests; the shipped Mac app runs it as `Nessa --messages`.",
  "nessa-move-app-content":
    "Stand-in test helper binary gated by the stand-in feature; not shipped.",
  "nessa-read-apis":
    "The reader of a project's requests alone, for its own tests; the shipped nessa runs it as `nessa read-apis`.",
  "nessa-read-database":
    "The database reader alone, for its own tests; the shipped nessa runs it as `nessa read-database`.",
  "nessa-sandbox-stand-in-runner":
    "Contract-test stand-in runner binary gated by the contract-tests feature; not shipped.",
  "nessa-workflow-script":
    "Developer CLI script runner for Keel workflow checks; not bundled in desktop or container images.",
  "terminal-helper-stub":
    "Test stub binary for terminal helper integration tests; not shipped.",
})

const DESKTOP_PLATFORMS = Object.freeze(["darwin", "linux", "win32"])

const JS_COMMENT_OR_STRING =
  /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|\/\/[^\n]*|\/\*[\s\S]*?(?:\*\/|$)/g

const DOCKERFILE_COMMENT_OR_STRING = /"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|#[^\n]*/g

const escapeRegExp = (value) => value.replace(/[.*+?^${}()|[\]\\]/g, "\\$&")

const isValidReason = (value) =>
  typeof value === "string" && value.trim().length > 0 && !value.includes("\n")

const hasToken = (text, token) => {
  if (typeof text !== "string" || typeof token !== "string" || token.length === 0) {
    return false
  }
  const pattern = new RegExp(`(?<![A-Za-z0-9_-])${escapeRegExp(token)}(?![A-Za-z0-9_-])`)
  return pattern.test(text)
}

const hasDesktopRoleReference = (text, role) => {
  if (typeof text !== "string" || typeof role !== "string" || role.length === 0) {
    return false
  }
  const escaped = escapeRegExp(role)
  const pattern = new RegExp(
    `\\bexecutables(?:\\.${escaped}(?![A-Za-z0-9_$])|\\[(?:"${escaped}"|'${escaped}')\\])`,
  )
  return pattern.test(text)
}

export function stripManifestComments(manifestPath, text) {
  if (typeof text !== "string") return ""
  const normalized =
    typeof manifestPath === "string" ? manifestPath.replaceAll("\\", "/") : ""
  if (/\.(?:[cm]?js|tsx?)$/i.test(normalized)) {
    return text.replace(JS_COMMENT_OR_STRING, (match) =>
      match.startsWith('"') || match.startsWith("'") || match.startsWith("`")
        ? match
        : " ",
    )
  }
  if (/(?:^|\/)Dockerfile(?:\.[^/]+)?$/i.test(normalized)) {
    return text.replace(DOCKERFILE_COMMENT_OR_STRING, (match) =>
      match.startsWith('"') || match.startsWith("'") ? match : " ",
    )
  }
  return text
}

export function desktopRuntimeBinaries() {
  const binaries = new Map()
  for (const platform of DESKTOP_PLATFORMS) {
    const table = runtimeExecutables(platform)
    for (const role of Object.keys(table)) {
      const value = Object.hasOwn(table, role) ? table[role] : undefined
      if (typeof value !== "string" || value.length === 0) continue
      const normalized = value.replace(/\.exe$/i, "")
      if (!binaries.has(normalized)) {
        binaries.set(normalized, role)
      }
    }
  }
  return binaries
}

export function workspaceCrateBinaries(packages) {
  if (!Array.isArray(packages)) return []
  const binaries = []
  for (const pkg of packages) {
    const manifest =
      typeof pkg?.manifest === "string" ? pkg.manifest.replaceAll("\\", "/") : ""
    if (!manifest.startsWith("crates/") || !manifest.endsWith("/Cargo.toml")) continue
    const targets = Array.isArray(pkg.targets) ? pkg.targets : []
    for (const target of targets) {
      if (!Array.isArray(target?.kind) || !target.kind.includes("bin")) continue
      if (typeof target.name !== "string" || target.name.length === 0) continue
      binaries.push({
        name: target.name,
        packageName: pkg.name,
        manifest,
      })
    }
  }
  binaries.sort((a, b) =>
    a.name !== b.name
      ? a.name < b.name
        ? -1
        : 1
      : a.manifest < b.manifest
        ? -1
        : a.manifest > b.manifest
          ? 1
          : 0,
  )
  return binaries
}

export function isReferencedInManifests(binaryName, manifestTexts) {
  if (typeof binaryName !== "string" || binaryName.length === 0) return false
  for (const [manifestPath, text] of manifestTexts) {
    if (typeof text !== "string") continue
    const stripped = stripManifestComments(manifestPath, text)
    if (hasToken(stripped, binaryName)) return true
  }
  return false
}

function isCoveredByDesktopPackaging(bin, role, manifestTexts) {
  const rawText = manifestTexts.get(DESKTOP_PACKAGING_MANIFEST)
  if (typeof rawText !== "string" || rawText.length === 0) return false
  const stripped = stripManifestComments(DESKTOP_PACKAGING_MANIFEST, rawText)
  const hasBinaryOrPackage =
    hasToken(stripped, bin.name) || hasToken(stripped, bin.packageName)
  return hasBinaryOrPackage && hasDesktopRoleReference(stripped, role)
}

export function binaryPackagingFailures(
  packages,
  manifestTexts,
  exemptBinaries = EXEMPT_BINARIES,
  desktopBinaries = desktopRuntimeBinaries(),
) {
  const failures = []
  if (!(manifestTexts instanceof Map) || manifestTexts.size === 0) {
    return [
      "scripts/architecture/binary-packaging.mjs: packaging manifest texts are missing; cannot verify binary packaging",
    ]
  }
  for (const [manifestPath, text] of manifestTexts) {
    if (typeof text !== "string" || text.length === 0) {
      failures.push(
        `${manifestPath}: packaging manifest is missing or unreadable; cannot verify binary packaging`,
      )
    }
  }
  if (!isPlainObject(exemptBinaries)) {
    return [
      "scripts/architecture/binary-packaging.mjs: EXEMPT_BINARIES must be a plain object mapping binary names to one-line reasons",
    ]
  }
  for (const name of Object.keys(exemptBinaries)) {
    const reason = Object.hasOwn(exemptBinaries, name) ? exemptBinaries[name] : undefined
    if (!isValidReason(reason)) {
      failures.push(
        `scripts/architecture/binary-packaging.mjs: EXEMPT_BINARIES["${name}"] must be a non-empty single-line reason`,
      )
    }
  }
  if (!(desktopBinaries instanceof Map)) {
    return [
      "scripts/architecture/binary-packaging.mjs: desktop runtime binary map is invalid; cannot verify desktop packaging",
    ]
  }
  if (failures.length > 0) return failures

  const binaries = workspaceCrateBinaries(packages)
  if (binaries.length === 0) {
    return [
      "scripts/architecture/binary-packaging.mjs: no binary targets were found under crates/; check cargo metadata input",
    ]
  }

  const foundNames = new Set(binaries.map((bin) => bin.name))
  const manifestList = [...manifestTexts.keys()].join(", ")

  for (const bin of binaries) {
    const desktopRole = desktopBinaries.get(bin.name)
    const isDesktopBinary = typeof desktopRole === "string"
    const exempt = Object.hasOwn(exemptBinaries, bin.name)
    if (isDesktopBinary) {
      if (!isCoveredByDesktopPackaging(bin, desktopRole, manifestTexts)) {
        failures.push(
          `${bin.manifest}: desktop binary "${bin.name}" (crate ${bin.packageName}, runtimeExecutables.${desktopRole}) is listed in scripts/desktop/runtime-layout.mjs but is not built and staged in ${DESKTOP_PACKAGING_MANIFEST}`,
        )
      }
      if (exempt) {
        failures.push(
          `scripts/architecture/binary-packaging.mjs: binary "${bin.name}" is listed in EXEMPT_BINARIES but is already declared in scripts/desktop/runtime-layout.mjs; remove the stale exemption`,
        )
      }
      continue
    }
    const referenced = isReferencedInManifests(bin.name, manifestTexts)
    if (!referenced && !exempt) {
      failures.push(
        `${bin.manifest}: binary "${bin.name}" (crate ${bin.packageName}) is not referenced in any packaging manifest (${manifestList}) and is not listed in EXEMPT_BINARIES in scripts/architecture/binary-packaging.mjs. Wire it into the relevant packaging/Docker/signing manifest or add an explicit exemption with a one-line reason`,
      )
    } else if (referenced && exempt) {
      failures.push(
        `scripts/architecture/binary-packaging.mjs: binary "${bin.name}" is listed in EXEMPT_BINARIES but is already referenced in packaging manifests; remove the stale exemption`,
      )
    }
  }

  for (const name of Object.keys(exemptBinaries)) {
    if (!foundNames.has(name)) {
      failures.push(
        `scripts/architecture/binary-packaging.mjs: EXEMPT_BINARIES lists "${name}", which is not a binary target under crates/; remove the stale entry`,
      )
    }
  }

  return failures
}
