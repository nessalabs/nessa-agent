export interface Clock {
  after(ms: number, elapsed: () => void): () => void
}
