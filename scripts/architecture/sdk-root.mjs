import { SDK_CRATES } from "../sdk-crates.mjs"
import { isRustProduct, rustPaths } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

export const SDK_ROOT = "crates/nessa-sdk/src/lib.rs"
const BEHIND = new Set(
  SDK_CRATES.filter((name) => name !== "nessa-sdk").map((name) =>
    name.replaceAll("-", "_"),
  ),
)

const offeredBy = (root) => rustPaths(withoutRustCommentsAndStrings(root), BEHIND)

function isOffered(path, offered) {
  return offered.some((offer) => {
    const whole = offer.endsWith("::*") ? offer.slice(0, -3) : offer
    return path === whole || path === offer || path.startsWith(`${whole}::`)
  })
}

export function sdkRootFailures(files) {
  const root = files.find(([path]) => path === SDK_ROOT)
  if (!root) return [`${SDK_ROOT}: missing, so nothing says what nessa-sdk offers`]
  const offered = offeredBy(root[1])
  return files.flatMap(([path, text]) => {
    const crate = path.split("/")[1]
    if (!isRustProduct(path) || SDK_CRATES.includes(crate)) return []
    const named = new Set(rustPaths(withoutRustCommentsAndStrings(text), BEHIND))
    return [...named]
      .filter((name) => !isOffered(name, offered))
      .map(
        (name) =>
          `${path}: uses ${name}, which nessa-sdk's root doesn't offer; add it to its topic in ${SDK_ROOT}, or name less`,
      )
  })
}
