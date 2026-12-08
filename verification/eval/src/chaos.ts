import type {
  Capability,
  ChaosProfile,
  FaultKind,
  FaultSchedule,
  ProfileName,
  Random,
} from "./api.ts"

export function seededRandom(seed: number): Random {
  let state = seed >>> 0
  const next = () => {
    state = (state + 0x6d2b79f5) >>> 0
    let mixed = state
    mixed = Math.imul(mixed ^ (mixed >>> 15), mixed | 1)
    mixed ^= mixed + Math.imul(mixed ^ (mixed >>> 7), mixed | 61)
    return ((mixed ^ (mixed >>> 14)) >>> 0) / 4294967296
  }
  return {
    next,
    int: (maxExclusive) => Math.floor(next() * maxExclusive),
    pick: (items) => {
      if (items.length === 0) throw new Error("pick from no items")
      return items[Math.floor(next() * items.length)]
    },
  }
}

const RATES: Readonly<Record<ProfileName, number>> = {
  quiet: 0,
  default: 0.1,
  brutal: 0.3,
}

export function stepSeed(seed: number, step: number, salt: number): number {
  return (
    (Math.imul(seed >>> 0, 2246822519) ^ Math.imul(step + 1, 3266489917) ^ salt) >>> 0
  )
}

const SCHEDULE_SALT = 0
export const FAULT_SALT = 1
export const ACTION_SALT = 2

function profile(name: ProfileName): ChaosProfile {
  return {
    name,
    schedule(seed): FaultSchedule {
      return {
        seed,
        draw(step: number, allowed: readonly FaultKind[]) {
          if (allowed.length === 0 || RATES[name] === 0) return undefined
          const random = seededRandom(stepSeed(seed, step, SCHEDULE_SALT))
          if (random.next() >= RATES[name]) return undefined
          return random.pick(allowed)
        },
      }
    },
  }
}

export const chaos = {
  quiet: () => profile("quiet"),
  default: () => profile("default"),
  brutal: () => profile("brutal"),
  named: (name: ProfileName) => profile(name),
}

export const faultCapability: Readonly<Record<FaultKind, Capability>> = {
  kill: "fault.kill",
  restart: "fault.kill",
  agentCrash: "fault.agent",
  agentHang: "fault.agent",
  jitter: "clock.jitter",
  proxyDelay: "fault.proxy",
  proxyStall: "fault.proxy",
  proxyDrop: "fault.proxy",
  slowStore: "fault.slowStore",
  partition: "fault.partition",
  clockWarp: "clock.warp.monotonic",
}
