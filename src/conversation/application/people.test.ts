import { expect, it, vi } from "vitest"
import { createPeople, peopleKept } from "./people"

it("[CHATVIEW-042|test|asked-once] asks for a person once, and again after it failed", async () => {
  const read = vi
    .fn()
    .mockRejectedValueOnce(new Error("away"))
    .mockResolvedValue({ complete: true, names: ["Mia Chen"] })
  const people = createPeople(read)
  await expect(people("1")).rejects.toThrow("away")
  expect(await people("1")).toEqual({ complete: true, names: ["Mia Chen"] })
  await people("1")
  expect(read).toHaveBeenCalledTimes(2)
  for (let each = 0; each < peopleKept; each++) await people(`other ${each}`)
  read.mockClear()
  await people("1")
  expect(read).toHaveBeenCalledTimes(1)
})
