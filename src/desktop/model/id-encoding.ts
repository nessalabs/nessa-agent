function unreserved(unit: number): boolean {
  return (
    (unit >= 0x30 && unit <= 0x39) ||
    (unit >= 0x41 && unit <= 0x5a) ||
    (unit >= 0x61 && unit <= 0x7a) ||
    unit === 0x2d ||
    unit === 0x2e ||
    unit === 0x5f ||
    unit === 0x7e
  )
}

const escapeDigits = /^[0-9A-F]{4}$/

export function encodeId(id: string): string {
  let encoded = ""
  for (let at = 0; at < id.length; at++) {
    const unit = id.charCodeAt(at)
    encoded += unreserved(unit)
      ? id[at]
      : `%${unit.toString(16).toUpperCase().padStart(4, "0")}`
  }
  return encoded
}

export function decodeId(encoded: string): string | null {
  let id = ""
  for (let at = 0; at < encoded.length;) {
    const unit = encoded.charCodeAt(at)
    if (unreserved(unit)) {
      id += encoded[at]
      at += 1
      continue
    }
    if (encoded[at] !== "%") return null
    const digits = encoded.slice(at + 1, at + 5)
    if (!escapeDigits.test(digits)) return null
    const escaped = Number.parseInt(digits, 16)
    if (unreserved(escaped)) return null
    id += String.fromCharCode(escaped)
    at += 5
  }
  return id
}
