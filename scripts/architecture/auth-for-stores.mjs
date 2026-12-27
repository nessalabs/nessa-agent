import { namesRustPath } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

const ALLOWED = ["crates/nessa-auth/", "crates/nessa-auth-adapters/"]

export function namesAuthForStores(path, text) {
  if (!path.endsWith(".rs")) return false
  if (!path.startsWith("crates/") && !path.startsWith("src-tauri/")) return false
  if (ALLOWED.some((crate) => path.startsWith(crate))) return false
  const code = withoutRustCommentsAndStrings(text)
  return namesRustPath(code, "nessa_auth", ["for_stores"])
}

export function authForStoresFailures(paths) {
  return paths.map(
    (path) =>
      `${path}: names \`nessa_auth::for_stores\`; only nessa-auth-adapters may use it`,
  )
}
