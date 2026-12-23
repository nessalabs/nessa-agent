export interface PagePort {
  post(message: unknown): void
  listen(handler: (message: unknown) => void): void
}
