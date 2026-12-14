const uuid = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"

/**
 * Every chat id in a text, as the gateway writes one: a UUID. The one pattern
 * the window finds chats by, in an agent's words, a line of its own or a
 * tool's answer. `matchAll` copies it, so sharing it holds no position.
 */
export const chatIdsIn = new RegExp(uuid, "gi")

/** Whether `text` is one chat id and nothing else. */
export const isChatId = (text: string): boolean => wholeId.test(text)

const wholeId = new RegExp(`^${uuid}$`, "i")

/** `"threadId": "<id>"` in an answer, bare or quoted inside a harness's wrapping. */
export const answeredThreadId = new RegExp(`threadId\\\\?"\\s*:\\s*\\\\?"(${uuid})`, "i")
