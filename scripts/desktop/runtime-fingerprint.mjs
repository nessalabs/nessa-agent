import { createHash } from "node:crypto"
import { lstatSync, readdirSync, readFileSync, readlinkSync, realpathSync } from "node:fs"
import { isAbsolute, join, relative, sep } from "node:path"

const FINDER_VIEW_FILE = ".DS_Store"

export function runtimeFingerprint(directory) {
  const root = realpathSync(directory)
  const hash = createHash("sha256")
  function visit(path, name) {
    const stat = lstatSync(path)
    if (stat.isSymbolicLink()) {
      const resolved = relative(root, realpathSync(path))
      const target = readlinkSync(path)
      if (resolved === ".." || resolved.startsWith(`..${sep}`) || isAbsolute(target))
        throw new Error(`Runtime link must stay inside the bundle: ${name}`)
      hash.update(JSON.stringify([name, "link", target]) + "\n")
    } else if (stat.isDirectory()) {
      hash.update(JSON.stringify([name, "directory"]) + "\n")
      for (const child of readdirSync(path).sort()) {
        if (name === "" && child === "manifest.json") continue
        if (child === FINDER_VIEW_FILE && lstatSync(join(path, child)).isFile()) continue
        visit(join(path, child), name ? `${name}/${child}` : child)
      }
    } else if (stat.isFile()) {
      const bytes = readFileSync(path)
      hash.update(JSON.stringify([name, "file", stat.mode & 0o111, bytes.length]) + "\n")
      hash.update(bytes)
    } else {
      throw new Error(`Unsupported runtime entry: ${name}`)
    }
  }
  visit(root, "")
  return hash.digest("hex")
}

export function verifyRuntimeFingerprint(directory) {
  const manifest = JSON.parse(readFileSync(join(directory, "manifest.json"), "utf8"))
  const fingerprint = runtimeFingerprint(directory)
  if (manifest.fingerprint !== fingerprint)
    throw new Error(`Runtime fingerprint does not match its manifest: ${fingerprint}`)
  return fingerprint
}
