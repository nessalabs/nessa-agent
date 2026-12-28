export type PicturePacket =
  | { readonly kind: "how"; readonly bytes: Uint8Array<ArrayBuffer> }
  | { readonly kind: "whole"; readonly bytes: Uint8Array<ArrayBuffer> }
  | { readonly kind: "changed"; readonly bytes: Uint8Array<ArrayBuffer> }
  | { readonly kind: "still"; readonly bytes: Uint8Array<ArrayBuffer> }

const kinds: ReadonlyMap<number, PicturePacket["kind"]> = new Map([
  [1, "how"],
  [2, "whole"],
  [3, "changed"],
  [4, "still"],
])

export function picturePacket(
  packet: Uint8Array<ArrayBuffer>,
): PicturePacket | undefined {
  const kind = kinds.get(packet[0] ?? 0)
  return kind && { kind, bytes: packet.subarray(1) }
}

const hex = (byte: number) => byte.toString(16).padStart(2, "0")

export function codecOf(how: Uint8Array): string | undefined {
  const [version, profile, constraints, level] = how
  if (
    version !== 1 ||
    profile === undefined ||
    constraints === undefined ||
    level === undefined
  )
    return undefined
  return `avc1.${hex(profile)}${hex(constraints)}${hex(level)}`
}
