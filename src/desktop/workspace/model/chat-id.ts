const uuid = "[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}"

export const chatIdsIn = new RegExp(uuid, "gi")

export const isChatId = (text: string): boolean => wholeId.test(text)

const wholeId = new RegExp(`^${uuid}$`, "i")

export const answeredThreadId = new RegExp(`threadId\\\\?"\\s*:\\s*\\\\?"(${uuid})`, "i")
