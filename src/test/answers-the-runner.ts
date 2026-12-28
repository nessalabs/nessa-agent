import { afterEach } from "vitest"

const nextTurn = setImmediate

export function answersTheRunnerBetweenTests() {
  afterEach(() => new Promise<void>((done) => void nextTurn(done)))
}
