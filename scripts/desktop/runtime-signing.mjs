/**
 * How the bundled runtime's own executables get signed.
 *
 * `Contents/Resources/runtime` holds the Mach-O files Tauri never touches:
 * `nessa`, `nessa-mcp`, the Node binary the agent harness runs on, and, when
 * the runtime was built with terminals, `nessa-terminal-helper`.
 * The bundler signs the app and what is inside `Contents/MacOS`; a resource is
 * a file to it, so whatever signature these arrive with is the one that ships.
 * They arrived ad-hoc, and Apple's notary service rejected v0.1.0 for it three
 * times over per binary — not a Developer ID signature, no secure timestamp,
 * no hardened runtime.
 *
 *   APPLE_SIGNING_IDENTITY set ──▶ Developer ID, --timestamp, --options runtime
 *   unset (a developer's build) ─▶ ad-hoc, exactly as before
 *
 * The identity is not looked up here. `apple-credentials.mjs` decides what a
 * build signs with and `import-certificate.mjs` puts the certificate somewhere
 * `codesign` can find it; this only turns that decision into arguments, which
 * is why it is a pure function with tests rather than a call to `security`.
 *
 * The bundled `claude` binary under `claude-acp/node_modules` is deliberately
 * outside the executable layout. It arrives from npm already signed by
 * Anthropic with a hardened runtime, the notary log confirms it passes, and
 * re-signing somebody else's binary with our identity would replace a signature
 * we can vouch for with one we cannot.
 */

/**
 * Whether a binary needs entitlements, and which.
 *
 * Only Node does. V8 compiles JavaScript to native code at runtime, and the
 * hardened runtime forbids that: `allow-jit` is what permits the pages it maps
 * with `MAP_JIT`, and `allow-unsigned-executable-memory` covers the paths that
 * do not use `MAP_JIT` at all — V8 on x86_64 among them, which is half of what
 * a release builds. Without them the agent process dies the moment it starts,
 * on the machine of whoever downloaded it, and never on the one that built it.
 *
 * `nessa`, `nessa-mcp`, and `nessa-terminal-helper` are Rust binaries that
 * compile nothing at runtime and get none, because the shortest list that
 * works is the right one. The helper in particular does not get Node's
 * entitlements.
 */
export function runtimeEntitlements(name) {
  return name === "node" ? "Entitlements.node.plist" : undefined
}

/**
 * The identity to sign with, or nothing, which means ad-hoc.
 *
 * Three ways of saying "no identity" arrive here and all three mean the same
 * thing. Unset is a developer's build. Empty is a workflow mapping a secret
 * that is not there into `env:`. And `-` is what `codesign` itself calls an
 * ad-hoc signature — `APPLE_SIGNING_IDENTITY=-` is a documented way to ask
 * Tauri for one, so it is a configuration, not a certificate with a strange
 * name. Treating it as a certificate signs with `--options runtime` and then
 * demands a Developer ID authority back from a signature that has none.
 */
export function signingIdentity(value) {
  const identity = value?.trim()
  return !identity || identity === "-" ? undefined : identity
}

/**
 * The `codesign` arguments for one runtime executable.
 *
 * @param {string} path the file to sign
 * @param {object} options
 * @param {string} [options.identity] the Developer ID identity to sign with,
 *   as {@link signingIdentity} reads it: absent, empty or `-` all mean no Apple
 *   credentials, a developer's own build, and an ad-hoc signature.
 * @param {string} [options.entitlements] the resolved path to the entitlement
 *   plist {@link runtimeEntitlements} named, if it named one. Resolved by the
 *   caller so this stays free of the filesystem.
 * @returns {string[]} arguments, after the command name.
 */
export function signingArguments(path, { identity, entitlements } = {}) {
  const real = signingIdentity(identity)
  if (!real) return ["--force", "--sign", "-", path]

  // --timestamp and --options runtime are not optional extras: notarization
  // refuses a signature without a secure timestamp, and refuses an executable
  // without the hardened runtime. Each was its own error in the v0.1.0 log.
  const args = ["--force", "--sign", real, "--timestamp", "--options", "runtime"]
  if (entitlements) args.push("--entitlements", entitlements)
  args.push(path)
  return args
}

/**
 * What is wrong with a signed runtime executable, as sentences, or nothing.
 *
 * Reads `codesign --display --verbose=2` output for the two properties Apple
 * checks and `codesign --verify` does not: an ad-hoc signature verifies
 * perfectly well, and so does a Developer ID one with the hardened runtime
 * switched off. Both were errors in the v0.1.0 notary log, and both are
 * invisible until Apple says so — twenty minutes into a build, or worse, not
 * until the release is in somebody's hands.
 *
 * @param {string} name the executable, for the message
 * @param {string} output `codesign --display --verbose=2` output (it is
 *   written to stderr, which the caller is responsible for capturing)
 * @returns {string[]} empty when the signature is one Apple would accept
 */
export function signingProblems(name, output) {
  const problems = []
  if (!/^Authority=Developer ID Application:/m.test(output))
    problems.push(
      `${name} is not signed with a Developer ID Application certificate; Apple will refuse to notarize it`,
    )
  // `flags=0x10000(runtime)` — the hardened runtime, which notarization
  // requires of every executable in the bundle.
  if (!/^CodeDirectory .*\bflags=\S*\(.*\bruntime\b.*\)/m.test(output))
    problems.push(`${name} does not have the hardened runtime enabled`)
  if (!/^Timestamp=/m.test(output))
    problems.push(`${name} has no secure timestamp; notarization requires one`)
  return problems
}
