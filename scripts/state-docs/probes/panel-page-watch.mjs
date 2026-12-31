const document = "host-panel-page-watch"
const probe = (name, expectedRules, from, to) => ({
  document,
  name,
  expectedRules,
  mutate: (spec) => spec.replace(from, to),
})

export const probes = [
  probe(
    "Draw the page without telling the host",
    ["NoPageHangsUnwatched"],
    /page' = "asked" \/\\ before' = text\n.*"draw".*\n/,
    `page' = "live" /\\ before' = text /\\ sent' = sent\n`,
  ),
  probe(
    "Stop watching for any page that is gone",
    ["NoPageHangsUnwatched"],
    "IF watch = [window |-> m.window, mount |-> m.n]",
    "IF watch # Unwatched",
  ),
  probe(
    "Take the word of the window that was replaced",
    ["NoPageHangsUnwatched"],
    "IF watch = [window |-> m.window, mount |-> m.n]",
    "IF watch.mount = m.n",
  ),
  probe(
    "Draw a page that stopped answering again by itself",
    ["AStoppedPageWaits"],
    "owed = 0 /\\ ~stopped /\\ mount",
    "owed = 0 /\\ (~stopped \\/ (text = 0 /\\ sent = {})) /\\ mount",
  ),
  probe(
    "Tell the host about the page and leave out the words",
    ["WordsAreSafeBeforeThePage"],
    'Says("draw", mount + 1, text)',
    'Says("draw", mount + 1, 0)',
  ),
  probe(
    "Open the new window without the typed words",
    ["WordsTheHostHasComeBack"],
    "text' = 0 /\\ owed' = held",
    "text' = 0 /\\ owed' = 0",
  ),
  probe(
    "Forget the words as soon as a new window asks for them",
    ["WordsNotPutBackAreStillHeld"],
    /missed' = 0\n  \/\\ UNCHANGED <<held, sent>>/,
    "missed' = 0 /\\ held' = 0\n  /\\ UNCHANGED sent",
  ),
  probe(
    "Take words the replaced window still had under way",
    ["WordsTheHostHasComeBack"],
    "IF m.window = window /\\ open /\\ m.text > floor",
    "IF m.text > floor",
  ),
  probe(
    "Take words that come after the page has left",
    ["NoOldWordsAreHeld"],
    "/\\ open /\\ m.text > floor",
    "/\\ open",
  ),
  probe(
    "Never hear that the words are back",
    ["NoOldWordsAreHeld"],
    'sent\' = sent \\cup {Says("back", 0, 0)}',
    "sent' = sent",
  ),
  probe(
    "Take a page down without telling the host",
    ["NothingIsWatchedForNothing", "NoOldWordsAreHeld"],
    'sent\' = sent \\cup {Says("gone", mount, text)}',
    "sent' = sent",
  ),
]
