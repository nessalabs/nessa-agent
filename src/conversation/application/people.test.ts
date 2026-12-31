import { expect, it, vi } from "vitest"
import { createPeople, peopleKept } from "./people"

const mia = { complete: true, names: ["Mia Chen"] }
const nobody = { complete: true, names: [] }

it("[CHATVIEW-042|test|asked-again] asks Contacts for every card, and once for cards shown together", async () => {
  const read = vi.fn().mockResolvedValueOnce(mia).mockResolvedValueOnce(nobody)
  const people = createPeople(read)
  expect(people.last("1")).toBeUndefined()
  expect(await Promise.all([people.ask("1"), people.ask("1")])).toEqual([mia, mia])
  expect(read).toHaveBeenCalledTimes(1)
  expect(people.last("1")).toEqual(mia)
  expect(await people.ask("1")).toEqual(nobody)
  expect(people.last("1")).toEqual(nobody)
})

it("[CHATVIEW-042|test|asked-again] forgets a person Contacts no longer tells, and the ones asked longest ago", async () => {
  const read = vi.fn().mockResolvedValue(mia)
  const people = createPeople(read)
  await people.ask("1")
  read.mockRejectedValueOnce(new Error("away"))
  await expect(people.ask("1")).rejects.toThrow("away")
  expect(people.last("1")).toBeUndefined()
  await people.ask("1")
  for (let each = 0; each < peopleKept; each++) await people.ask(`other ${each}`)
  expect(people.last("1")).toBeUndefined()
  expect(people.last("other 0")).toEqual(mia)
})
