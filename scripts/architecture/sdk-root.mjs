import { SDK_CRATES } from "../sdk-crates.mjs"
import { isRustProduct, rustPaths } from "./rust-names.mjs"
import { withoutRustCommentsAndStrings } from "./without-comments.mjs"

export const SDK_ROOT = "crates/nessa-sdk/src/lib.rs"
export const SDK_AGENTS = "crates/nessa-sdk/src/adapters/vendors/mod.rs"
const AGENTS_USE = /\bpub\s+use\s+adapters::vendors::\*;/g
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
const ENGINE = /^nessa_agent_engine::(.+)::(\w+)$/

function offeredBy(root, files) {
  const offered = publicUses(root)
  const passedOn = offered.flatMap((offer) => {
    const [, module, name] = ENGINE.exec(offer) ?? []
    if (!module) return []
    const place = `crates/nessa-agent-engine/src/${module.replaceAll("::", "/")}`
    const found = files.find(([path]) =>
      [`${place}/mod.rs`, `${place}.rs`].includes(path),
    )
    return publicUses(found?.[1] ?? "")
      .map((use) => (use.endsWith("::*") ? `${use.slice(0, -1)}${name}` : use))
      .filter((use) => use.endsWith(`::${name}`))
  })
  return [...offered, ...passedOn]
}

const isOffered = (path, offered) =>
  offered.some((offer) => path === offer || path.startsWith(`${offer}::`))

const WHOLE = new Set(["nessa_acp::binding", "nessa_acp::sessions", "nessa_acp::vendors"])

const isModule = (path, files) => {
  const [crate, ...rest] = path.split("::")
  const place = `crates/${crate.replaceAll("_", "-")}/src/${rest.join("/")}`
  return files.some(([file]) => file === `${place}.rs` || file.startsWith(`${place}/`))
}

function openEnded(place, text, files) {
  const plain = withoutRustCommentsAndStrings(text)
  const code = place === SDK_ROOT ? plain.replaceAll(AGENTS_USE, "") : plain
  const globs = code.match(/\bpub\s+use\s[^;]*\*[^;]*;/g) ?? []
  const modules = publicUses(text).filter(
    (path) =>
      path.endsWith("::self") ||
      !path.includes("::") ||
      (isModule(path, files) && !WHOLE.has(path)),
  )
  return [...globs.map((use) => use.replaceAll(/\s+/g, " ")), ...modules].map(
    (use) => `${place}: \`${use}\` offers whatever is there; write each name out`,
  )
}

export function sdkRootFailures(files) {
  const root = files.find(([path]) => path === SDK_ROOT)
  if (!root) return [`${SDK_ROOT}: missing, so nothing says what nessa-sdk offers`]
  const offered = offeredBy(root[1], files)
  const named = files.flatMap(([path, text]) => {
    const crate = path.split("/")[1]
    if (!isRustProduct(path) || SDK_CRATES.includes(crate)) return []
    const used = new Set(rustPaths(withoutRustCommentsAndStrings(text), BEHIND))
    if (crate === FRONT_USER)
      return [...used].map(
        (name) => `${path}: uses ${name}; ${FRONT_USER} names it through nessa_sdk`,
      )
    return [...used]
      .filter((name) => !isOffered(name, offered))
      .map(
        (name) =>
          `${path}: uses ${name}, which nessa-sdk's root doesn't offer; add it to its topic in ${SDK_ROOT}, or name less`,
      )
  })
  const lists = files.filter(([path]) => path === SDK_ROOT || path === SDK_AGENTS)
  return [...lists.flatMap(([path, text]) => openEnded(path, text, files)), ...named]
}
