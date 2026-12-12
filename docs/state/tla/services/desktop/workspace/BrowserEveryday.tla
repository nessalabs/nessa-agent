---- MODULE BrowserEveryday ----
\* Everyday use of the in-app browser, on top of the kept profile.
\* Three owners are followed one at a time. `mode` is chosen in the
\* initial state and never changes, so each owner fits the checker bound.
\* They do not interleave; the page says what that leaves out.
\*
\*   - history: the desktop tab. Restart saves each tab's back/forward
\*     stack and cursor, and restores that tab's own stack.
\*   - downloads: the downloads list. A finished download is listed once.
\*     A failed download is not listed as saved.
\*   - permissions: the per-site prompt memory. An answer binds only the
\*     site that was asked, and that site is not asked again.
\* The flags below are the probes' seams. Each is TRUE here.
EXTENDS Naturals

CONSTANTS MaxVisit

VARIABLES mode, t1len, t1pos, t2len, t2pos, front,
          s1len, s1pos, s2len, s2pos, phase,
          slot, listed,
          ansA, ansB, everA, everB, prompt, copied

vars == <<mode, t1len, t1pos, t2len, t2pos, front,
          s1len, s1pos, s2len, s2pos, phase,
          slot, listed,
          ansA, ansB, everA, everB, prompt, copied>>

RestoreKeepsEntries == TRUE
RestoreKeepsTabsApart == TRUE
ListOnce == TRUE
FailedStaysUnlisted == TRUE
AnswerStaysOnSite == TRUE
AnswerIsRemembered == TRUE

Modes == {"history", "download", "permission"}
Phases == {"browsing", "suspended", "restored"}
Slots == {"empty", "going", "saved", "failed"}
Answers == {"unset", "allow", "deny"}
Prompts == {"none", "a", "b"}

TypeOK ==
  /\ mode \in Modes /\ phase \in Phases /\ front \in {1, 2}
  /\ t1len \in 1..MaxVisit /\ t1pos \in 1..t1len
  /\ t2len \in 1..MaxVisit /\ t2pos \in 1..t2len
  /\ s1len \in 0..MaxVisit /\ s1pos \in 0..MaxVisit
  /\ s2len \in 0..MaxVisit /\ s2pos \in 0..MaxVisit
  /\ (s1len = 0) = (s1pos = 0)
  /\ (s2len = 0) = (s2pos = 0)
  /\ s1len > 0 => s1pos \in 1..s1len
  /\ s2len > 0 => s2pos \in 1..s2len
  /\ slot \in Slots /\ listed \in 0..2
  /\ ansA \in Answers /\ ansB \in Answers
  /\ everA \in Answers /\ everB \in Answers
  /\ prompt \in Prompts /\ copied \in BOOLEAN

Rest == <<slot, listed, ansA, ansB, everA, everB, prompt, copied>>
Hist == <<t1len, t1pos, t2len, t2pos, front, s1len, s1pos, s2len, s2pos, phase>>

Init ==
  /\ mode \in Modes
  /\ t1len = 1 /\ t1pos = 1 /\ t2len = 1 /\ t2pos = 1 /\ front = 1
  /\ s1len = 0 /\ s1pos = 0 /\ s2len = 0 /\ s2pos = 0 /\ phase = "browsing"
  /\ slot = "empty" /\ listed = 0
  /\ ansA = "unset" /\ ansB = "unset"
  /\ everA = "unset" /\ everB = "unset"
  /\ prompt = "none" /\ copied = FALSE

Visit ==
  /\ mode = "history" /\ phase = "browsing"
  /\ IF front = 1
     THEN /\ t1pos < MaxVisit
          /\ t1len' = t1pos + 1 /\ t1pos' = t1pos + 1
          /\ UNCHANGED <<t2len, t2pos>>
     ELSE /\ t2pos < MaxVisit
          /\ t2len' = t2pos + 1 /\ t2pos' = t2pos + 1
          /\ UNCHANGED <<t1len, t1pos>>
  /\ UNCHANGED <<mode, front, s1len, s1pos, s2len, s2pos, phase>>
  /\ UNCHANGED Rest

Back ==
  /\ mode = "history" /\ phase = "browsing"
  /\ IF front = 1
     THEN /\ t1pos > 1 /\ t1pos' = t1pos - 1 /\ UNCHANGED t1len
          /\ UNCHANGED <<t2len, t2pos>>
     ELSE /\ t2pos > 1 /\ t2pos' = t2pos - 1 /\ UNCHANGED t2len
          /\ UNCHANGED <<t1len, t1pos>>
  /\ UNCHANGED <<mode, front, s1len, s1pos, s2len, s2pos, phase>>
  /\ UNCHANGED Rest

Forward ==
  /\ mode = "history" /\ phase = "browsing"
  /\ IF front = 1
     THEN /\ t1pos < t1len /\ t1pos' = t1pos + 1 /\ UNCHANGED t1len
          /\ UNCHANGED <<t2len, t2pos>>
     ELSE /\ t2pos < t2len /\ t2pos' = t2pos + 1 /\ UNCHANGED t2len
          /\ UNCHANGED <<t1len, t1pos>>
  /\ UNCHANGED <<mode, front, s1len, s1pos, s2len, s2pos, phase>>
  /\ UNCHANGED Rest

Switch ==
  /\ mode = "history" /\ phase = "browsing"
  /\ front' = IF front = 1 THEN 2 ELSE 1
  /\ UNCHANGED <<mode, t1len, t1pos, t2len, t2pos, s1len, s1pos, s2len, s2pos, phase>>
  /\ UNCHANGED Rest

Suspend ==
  /\ mode = "history" /\ phase = "browsing"
  /\ phase' = "suspended"
  /\ s1len' = t1len /\ s1pos' = t1pos
  /\ s2len' = t2len /\ s2pos' = t2pos
  /\ UNCHANGED <<mode, t1len, t1pos, t2len, t2pos, front>>
  /\ UNCHANGED Rest

Restore ==
  /\ mode = "history" /\ phase = "suspended"
  /\ phase' = "restored"
  /\ IF RestoreKeepsEntries
     THEN IF RestoreKeepsTabsApart
          THEN /\ t1len' = s1len /\ t1pos' = s1pos
               /\ t2len' = s2len /\ t2pos' = s2pos
          ELSE /\ t1len' = s1len /\ t1pos' = s1pos
               /\ t2len' = s1len /\ t2pos' = s1pos
     ELSE /\ t1len' = 1 /\ t1pos' = 1
          /\ t2len' = 1 /\ t2pos' = 1
  /\ UNCHANGED <<mode, front, s1len, s1pos, s2len, s2pos>>
  /\ UNCHANGED Rest

StartDownload ==
  /\ mode = "download" /\ slot = "empty"
  /\ slot' = "going"
  /\ UNCHANGED <<mode, listed>> /\ UNCHANGED Hist
  /\ UNCHANGED <<ansA, ansB, everA, everB, prompt, copied>>

FinishDownload ==
  /\ mode = "download" /\ slot = "going"
  /\ slot' = "saved"
  /\ listed' = IF ListOnce THEN 1 ELSE 2
  /\ UNCHANGED mode /\ UNCHANGED Hist
  /\ UNCHANGED <<ansA, ansB, everA, everB, prompt, copied>>

FailDownload ==
  /\ mode = "download" /\ slot = "going"
  /\ slot' = "failed"
  /\ listed' = IF FailedStaysUnlisted THEN 0 ELSE 1
  /\ UNCHANGED mode /\ UNCHANGED Hist
  /\ UNCHANGED <<ansA, ansB, everA, everB, prompt, copied>>

Ask(s) ==
  /\ mode = "permission" /\ prompt = "none"
  /\ IF s = "a" THEN ansA = "unset" /\ prompt' = "a"
     ELSE ansB = "unset" /\ prompt' = "b"
  /\ UNCHANGED <<mode, ansA, ansB, everA, everB, copied>>
  /\ UNCHANGED Hist /\ UNCHANGED <<slot, listed>>

Answer(s, d) ==
  /\ mode = "permission" /\ prompt = s /\ d \in {"allow", "deny"}
  /\ prompt' = "none"
  /\ IF AnswerStaysOnSite
     THEN /\ copied' = copied
          /\ IF s = "a"
             THEN /\ ansA' = d /\ everA' = d
                  /\ UNCHANGED <<ansB, everB>>
             ELSE /\ ansB' = d /\ everB' = d
                  /\ UNCHANGED <<ansA, everA>>
     ELSE /\ copied' = TRUE
          /\ ansA' = d /\ ansB' = d
          /\ everA' = d /\ everB' = d
  /\ UNCHANGED mode /\ UNCHANGED Hist /\ UNCHANGED <<slot, listed>>

\* A denial or an allow is forgotten and the prompt comes back.
Forget ==
  /\ ~AnswerIsRemembered
  /\ mode = "permission" /\ everA # "unset" /\ prompt = "none"
  /\ ansA' = "unset" /\ prompt' = "a"
  /\ UNCHANGED <<mode, ansB, everA, everB, copied>>
  /\ UNCHANGED Hist /\ UNCHANGED <<slot, listed>>

Next ==
  \/ Visit \/ Back \/ Forward \/ Switch \/ Suspend \/ Restore
  \/ StartDownload \/ FinishDownload \/ FailDownload
  \/ \E s \in {"a", "b"} : Ask(s)
  \/ \E s \in {"a", "b"}, d \in {"allow", "deny"} : Answer(s, d)
  \/ Forget

Spec == Init /\ [][Next]_vars

\* A restored window shows each tab's own saved stack and cursor.
HistoryRestored ==
  phase = "restored" =>
    /\ t1len = s1len /\ t1pos = s1pos
    /\ t2len = s2len /\ t2pos = s2pos

\* The list holds a finished download once, and never a failed one.
DownloadListed ==
  /\ listed <= 1
  /\ (slot = "saved") => listed = 1
  /\ listed = 1 => slot = "saved"
  /\ (slot = "failed") => listed = 0

\* An answer is recorded for the site that was asked, not for both.
AnswerIsPerSite == ~copied

\* A site that has been answered keeps that answer and is not asked again.
PromptRemembered ==
  /\ everA = "unset" \/ (ansA = everA /\ prompt # "a")
  /\ everB = "unset" \/ (ansB = everB /\ prompt # "b")
====
