import { SDK_CRATES } from "../sdk-crates.mjs"
import { isRustProduct, rustPaths } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

export const SDK_ROOT = "crates/nessa-sdk/src/lib.rs"
const BEHIND = new Set(
  SDK_CRATES.filter((name) => name !== "nessa-sdk").map((name) =>
    name.replaceAll("-", "_"),
  ),
)

const publicUses = (text) =>
  rustPaths(
    [...withoutRustCommentsAndStrings(text).matchAll(/\bpub\s+use\s[^;]*;/g)].join("\n"),
    BEHIND,
  )

const FRONT_USER = "nessa-server"
const ENGINE = /^nessa_agent_engine::(.+)::\*$/

function offeredBy(root, files) {
  const offered = publicUses(root)
  const passedOn = offered.flatMap((offer) => {
    const module = ENGINE.exec(offer)?.[1].replaceAll("::", "/")
    const place = `crates/nessa-agent-engine/src/${module}`
    const found = files.find(([path]) =>
      [`${place}/mod.rs`, `${place}.rs`].includes(path),
    )
    return module && found ? publicUses(found[1]) : []
  })
  return [...offered, ...passedOn]
}

function isOffered(path, offered) {
  return offered.some((offer) => {
    const whole = offer.endsWith("::*") ? offer.slice(0, -3) : offer
    return path === whole || path === offer || path.startsWith(`${whole}::`)
  })
}

export function sdkRootFailures(files) {
  const root = files.find(([path]) => path === SDK_ROOT)
  if (!root) return [`${SDK_ROOT}: missing, so nothing says what nessa-sdk offers`]
  const offered = offeredBy(root[1], files)
  return files.flatMap(([path, text]) => {
    const crate = path.split("/")[1]
    if (!isRustProduct(path) || SDK_CRATES.includes(crate)) return []
    const named = new Set(rustPaths(withoutRustCommentsAndStrings(text), BEHIND))
    if (crate === FRONT_USER)
      return [...named].map(
        (name) => `${path}: uses ${name}; ${FRONT_USER} names it through nessa_sdk`,
      )
    return [...named]
      .filter((name) => !isOffered(name, offered))
      .map(
        (name) =>
          `${path}: uses ${name}, which nessa-sdk's root doesn't offer; add it to its topic in ${SDK_ROOT}, or name less`,
      )
  })
}
