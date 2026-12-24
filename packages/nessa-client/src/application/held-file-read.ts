export const HELD_FILE_RANGE_BYTES = 32_768

/**
 * How long `attachments.fetch` waits before asking for the same range again
 * after the gateway answered `temporarily_unavailable` (its read slots were
 * taken): one wait per retry, so at most this many retries of any one range,
 * after which the fetch fails as `temporarily_unavailable`. A range that is
 * answered starts the count again for the next one.
 */
export const HELD_FILE_BUSY_RETRY_DELAYS_MS: readonly number[] = Object.freeze([
  250, 500, 1000,
])
