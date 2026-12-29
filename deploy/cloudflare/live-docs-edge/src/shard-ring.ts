const FNV_OFFSET_BASIS = 0xcbf29ce484222325n
const FNV_PRIME = 0x00000100000001b3n
const JUMP_MULTIPLIER = 2862933555777941757n
const TWO_POW_31 = 2147483648
const encoder = new TextEncoder()

export function fnv1a64(input: string): bigint {
  const bytes = encoder.encode(input)
  let hash = FNV_OFFSET_BASIS
  for (let i = 0; i < bytes.length; i += 1) {
    hash ^= BigInt(bytes[i]!)
    hash = BigInt.asUintN(64, hash * FNV_PRIME)
  }
  return hash
}

export function jumpConsistentHash(
  keyInput: bigint,
  numBuckets: number,
): number | undefined {
  if (!Number.isInteger(numBuckets) || numBuckets <= 0) {
    return undefined
  }
  let key = BigInt.asUintN(64, keyInput)
  let b = -1
  let j = 0
  while (j < numBuckets) {
    b = j
    key = BigInt.asUintN(64, key * JUMP_MULTIPLIER + 1n)
    const denom = Number((key >> 33n) + 1n)
    j = Math.trunc(((b + 1) * TWO_POW_31) / denom)
  }
  return b
}

export function docWorkerFor(
  docId: string,
  shardCount: number,
): number | undefined {
  return jumpConsistentHash(fnv1a64(docId), shardCount)
}

export function cellForOrg(
  organizationId: string,
  sharedCells: readonly string[],
  dedicatedCells: Readonly<Record<string, string>>,
): string | undefined {
  if (Object.hasOwn(dedicatedCells, organizationId)) {
    return dedicatedCells[organizationId]
  }
  const index = docWorkerFor(organizationId, sharedCells.length)
  return index === undefined ? undefined : sharedCells[index]
}
