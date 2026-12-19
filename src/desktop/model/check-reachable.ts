export interface ReachableSpec<State, Action = string> {
  readonly initial: State
  readonly actions: readonly Action[] | ((state: State) => readonly Action[])
  readonly step: (state: State, action: Action) => State | undefined
  readonly key?: (state: State) => string
  readonly maxStates?: number
  readonly maxDepth?: number
}

export interface ReachableNode<State, Action = string> {
  readonly state: State
  readonly path: readonly Action[]
  readonly depth: number
}

export interface ReachableResult<State, Action = string> {
  readonly states: readonly ReachableNode<State, Action>[]
  readonly visited: number
  readonly truncated: boolean
}

export interface Invariant<State, Action = string> {
  readonly name: string
  readonly check: (state: State, path: readonly Action[]) => boolean
}

export interface InvariantViolation<State, Action = string> {
  readonly invariant: string
  readonly state: State
  readonly path: readonly Action[]
  readonly depth: number
}

export interface CheckReachableSpec<State, Action = string> extends ReachableSpec<
  State,
  Action
> {
  readonly invariants: readonly Invariant<State, Action>[]
}

export interface CheckReachableResult<State, Action = string> {
  readonly ok: boolean
  readonly visited: number
  readonly truncated: boolean
  readonly violation?: InvariantViolation<State, Action>
}

const DEFAULT_MAX_STATES = 10_000

function defaultKey<State>(state: State): string {
  return JSON.stringify(state)
}

function resolveActions<State, Action>(
  actions: ReachableSpec<State, Action>["actions"],
  state: State,
): readonly Action[] {
  return typeof actions === "function" ? actions(state) : actions
}

function firstViolation<State, Action>(
  invariants: readonly Invariant<State, Action>[],
  node: ReachableNode<State, Action>,
): InvariantViolation<State, Action> | undefined {
  for (const invariant of invariants) {
    if (!invariant.check(node.state, node.path)) {
      return {
        invariant: invariant.name,
        state: node.state,
        path: node.path,
        depth: node.depth,
      }
    }
  }
  return undefined
}

export function reachableStates<State, Action = string>(
  spec: ReachableSpec<State, Action>,
): ReachableResult<State, Action> {
  const keyOf = spec.key ?? defaultKey
  const maxStates = spec.maxStates ?? DEFAULT_MAX_STATES
  const maxDepth = spec.maxDepth ?? Number.POSITIVE_INFINITY
  const initialNode: ReachableNode<State, Action> = {
    state: spec.initial,
    path: [],
    depth: 0,
  }
  const seen = new Set<string>([keyOf(spec.initial)])
  const states: ReachableNode<State, Action>[] = [initialNode]
  let truncated = false
  let head = 0

  while (head < states.length) {
    const current = states[head]
    head += 1
    if (current === undefined) break
    if (current.depth >= maxDepth) {
      if (resolveActions(spec.actions, current.state).length > 0) {
        truncated = true
      }
      continue
    }
    for (const action of resolveActions(spec.actions, current.state)) {
      const next = spec.step(current.state, action)
      if (next === undefined) continue
      const nextKey = keyOf(next)
      if (seen.has(nextKey)) continue
      if (states.length >= maxStates) {
        truncated = true
        return { states, visited: states.length, truncated }
      }
      seen.add(nextKey)
      states.push({
        state: next,
        path: [...current.path, action],
        depth: current.depth + 1,
      })
    }
  }

  return { states, visited: states.length, truncated }
}

export function checkReachable<State, Action = string>(
  spec: CheckReachableSpec<State, Action>,
): CheckReachableResult<State, Action> {
  const keyOf = spec.key ?? defaultKey
  const maxStates = spec.maxStates ?? DEFAULT_MAX_STATES
  const maxDepth = spec.maxDepth ?? Number.POSITIVE_INFINITY
  const initialNode: ReachableNode<State, Action> = {
    state: spec.initial,
    path: [],
    depth: 0,
  }
  const initialViolation = firstViolation(spec.invariants, initialNode)
  if (initialViolation !== undefined) {
    return {
      ok: false,
      visited: 1,
      truncated: false,
      violation: initialViolation,
    }
  }

  const seen = new Set<string>([keyOf(spec.initial)])
  const queue: ReachableNode<State, Action>[] = [initialNode]
  let truncated = false
  let head = 0

  while (head < queue.length) {
    const current = queue[head]
    head += 1
    if (current === undefined) break
    if (current.depth >= maxDepth) {
      if (resolveActions(spec.actions, current.state).length > 0) {
        truncated = true
      }
      continue
    }
    for (const action of resolveActions(spec.actions, current.state)) {
      const next = spec.step(current.state, action)
      if (next === undefined) continue
      const nextKey = keyOf(next)
      if (seen.has(nextKey)) continue
      if (queue.length >= maxStates) {
        truncated = true
        return { ok: true, visited: queue.length, truncated }
      }
      const nextNode: ReachableNode<State, Action> = {
        state: next,
        path: [...current.path, action],
        depth: current.depth + 1,
      }
      seen.add(nextKey)
      queue.push(nextNode)
      const violation = firstViolation(spec.invariants, nextNode)
      if (violation !== undefined) {
        return {
          ok: false,
          visited: queue.length,
          truncated: false,
          violation,
        }
      }
    }
  }

  return { ok: true, visited: queue.length, truncated }
}
