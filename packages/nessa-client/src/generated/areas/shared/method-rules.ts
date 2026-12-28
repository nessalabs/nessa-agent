/* eslint-disable */
/* Generated from protocol/product/method-facts.json. Do not edit. */
/** What a caller may do about a method when its answer is lost. */
export interface ProductMethodRule {
  readonly changes: boolean
  readonly repeat: "safe" | "remembered" | "once"
  /** Whether the change carries the id of its call. An id that names an earlier request stays in the params. */
  readonly requestId: boolean
  /** The codes this method adds to the ones any method may be refused with. Missing when they are not listed yet. */
  readonly errors?: readonly string[]
  /** How long the gateway may work on it. Missing when that is the ordinary time. */
  readonly answeredWithin?: ProductTimeLimit
}

/** A time that holds for every call, only for a call that has one of the params in "with", or on top of the seconds a param says. */
export interface ProductTimeLimit {
  readonly ms: number
  readonly with?: readonly string[]
  readonly plusSeconds?: string
}

/** The time the gateway has for a method that names none, and how much longer than the gateway a client waits. */
export const productTimeLimits = { ordinaryMs: 25000, travelMs: 5000 } as const
