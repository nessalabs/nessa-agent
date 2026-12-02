const MACHINE_CODES = { x86_64: 0x3e, aarch64: 0xb7 }

export function elfBytes({ machine = "x86_64", needed = [], versions = {} } = {}) {
  const strings = ["\0"]
  const offsets = new Map()
  const intern = (text) => {
    if (!offsets.has(text)) {
      offsets.set(text, strings.join("").length)
      strings.push(`${text}\0`)
    }
    return offsets.get(text)
  }
  const neededOffsets = needed.map(intern)
  const libraries = Object.entries(versions).map(([file, names]) => ({
    file: intern(file),
    names: names.map(intern),
  }))
  const dynstr = Buffer.from(strings.join(""), "latin1")

  const dynamic = Buffer.alloc((neededOffsets.length + 1) * 16)
  neededOffsets.forEach((offset, index) => {
    dynamic.writeBigInt64LE(1n, index * 16)
    dynamic.writeBigUInt64LE(BigInt(offset), index * 16 + 8)
  })

  const records = []
  libraries.forEach(({ file, names }, index) => {
    const entry = Buffer.alloc(16)
    entry.writeUInt16LE(1, 0)
    entry.writeUInt16LE(names.length, 2)
    entry.writeUInt32LE(file, 4)
    entry.writeUInt32LE(16, 8)
    entry.writeUInt32LE(index === libraries.length - 1 ? 0 : 16 + 16 * names.length, 12)
    records.push(entry)
    names.forEach((name, position) => {
      const auxiliary = Buffer.alloc(16)
      auxiliary.writeUInt16LE(position + 2, 6)
      auxiliary.writeUInt32LE(name, 8)
      auxiliary.writeUInt32LE(position === names.length - 1 ? 0 : 16, 12)
      records.push(auxiliary)
    })
  })
  const verneed = Buffer.concat(records)

  const dynstrOffset = 64
  const dynamicOffset = dynstrOffset + dynstr.length
  const verneedOffset = dynamicOffset + dynamic.length
  const sectionOffset = verneedOffset + verneed.length
  const section = (type, offset, size, link = 0, info = 0) => {
    const header = Buffer.alloc(64)
    header.writeUInt32LE(type, 4)
    header.writeBigUInt64LE(BigInt(offset), 24)
    header.writeBigUInt64LE(BigInt(size), 32)
    header.writeUInt32LE(link, 40)
    header.writeUInt32LE(info, 44)
    return header
  }
  const sections = [
    Buffer.alloc(64),
    section(3, dynstrOffset, dynstr.length),
    section(6, dynamicOffset, dynamic.length, 1),
    section(0x6ffffffe, verneedOffset, verneed.length, 1, libraries.length),
  ]

  const header = Buffer.alloc(64)
  Buffer.from([0x7f, 0x45, 0x4c, 0x46, 2, 1, 1]).copy(header)
  header.writeUInt16LE(3, 0x10)
  header.writeUInt16LE(MACHINE_CODES[machine], 0x12)
  header.writeUInt32LE(1, 0x14)
  header.writeBigUInt64LE(BigInt(sectionOffset), 0x28)
  header.writeUInt16LE(64, 0x34)
  header.writeUInt16LE(64, 0x3a)
  header.writeUInt16LE(sections.length, 0x3c)
  return Buffer.concat([header, dynstr, dynamic, verneed, ...sections])
}
