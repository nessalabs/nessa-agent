export function monotonicWallClock(
  wall: () => number = () => Date.now(),
  monotonic: () => number = () => performance.now(),
): () => number {
  const origin = wall() - monotonic()
  return () => origin + monotonic()
}
