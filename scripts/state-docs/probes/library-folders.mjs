const folders = "gateway-library-folders"
const placement = "gateway-library-placement"

function replaceOnce(spec, before, after) {
  const first = spec.indexOf(before)
  if (first < 0 || spec.indexOf(before, first + before.length) >= 0)
    throw new Error(`The expected unique library-folders text was not found: ${before}`)
  return spec.slice(0, first) + after + spec.slice(first + before.length)
}

const probe = (document, name, expectedRules, before, after) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => replaceOnce(spec, before, after),
})

export const probes = [
  probe(
    folders,
    "Carry out what a window saw to be possible without deciding again",
    ["NoLoop", "NothingLost"],
    "FitsNow(what, to) == Fits(what, to)",
    'FitsNow(what, to) == IF what \\in Folders THEN up[what] # "gone" ELSE TRUE',
  ),
  probe(
    folders,
    "Look only for the folder itself and not for what it holds",
    ["NoLoop"],
    "FALSE ELSE to = f \\/ up[to] = f",
    "FALSE ELSE to = f",
  ),
  probe(
    folders,
    "Leave what a deleted folder held where it was",
    ["NothingLost"],
    "Emptied(f, inside) == IF inside = f THEN up[f] ELSE inside",
    "Emptied(f, inside) == inside",
  ),
  probe(
    placement,
    "Carry a request out again when it is sent again",
    ["OncePerRequest"],
    "Known(r) == kept[r] # Nothing",
    "Known(r) == FALSE",
  ),
  probe(
    placement,
    "Show whatever arrives last",
    ["WindowsAgree"],
    "Newer(message, w) == message[2] > shown[w][2]",
    "Newer(message, w) == TRUE",
  ),
]
