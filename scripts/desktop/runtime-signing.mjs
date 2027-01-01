export function runtimeEntitlements(name) {
  return name === "node" ? "Entitlements.node.plist" : undefined
}

export function signingIdentity(value) {
  const identity = value?.trim()
  return !identity || identity === "-" ? undefined : identity
}

export function signingArguments(
  path,
  { identity, development, entitlements, hardened } = {},
) {
  const real = signingIdentity(identity)
  const args = real
    ? ["--force", "--sign", real, "--timestamp", "--options", "runtime"]
    : [
        "--force",
        "--sign",
        signingIdentity(development) ?? "-",
        ...(hardened ? ["--options", "runtime"] : []),
      ]
  if (entitlements) args.push("--entitlements", entitlements)
  args.push(path)
  return args
}

export function signingProblems(name, output) {
  const problems = []
  if (!/^Authority=Developer ID Application:/m.test(output))
    problems.push(
      `${name} is not signed with a Developer ID Application certificate; Apple will refuse to notarize it`,
    )
  if (!/^CodeDirectory .*\bflags=\S*\(.*\bruntime\b.*\)/m.test(output))
    problems.push(`${name} does not have the hardened runtime enabled`)
  if (!/^Timestamp=/m.test(output))
    problems.push(`${name} has no secure timestamp; notarization requires one`)
  return problems
}
