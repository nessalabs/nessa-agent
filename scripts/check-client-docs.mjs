/** Verify that source documentation survives schema generation and TypeDoc export. */
import assert from "node:assert/strict"
import { readFileSync } from "node:fs"

const read = (path) =>
  JSON.parse(readFileSync(new URL(`../${path}`, import.meta.url), "utf8"))
const api = read("docs/generated/client-api.json")
const normalize = (text) => text.replace(/\s+/g, " ").trim()
const summary = (node) =>
  normalize((node?.comment?.summary ?? []).map((part) => part.text).join(""))
const nodes = api.children.flatMap((entrance) => entrance.children ?? [])
const exported = (name) => nodes.find((node) => node.name === name && node.kind === 256)
const classes = { NessaClientConfig: 1 }

let interfaces = 0
for (const path of [
  "protocol/product/v1.json",
  ...["common", "frames", "shortcuts"].map((name) => `protocol/schemas/v1/${name}.json`),
]) {
  for (const [name, definition] of Object.entries(read(path).$defs)) {
    const reflection = exported(name)
    if (!reflection) continue // Only public interfaces are part of this reference.
    interfaces += 1
    assert(definition.description, `${name} needs a source description`)
    assert.equal(
      summary(reflection),
      normalize(definition.description),
      `${name} lost its source description`,
    )
    for (const [field, property] of Object.entries(definition.properties ?? {})) {
      assert(property.description, `${name}.${field} needs a source description`)
      assert.equal(
        summary(reflection.children?.find((node) => node.name === field)),
        normalize(property.description),
        `${name}.${field} lost its source description`,
      )
    }
  }
}
assert(interfaces > 300, `Only ${interfaces} protocol interfaces are in the reference`)
const documented = Object.entries(classes).flatMap(([name, expected]) => {
  const found = nodes.filter((node) => node.name === name && node.children)
  assert.equal(found.length, expected, `${name} is missing from the reference`)
  return found
})
for (const reflection of documented) {
  const { name } = reflection
  assert(summary(reflection), `${name} needs an explanation`)
  for (const member of reflection.children) {
    if (member.inheritedFrom || member.flags?.isProtected) continue
    const candidates = [member, ...(member.signatures ?? []), member.getSignature].filter(
      Boolean,
    )
    assert(
      candidates.some((node) => summary(node)),
      `${name}.${member.name} needs an explanation`,
    )
  }
}
const connects = nodes.filter((node) => node.name === "connect" && node.signatures)
assert.equal(connects.length, 2, "connect is missing from the reference")
for (const { signatures } of connects)
  assert(signatures.every(summary), "connect needs an explanation")
console.log("Public protocol descriptions and SDK class documentation survive generation")
