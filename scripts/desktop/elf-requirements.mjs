import { closeSync, openSync, readSync } from "node:fs"

const ELF_MAGIC = Buffer.from([0x7f, 0x45, 0x4c, 0x46])
const ELFCLASS64 = 2
const ELFDATA2LSB = 1
const SHT_DYNAMIC = 6
const SHT_GNU_VERNEED = 0x6ffffffe
const DT_NULL = 0n
const DT_NEEDED = 1n
const SECTION_HEADER_BYTES = 64
const DYNAMIC_ENTRY_BYTES = 16
const MACHINES = { 0x3e: "x86_64", 0xb7: "aarch64" }

function readAt(fd, position, length) {
  const buffer = Buffer.alloc(length)
  let read = 0
  while (read < length) {
    const count = readSync(fd, buffer, read, length - read, position + read)
    if (count === 0) throw new Error(`ends at ${position + read}, before ${length} bytes`)
    read += count
  }
  return buffer
}

function cString(buffer, offset) {
  if (offset >= buffer.length)
    throw new Error(`has a string offset ${offset} out of range`)
  const end = buffer.indexOf(0, offset)
  if (end < 0) throw new Error(`has an unterminated string at ${offset}`)
  return buffer.toString("latin1", offset, end)
}

export function isElf(path) {
  const fd = openSync(path, "r")
  try {
    const head = Buffer.alloc(4)
    return readSync(fd, head, 0, 4, 0) === 4 && head.equals(ELF_MAGIC)
  } finally {
    closeSync(fd)
  }
}

function sectionHeaders(fd, header) {
  const offset = Number(header.readBigUInt64LE(0x28))
  const size = header.readUInt16LE(0x3a)
  const count = header.readUInt16LE(0x3c)
  if (count === 0 || size !== SECTION_HEADER_BYTES)
    throw new Error("has no section headers to read its requirements from")
  const table = readAt(fd, offset, count * SECTION_HEADER_BYTES)
  return Array.from({ length: count }, (_, index) => {
    const at = index * SECTION_HEADER_BYTES
    return {
      type: table.readUInt32LE(at + 4),
      offset: Number(table.readBigUInt64LE(at + 24)),
      size: Number(table.readBigUInt64LE(at + 32)),
      link: table.readUInt32LE(at + 40),
      info: table.readUInt32LE(at + 44),
    }
  })
}

function neededLibraries(entries, strings) {
  const needed = []
  for (
    let at = 0;
    at + DYNAMIC_ENTRY_BYTES <= entries.length;
    at += DYNAMIC_ENTRY_BYTES
  ) {
    const tag = entries.readBigInt64LE(at)
    if (tag === DT_NULL) break
    if (tag === DT_NEEDED)
      needed.push(cString(strings, Number(entries.readBigUInt64LE(at + 8))))
  }
  return needed
}

function requiredVersions(records, strings, entryCount, versions) {
  let at = 0
  for (let entry = 0; entry < entryCount; entry += 1) {
    const count = records.readUInt16LE(at + 2)
    const file = cString(strings, records.readUInt32LE(at + 4))
    if (!Object.hasOwn(versions, file)) versions[file] = []
    const names = versions[file]
    let auxiliary = at + records.readUInt32LE(at + 8)
    for (let index = 0; index < count; index += 1) {
      names.push(cString(strings, records.readUInt32LE(auxiliary + 8)))
      const next = records.readUInt32LE(auxiliary + 12)
      if (next === 0) break
      auxiliary += next
    }
    const next = records.readUInt32LE(at + 12)
    if (next === 0) break
    at += next
  }
}

export function elfRequirements(path) {
  const fd = openSync(path, "r")
  try {
    const header = readAt(fd, 0, 64)
    if (!header.subarray(0, 4).equals(ELF_MAGIC)) throw new Error("is not an ELF file")
    if (header[4] !== ELFCLASS64 || header[5] !== ELFDATA2LSB)
      throw new Error("is not 64-bit little-endian ELF")
    const code = header.readUInt16LE(0x12)
    const machine = Object.hasOwn(MACHINES, code) ? MACHINES[code] : `machine-${code}`
    const sections = sectionHeaders(fd, header)
    const contents = (section) => readAt(fd, section.offset, section.size)
    const linkedStrings = (section) => {
      const strings = sections[section.link]
      if (!strings) throw new Error(`names a missing string table ${section.link}`)
      return contents(strings)
    }
    const needed = sections
      .filter(({ type }) => type === SHT_DYNAMIC)
      .flatMap((section) => neededLibraries(contents(section), linkedStrings(section)))
    const versions = {}
    for (const section of sections.filter(({ type }) => type === SHT_GNU_VERNEED))
      requiredVersions(contents(section), linkedStrings(section), section.info, versions)
    for (const names of Object.values(versions)) names.sort(compareVersionNames)
    return { machine, needed, versions }
  } catch (failure) {
    throw new Error(`${path} ${failure.message}`, { cause: failure })
  } finally {
    closeSync(fd)
  }
}

export function parseVersion(text) {
  if (!/^\d+(\.\d+)*$/.test(text)) throw new Error(`${text} is not a dotted version`)
  return text.split(".").map(Number)
}

export function compareVersions(left, right) {
  const a = parseVersion(left)
  const b = parseVersion(right)
  for (let index = 0; index < Math.max(a.length, b.length); index += 1) {
    const difference = (a[index] ?? 0) - (b[index] ?? 0)
    if (difference !== 0) return difference
  }
  return 0
}

function splitVersionName(name) {
  const match = /^([A-Z_]+?)_(\d+(?:\.\d+)*)$/.exec(name)
  return match ? [match[1], match[2]] : [name, undefined]
}

function compareVersionNames(left, right) {
  const [prefixA, versionA] = splitVersionName(left)
  const [prefixB, versionB] = splitVersionName(right)
  if (prefixA === prefixB && versionA && versionB)
    return compareVersions(versionA, versionB)
  return left < right ? -1 : left > right ? 1 : 0
}

export function newestRequired(requirements, family) {
  let newest
  for (const { versions } of requirements)
    for (const names of Object.values(versions))
      for (const name of names) {
        const [prefix, version] = splitVersionName(name)
        if (prefix !== family || !version) continue
        if (!newest || compareVersions(version, newest) > 0) newest = version
      }
  return newest
}
