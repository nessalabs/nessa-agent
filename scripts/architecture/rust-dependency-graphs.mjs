import { productAreas } from "../product-protocol/areas.mjs"
import { SDK_CRATES } from "../sdk-crates.mjs"

const CONTRACT_CRATES = productAreas.map((area) => `nessa-contract-${area}`)

/**
 * The Rust packages that must remain reusable without a desktop framework.
 *
 * Cargo package IDs, rather than dependency spellings, are followed below so a
 * renamed or transitive dependency cannot hide the package that Cargo resolves.
 */
export const PORTABLE_RUST_PACKAGES = Object.freeze([
  "nessa-agent-credentials",
  "nessa-app-package",
  "nessa-server",
  "nessa-protocol",
  "nessa-session-view",
  "nessa-projection",
  "nessa-types",
  "nessa-product-values",
  ...CONTRACT_CRATES,
  "nessa-product-codecs",
  "nessa-client-core",
  "nessa-device-client",
  ...SDK_CRATES,
  "nessa-auth",
  "nessa-auth-adapters",
  "nessa-local-storage",
  "nessa-data",
  "nessa-gateway-endpoint",
  "nessa-images",
  "nessa-mcp",
  "nessa-timer",
])

const ONE_END_ONLY = Object.freeze([
  "axum",
  "hyper",
  "reqwest",
  "tokio-rustls",
  "tungstenite",
  "tokio-tungstenite",
  "tower",
  ...SDK_CRATES,
])

/**
 * Packages a selected crate must never reach, beyond the desktop framework.
 *
 * `nessa-protocol` is the contract both ends of a gateway connection share,
 * admitted on "no process state and no runtime of its own"
 * (crates/nessa-protocol/README.md, ADR 483). A server framework, an HTTP
 * client, an async TLS stack or a WebSocket library in its graph means something only
 * one end needs has been admitted. Nor is the SDK: the protocol
 * reads none of its records, so a client reads a view without it (the fold
 * of records into a view is `nessa-projection`). `nessa-types` is a leaf that
 * both name values from, so it reaches neither, nor a runtime.
 */
export const PACKAGE_DENYLISTS = Object.freeze({
  "nessa-client-core": Object.freeze([
    "nessa-server",
    "nessa-conversation",
    "nessa-conversation-local",
    "nessa-conversation-stores",
    "nessa-gateway",
  ]),
  "nessa-protocol": Object.freeze([...ONE_END_ONLY, ...CONTRACT_CRATES]),
  "nessa-product-codecs": ONE_END_ONLY,
  ...Object.fromEntries(
    CONTRACT_CRATES.map((name) => [
      name,
      Object.freeze([...SDK_CRATES, "nessa-protocol", "tokio"]),
    ]),
  ),
  "nessa-session-view": Object.freeze([...ONE_END_ONLY, "nessa-protocol"]),
  "nessa-types": Object.freeze([...SDK_CRATES, "nessa-protocol", "tokio"]),
  "nessa-product-values": Object.freeze([
    ...SDK_CRATES,
    "nessa-protocol",
    "nessa-types",
    "tokio",
  ]),
})

function isTauriDesktopFramework(packageName) {
  return (
    packageName === "tauri" ||
    packageName.startsWith("tauri-") ||
    packageName === "tao" ||
    packageName === "wry"
  )
}

function packageLabel(pkg) {
  return `${pkg.name}@${pkg.version}`
}

function dependencyName(packageName) {
  return packageName.replaceAll("-", "_")
}

function pathLabel(packagesById, path) {
  const [root, ...steps] = path
  let label = packageLabel(packagesById.get(root.pkg))
  for (const step of steps) {
    const dependency = packagesById.get(step.pkg)
    const renamed = step.name !== dependencyName(dependency.name) ? " (renamed)" : ""
    label += ` --${step.name}${renamed}--> ${packageLabel(dependency)}`
  }
  return label
}

function pathTo(parents, packageId) {
  const reversed = []
  let current = packageId
  while (current !== undefined) {
    const parent = parents.get(current)
    reversed.push({ pkg: current, name: parent?.name })
    current = parent?.pkg
  }
  reversed.reverse()
  reversed[0] = { pkg: reversed[0].pkg }
  return reversed
}

export function builtTreeArguments(name, extraArguments = []) {
  return [
    "tree",
    "--locked",
    "-p",
    name,
    ...extraArguments,
    "--target",
    "all",
    "-e",
    "normal,build,dev",
    "--prefix",
    "none",
    "-f",
    "{p}",
  ]
}

export function builtPackages(tree) {
  return new Set(
    [...tree.matchAll(/^(\S+) v(\S+)/gm)].map(
      ([, name, version]) => `${name}@${version}`,
    ),
  )
}

/**
 * Return desktop-framework and package-ownership violations for selected
 * workspace packages in a Cargo metadata resolve graph.
 */
export function rustDependencyGraphViolations(
  metadata,
  selectedPackageNames = PORTABLE_RUST_PACKAGES,
  denylists = PACKAGE_DENYLISTS,
  builtBy = undefined,
) {
  const packagesById = new Map(metadata.packages.map((pkg) => [pkg.id, pkg]))
  const nodesById = new Map(metadata.resolve.nodes.map((node) => [node.id, node]))
  const workspace = new Set(metadata.workspace_members)
  const workspacePackages = metadata.packages.filter((pkg) => workspace.has(pkg.id))
  const violations = []

  for (const selectedName of selectedPackageNames) {
    const roots = workspacePackages.filter((pkg) => pkg.name === selectedName)
    if (roots.length !== 1) {
      violations.push(
        `expected exactly one workspace package named "${selectedName}", found ${roots.length}`,
      )
      continue
    }

    const root = roots[0]
    const built = builtBy?.(selectedName)
    const denied = new Set(
      Object.hasOwn(denylists, selectedName) ? denylists[selectedName] : [],
    )
    const parents = new Map([[root.id, undefined]])
    const queue = [root.id]
    for (let index = 0; index < queue.length; index += 1) {
      const packageId = queue[index]
      const node = nodesById.get(packageId)
      if (!node) {
        violations.push(`Cargo metadata has no resolve node for ${packageLabel(root)}`)
        break
      }
      for (const dependencyEdge of node.deps) {
        const dependency = packagesById.get(dependencyEdge.pkg)
        if (!dependency) {
          violations.push(
            `Cargo metadata resolve edge from ${packageLabel(packagesById.get(packageId))} points to unknown package ID ${dependencyEdge.pkg}`,
          )
          continue
        }
        if (built && !built.has(packageLabel(dependency))) continue
        const firstVisit = !parents.has(dependency.id)
        if (!firstVisit) continue
        parents.set(dependency.id, { pkg: packageId, name: dependencyEdge.name })
        if (isTauriDesktopFramework(dependency.name)) {
          violations.push(
            `"${selectedName}" reaches desktop framework package "${dependency.name}" through ${pathLabel(packagesById, pathTo(parents, dependency.id))}`,
          )
          continue
        }
        if (denied.has(dependency.name)) {
          violations.push(
            `"${selectedName}" reaches denied package "${dependency.name}" through ${pathLabel(packagesById, pathTo(parents, dependency.id))}`,
          )
          continue
        }
        queue.push(dependency.id)
      }
    }
  }

  return violations
}
