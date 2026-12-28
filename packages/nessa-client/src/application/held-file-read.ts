export const HELD_FILE_RANGE_BYTES = 32_768

export const HELD_FILE_BUSY_RETRY_DELAYS_MS: readonly number[] = Object.freeze([
  250, 500, 1000,
])
