import { expect, it, vi } from "vitest"
import { chatLooks } from "./chat-looks"

it("looks one at a time, and once more after it for all who asked meanwhile", async () => {
  const answers: ((has: boolean) => void)[] = []
  const find = vi.fn(() => new Promise<boolean>((tell) => answers.push(tell)))
  const chat = chatLooks(find, (has) => has)("chat")
  const heard = vi.fn()
  chat.subscribe(heard)
  const [second, third] = [chat.look(), chat.look()]
  expect(find).toHaveBeenCalledTimes(1)
  answers[0]?.(false)
  await vi.waitFor(() => expect(find).toHaveBeenCalledTimes(2))
  answers[1]?.(true)
  expect(await Promise.all([second, third])).toEqual([true, true])
  expect(chat.snapshot()).toBe(true)
  expect(heard).toHaveBeenCalledTimes(1)
})
