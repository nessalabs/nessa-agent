import { namesRustPath } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

const ALLOWED = [
  "crates/nessa-auth/",
  "crates/nessa-auth-pairing/",
  "crates/nessa-auth-adapters/",
]

const GUARDED_CRATES = ["nessa_auth", "nessa_auth_pairing"]
const GUARDED_PACKAGES = new Set(["nessa-auth", "nessa-auth-pairing"])

export function namesAuthForStores(path, text) {
  if (!path.endsWith(".rs")) return false
  if (!path.startsWith("crates/") && !path.startsWith("src-tauri/")) return false
  if (ALLOWED.some((crate) => path.startsWith(crate))) return false
  if (!text.includes("nessa_auth")) return false
  const code = withoutRustCommentsAndStrings(text)
  return GUARDED_CRATES.some((crate) => namesRustPath(code, crate, ["for_stores"]))
}

export function authForStoresFailures(paths) {
  return paths.map(
    (path) =>
      `${path}: names \`nessa_auth::for_stores\` or \`nessa_auth_pairing::for_stores\`; only nessa-auth-adapters may use it`,
  )
}

export function authForStoresDependencyViolations(dependencies) {
  return dependencies
    .filter((dependency) => GUARDED_PACKAGES.has(dependency.name) && dependency.rename)
    .map(
      (dependency) =>
        `the ${dependency.name} dependency is not renamed (here \`${dependency.rename}\`), so references to for_stores stay visible`,
    )
}
