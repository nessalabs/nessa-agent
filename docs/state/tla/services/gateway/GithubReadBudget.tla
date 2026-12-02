---- MODULE GithubReadBudget ----
\* Every gateway read of GitHub with the person's sign-in, whoever asks:
\* an agent's repository read, the issue sync, an issue's linked work. One
\* budget per sign-in token: GitHub's own rate-limit answer is the authority,
\* and while it holds reads back nothing is sent. One answer cache per token:
\* a read that holds an earlier answer sends its ETag, and a 304 is served
\* the body that read sent the ETag for. A new token starts with nothing
\* held and no pause. Time is Lift (the pause ends) and GithubMoves.
EXTENDS Naturals, FiniteSets

CONSTANTS MaxV, MaxT, MaxReads, MaxMoves
None == [has |-> FALSE, tok |-> 0, ver |-> 0]

VARIABLES ver, moves, tok, cache, paused, pausedTok, flights, reads, served, sentPaused
vars == <<ver, moves, tok, cache, paused, pausedTok, flights, reads, served, sentPaused>>

Init ==
  /\ ver = 1 /\ moves = 0 /\ tok = 1 /\ cache = None /\ paused = FALSE /\ pausedTok = 0
  /\ flights = {} /\ reads = 0 /\ served = FALSE /\ sentPaused = FALSE

\* GitHub's resource changes. An ETag names its content, so a change can
\* bring back an earlier ETag.
GithubMoves ==
  /\ moves < MaxMoves /\ moves' = moves + 1
  /\ \E v \in 1..MaxV : v # ver /\ ver' = v
  /\ UNCHANGED <<tok, cache, paused, pausedTok, flights, reads, served, sentPaused>>

\* The sign-in changes token: nothing of the old token's is kept.
NewToken ==
  /\ tok < MaxT /\ tok' = tok + 1
  /\ cache' = None /\ paused' = FALSE /\ pausedTok' = 0
  /\ UNCHANGED <<ver, moves, flights, reads, served, sentPaused>>

Lift ==
  /\ paused /\ paused' = FALSE /\ pausedTok' = 0
  /\ UNCHANGED <<ver, moves, tok, cache, flights, reads, served, sentPaused>>

\* A read is sent with the token it was given, and the held answer for
\* that token, when there is one, as its If-None-Match.
Send ==
  /\ ~paused /\ reads < MaxReads
  /\ reads' = reads + 1
  /\ sentPaused' = (sentPaused \/ paused)
  /\ flights' = flights \cup
       {[n |-> reads + 1, tok |-> tok,
         etag |-> IF cache.has /\ cache.tok = tok THEN cache.ver ELSE 0]}
  /\ UNCHANGED <<ver, moves, tok, cache, paused, pausedTok, served>>

\* GitHub answers and the answer lands: its rate limit, a 304 when the ETag
\* names what it has now, or a 200 with its current version. A rate limit
\* pauses the token it was read with, only while that is still the
\* sign-in's token. A 200 is held for that token only; a 304 is served the
\* body the read sent the ETag for.
Land(f) ==
  /\ f \in flights
  /\ flights' = flights \ {f}
  /\ \E limited \in BOOLEAN :
       IF limited
       THEN /\ IF f.tok = tok THEN paused' = TRUE /\ pausedTok' = tok
               ELSE UNCHANGED <<paused, pausedTok>>
            /\ UNCHANGED <<cache, served>>
       ELSE LET got == IF f.etag = ver THEN 0 ELSE ver
                body == IF got = 0 THEN f.etag ELSE got
            IN /\ served' = (served \/ body # ver)
               /\ IF got # 0 /\ f.tok = tok
                  THEN cache' = [has |-> TRUE, tok |-> tok, ver |-> got]
                  ELSE UNCHANGED cache
               /\ UNCHANGED <<paused, pausedTok>>
  /\ UNCHANGED <<ver, moves, tok, reads, sentPaused>>

Next ==
  \/ GithubMoves \/ NewToken \/ Lift \/ Send
  \/ \E f \in flights : Land(f)

Spec == Init /\ [][Next]_vars

\* Nothing is sent while GitHub's rate limit holds reads back.
NoSendWhilePaused == ~sentPaused

\* What is held belongs to the sign-in's token.
CacheIsTokens == cache.has => cache.tok = tok

\* A pause is the current token's.
PauseIsTokens == paused => pausedTok = tok

\* Every answer served is the version GitHub had when it answered, a 304
\* included. (served records that one was not.)
ServedIsCurrent == ~served
====
