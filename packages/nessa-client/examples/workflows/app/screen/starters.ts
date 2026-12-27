import { starters, type Starter } from "../model/starters"
import { button, icon, make } from "./make"

function picture({ byItself, steps }: Starter): HTMLElement {
  const drawn = [
    make("i", { className: "start" }, icon(byItself ? "clock" : "start")),
    ...steps.flatMap((kind) => [make("s"), make("i", { className: kind }, icon(kind))]),
  ]
  const made = make("span", { className: "drawn" }, ...drawn)
  made.setAttribute("aria-hidden", "true")
  return made
}

export function startersPart(pick: (words: string) => void): HTMLElement {
  return make(
    "section",
    { className: "starters", label: "Examples" },
    make("h2", {}, "Or start from one of these"),
    make(
      "div",
      {},
      ...starters.map((starter) => {
        const made = button("", () => pick(starter.words), "")
        made.append(
          picture(starter),
          make("b", {}, starter.name),
          make("small", {}, starter.line),
        )
        return made
      }),
    ),
  )
}
