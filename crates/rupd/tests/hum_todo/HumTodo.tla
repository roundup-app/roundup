---------------------------- MODULE HumTodo ----------------------------
(* The life of a Todo hum owns, as scenarios/hum.md defines it.   *)
\* covers: scenarios/hum.md HU3, HU5, HU11a to HU13 and HU20 (2026-11-28);
\*   roundup scenarios/machine-channel.md MC20, MC20b, MC23 (Marks: each report applied once);
\*   roundup scenarios/todos.md T16, T17 (a Todo's owner and its change);
\*   moo.md hum-engine/src/service/workflows.ts (CONCURRENCY: one wake at a time; GitHub's own triggers).
\* synced: roundup origin/main 11007c30f6, moo.md origin/main 4c2f361d. No hum-in-roundup code exists yet,
\*   so each action cites the HU id it models; HU31 ties each to code once built.
\* Fixes names the repairs the check proposes; Fixes = {} is the statechart without any of them.
EXTENDS Naturals, Sequences

CONSTANTS Fixes, Cap

VARIABLES
  owner,    \* the Todo's owner: "user", "agent" or "hum"
  giver,    \* who last made hum the owner: "user" or "agent"
  hold,     \* how many times hum was made owner: the current hold's number
  lease,    \* hum's lease: "none", "held", or "due" (its time ran out on roundup's clock, not yet judged)
  app,      \* roundup: "up", "asleep" (the Mac sleeps) or "quit"
  asked,    \* hum's question is open on the Todo's thread
  done,     \* hum's change landed and the Todo is done
  out,      \* GitHub writes roundup owes: a set of [w |-> "start" or "cancel", h |-> hold, f |-> first run]
  ci,       \* the CI run on GitHub: "none", "queued", "running" or "cut"
  ciHold,   \* the hold the CI run works under
  first,    \* the queued run is the Todo's first run: a new Todo starting on CI
  tries,    \* resumes GitHub's own events started for this run
  base,     \* the Todo version the run read at its start
  gh,       \* reports on GitHub whose Mark roundup has not written: a sequence of [k, h, b, id]
  sent,     \* how many reports runs have sent; each report's id
  read,     \* how many reports at gh's head roundup has read (memory)
  half,     \* roundup applied the head report's effect and has not yet written its Mark (memory)
  effected, \* the highest report id whose effect roundup applied (a ghost: no code keeps it)
  known,    \* roundup knows of an unfinished CI run (HU12a: it reads GitHub only then)
  fresh,    \* roundup has not yet made its one read after opening
  stops,    \* holds whose cancel reached GitHub
  marks,    \* holds whose stop the channel carries for a later run to read (fix stopMark)
  version,  \* the version of the Todo and its Pads in roundup
  thread,   \* CI writes and stale reports posted on the Todo's thread instead of applied
  broke     \* the rules the last step broke (a ghost, cleared by every step)

vars == <<owner, giver, hold, lease, app, asked, done, out, ci, ciHold, first, tries, base,
          gh, sent, read, half, effected, known, fresh, stops, marks, version, thread, broke>>
runV == <<ci, ciHold, first, tries, base>>
chanV == <<gh, sent, read, half, effected, known, fresh, stops, marks>>
dataV == <<version, thread>>

FixNames == {"readAtLapse", "readUntilDone", "holdCheck", "closeQuestion", "oneTransaction", "keepOutbox", "stopMark"}
Fixed(f) == f \in Fixes
reading == fresh \/ known
Actors == {"user", "agent"}
Report(k) == [k |-> k, h |-> ciHold, b |-> IF k = "write" THEN base ELSE 0, id |-> sent + 1]
Final == {"question", "landed", "capped"}

Init ==
  /\ owner = "user" /\ giver = "user" /\ hold = 0 /\ lease = "none" /\ app = "up"
  /\ asked = FALSE /\ done = FALSE /\ out = {}
  /\ ci = "none" /\ ciHold = 0 /\ first = FALSE /\ tries = 0 /\ base = 0
  /\ gh = <<>> /\ sent = 0 /\ read = 0 /\ half = FALSE /\ effected = 0
  /\ known = FALSE /\ fresh = FALSE /\ stops = {} /\ marks = {}
  /\ version = 0 /\ thread = 0 /\ broke = {}

\* HU3, HU13: you or an Agent make hum the owner; hum takes a lease and owes GitHub a start.
Give(who) ==
  /\ app = "up" /\ owner # "hum" /\ ~done /\ ~asked
  /\ owner' = "hum" /\ giver' = who /\ hold' = hold + 1 /\ lease' = "held"
  /\ out' = out \cup {[w |-> "start", h |-> hold + 1, f |-> TRUE]}
  /\ broke' = {}
  /\ UNCHANGED <<asked, done, app>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU4, HU13: you or an Agent take the Todo back by changing its owner, or you press Stop; the run is cancelled.
TakeBack(who) ==
  /\ app = "up" /\ owner = "hum" /\ ~done
  /\ owner' = who /\ lease' = "none"
  /\ out' = {m \in out : m.w = "cancel"} \cup {[w |-> "cancel", h |-> hold, f |-> FALSE]}
  /\ broke' = {}
  /\ UNCHANGED <<giver, hold, asked, done, app>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* T17: you hand a Todo you own to an Agent. Fix closeQuestion (HU5): the change closes hum's open question.
Handoff ==
  /\ app = "up" /\ owner = "user" /\ ~done
  /\ owner' = "agent"
  /\ asked' = (asked /\ ~Fixed("closeQuestion"))
  /\ broke' = {}
  /\ UNCHANGED <<giver, hold, lease, done, app, out>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU5: you answer on the thread, in hum's panel or in the Ask bar; hum owns it again and a new run resumes.
Answer ==
  /\ app = "up" /\ asked
  /\ asked' = FALSE /\ owner' = "hum" /\ giver' = "user" /\ hold' = hold + 1 /\ lease' = "held"
  /\ out' = out \cup {[w |-> "start", h |-> hold + 1, f |-> FALSE]}
  /\ broke' = {}
  /\ UNCHANGED <<done, app>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU12b: you edit the Todo or one of its Pads.
Edit ==
  /\ app = "up"
  /\ version' = version + 1
  /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, asked, done, app, out, thread>> /\ UNCHANGED runV /\ UNCHANGED chanV

\* HU13: roundup sends a start (the Todo's text, its Pads, your answer) or a cancel through GitHub.
\* workflows.ts CONCURRENCY: one wake at a time, so a start waits for the run before it to end.
Send(m) ==
  /\ app = "up" /\ m \in out
  /\ m.w = "start" => ci = "none"
  /\ out' = out \ {m}
  /\ broke' = {}
  /\ IF m.w = "start"
       THEN /\ ci' = "queued" /\ ciHold' = m.h /\ first' = m.f /\ tries' = 0 /\ base' = version
            /\ known' = TRUE
            /\ UNCHANGED <<stops, marks>>
       ELSE /\ stops' = stops \cup {m.h}
            /\ marks' = IF Fixed("stopMark") THEN marks \cup {m.h} ELSE marks
            /\ ci' = IF ci \in {"queued", "running"} /\ ciHold = m.h THEN "none" ELSE ci
            /\ UNCHANGED <<ciHold, first, tries, base, known>>
  /\ UNCHANGED <<owner, giver, hold, lease, asked, done, app>>
  /\ UNCHANGED <<gh, sent, read, half, effected, fresh>> /\ UNCHANGED dataV

SendOwed == \E m \in out : Send(m)

\* HU11a: GitHub starts the queued run, which reads the channel. Fix stopMark: it ends at once on a stop.
RunStarts ==
  /\ ci = "queued"
  /\ first' = FALSE
  /\ IF Fixed("stopMark") /\ ciHold \in marks
       THEN ci' = "none" /\ broke' = {}
       ELSE /\ ci' = "running"
            /\ broke' = (IF ciHold \in stops THEN {"StopEndsRuns"} ELSE {})
                        \cup (IF first /\ app # "up" THEN {"NoNewTodoAway"} ELSE {})
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>>
  /\ UNCHANGED <<ciHold, tries, base>> /\ UNCHANGED chanV /\ UNCHANGED dataV

RunSends(k) ==
  /\ gh' = Append(gh, Report(k)) /\ sent' = sent + 1
  /\ UNCHANGED <<read, half, effected, known, fresh, stops, marks>>

\* HU11b, HU3: the run reports its status, which renews the lease.
RunRenews ==
  /\ ci = "running" /\ RunSends("renew") /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>> /\ UNCHANGED runV /\ UNCHANGED dataV

\* HU11b, HU12b: the run writes the Todo or a Pad; its write queues on GitHub.
RunWrites ==
  /\ ci = "running" /\ RunSends("write") /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>> /\ UNCHANGED runV /\ UNCHANGED dataV

\* HU11a, HU11b, HU5: the step needs you; the run sends its question with its saved conversation and ends.
RunAsks ==
  /\ ci = "running" /\ RunSends("question") /\ ci' = "none" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>>
  /\ UNCHANGED <<ciHold, first, tries, base>> /\ UNCHANGED dataV

\* HU27, HU11b: the run lands the change by hum's rules, reports its result and ends.
RunLands ==
  /\ ci = "running" /\ RunSends("landed") /\ ci' = "none" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>>
  /\ UNCHANGED <<ciHold, first, tries, base>> /\ UNCHANGED dataV

\* HU20: the run is cut off without roundup asking: timed out, runner lost, cancelled outside roundup.
RunCut ==
  /\ ci = "running" /\ ci' = "cut" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>>
  /\ UNCHANGED <<ciHold, first, tries, base>> /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU20: GitHub's own event resumes the cut run from its last finished step, up to the cap;
\* past the cap the run reports that hum makes you the owner.
Resume ==
  /\ ci = "cut"
  /\ IF tries < Cap
       THEN /\ ci' = "queued" /\ tries' = tries + 1
            /\ UNCHANGED <<gh, sent>>
       ELSE /\ ci' = "none" /\ gh' = Append(gh, Report("capped")) /\ sent' = sent + 1
            /\ UNCHANGED tries
  /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>>
  /\ UNCHANGED <<ciHold, first, base>> /\ UNCHANGED <<read, half, effected, known, fresh, stops, marks>>
  /\ UNCHANGED dataV

\* HU12a: roundup reads GitHub once on opening, then only while a CI run it knows of is unfinished.
Fetch ==
  /\ app = "up" /\ reading /\ (read < Len(gh) \/ fresh)
  /\ read' = Len(gh) /\ fresh' = FALSE /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>> /\ UNCHANGED runV
  /\ UNCHANGED <<gh, sent, half, effected, known, stops, marks>> /\ UNCHANGED dataV

\* HU12a: roundup sees the run it knows of has ended, reads its reports once more and stops reading.
\* Fix readUntilDone: a hold's CI work ends only with its final report, or once its hold ended and no run is left.
SeeEnded ==
  /\ app = "up" /\ known
  /\ IF Fixed("readUntilDone") THEN ci = "none" /\ (owner # "hum" \/ done) ELSE ci \in {"none", "cut"}
  /\ known' = FALSE /\ read' = Len(gh) /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>> /\ UNCHANGED runV
  /\ UNCHANGED <<gh, sent, half, effected, fresh, stops, marks>> /\ UNCHANGED dataV

\* HU12b, MC20, MC20b: roundup applies the next report it read; the Mark is a second write (MC20b).
\* A write applies only if its target is unchanged since the run read it, else it goes on the thread.
\* Fix holdCheck: only the current hold's reports act; a stale one goes on the thread.
\* Fix oneTransaction: the effect and the Mark commit together.
Apply ==
  /\ app = "up" /\ read > 0 /\ ~half
  /\ LET r == Head(gh)
         current == r.h = hold /\ owner = "hum" /\ ~done
         acts == current \/ ~Fixed("holdCheck")
         again == r.id <= effected
     IN /\ owner' = IF acts /\ r.k \in {"question", "capped"} THEN "user" ELSE owner
        /\ asked' = IF acts /\ r.k = "question" THEN TRUE ELSE asked
        /\ lease' = CASE acts /\ r.k \in Final -> "none"
                      [] acts /\ r.k = "renew" /\ lease = "due" -> "held"
                      [] OTHER -> lease
        /\ done' = IF acts /\ r.k = "landed" THEN TRUE ELSE done
        /\ version' = IF r.k = "write" /\ acts /\ r.b = version THEN version + 1 ELSE version
        /\ thread' = IF (r.k = "write" /\ ~(acts /\ r.b = version)) \/ (r.k \in Final /\ ~acts)
                       THEN thread + 1 ELSE thread
        /\ broke' = (IF again /\ <<owner', asked', lease', done', version', thread'>>
                                 # <<owner, asked, lease, done, version, thread>>
                       THEN {"OnceEach"} ELSE {})
                    \cup (IF ~current /\ <<owner', asked', lease', done'>> # <<owner, asked, lease, done>>
                            THEN {"TakeBackWins"} ELSE {})
                    \cup (IF r.k = "write" /\ version' # version /\ r.b # version
                            THEN {"StaleWriteToThread"} ELSE {})
        /\ effected' = IF r.id > effected THEN r.id ELSE effected
        /\ known' = IF Fixed("readUntilDone") /\ current /\ r.k \in Final THEN FALSE ELSE known
        /\ IF Fixed("oneTransaction")
             THEN gh' = Tail(gh) /\ read' = read - 1 /\ half' = FALSE
             ELSE half' = TRUE /\ UNCHANGED <<gh, read>>
  /\ UNCHANGED <<giver, hold, app, out>> /\ UNCHANGED runV /\ UNCHANGED <<sent, fresh, stops, marks>>

\* MC20: roundup writes the applied report's Mark, so it never applies it again.
Mark ==
  /\ app = "up" /\ half
  /\ gh' = Tail(gh) /\ read' = read - 1 /\ half' = FALSE /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, app, asked, done, out>> /\ UNCHANGED runV
  /\ UNCHANGED <<sent, effected, known, fresh, stops, marks>> /\ UNCHANGED dataV

\* HU3: the lease's time runs out on roundup's clock, which runs only while roundup runs.
Tick ==
  /\ app = "up" /\ lease = "held" /\ lease' = "due" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, app, asked, done, out>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU3: hum renews the lease while it holds the Todo, waiting or running.
Renew ==
  /\ app = "up" /\ lease = "due" /\ lease' = "held" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, app, asked, done, out>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU3: roundup judges the lease only after applying every CI report waiting for it; a lapse ends hum's
\* runs and returns the Todo to whoever last made hum its owner. As written roundup can wait only for the
\* reports it has read. Fix readAtLapse: the judging reads GitHub, so it waits for every report there.
Lapse ==
  /\ app = "up" /\ lease = "due"
  /\ IF Fixed("readAtLapse") THEN gh = <<>> ELSE read = 0
  /\ broke' = IF \E i \in 1..Len(gh) : gh[i].h = hold THEN {"ReportsBeforeLapse"} ELSE {}
  /\ owner' = giver /\ lease' = "none"
  /\ out' = {m \in out : m.w = "cancel"} \cup {[w |-> "cancel", h |-> hold, f |-> FALSE]}
  /\ UNCHANGED <<giver, hold, app, asked, done>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU3, HU13: the Mac sleeps and wakes; roundup's clock and reads stop while it sleeps.
Sleep ==
  /\ app = "up" /\ app' = "asleep" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, asked, done, out>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV
Wake ==
  /\ app = "asleep" /\ app' = "up" /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, asked, done, out>> /\ UNCHANGED runV /\ UNCHANGED chanV /\ UNCHANGED dataV

\* HU13, HU12a: roundup quits or dies at any point and loses what it held in memory.
\* Fix keepOutbox: the GitHub writes roundup owes are kept in its database and sent after opening.
Quit ==
  /\ app = "up" /\ app' = "quit"
  /\ read' = 0 /\ half' = FALSE /\ fresh' = FALSE
  /\ out' = IF Fixed("keepOutbox") THEN out ELSE {}
  /\ broke' = IF out # {} /\ ~Fixed("keepOutbox") THEN {"NothingLost"} ELSE {}
  /\ UNCHANGED <<owner, giver, hold, lease, asked, done>> /\ UNCHANGED runV
  /\ UNCHANGED <<gh, sent, effected, known, stops, marks>> /\ UNCHANGED dataV

\* HU12a, HU12b: you open roundup; it reads GitHub once and applies each report exactly once.
Open ==
  /\ app = "quit" /\ app' = "up" /\ fresh' = TRUE /\ broke' = {}
  /\ UNCHANGED <<owner, giver, hold, lease, asked, done, out>> /\ UNCHANGED runV
  /\ UNCHANGED <<gh, sent, read, half, effected, known, stops, marks>> /\ UNCHANGED dataV

Next ==
  \/ \E who \in Actors : Give(who)
  \/ \E who \in Actors : TakeBack(who)
  \/ Handoff \/ Answer \/ Edit
  \/ SendOwed
  \/ RunStarts \/ RunRenews \/ RunWrites \/ RunAsks \/ RunLands \/ RunCut \/ Resume
  \/ Fetch \/ SeeEnded \/ Apply \/ Mark
  \/ Tick \/ Renew \/ Lapse
  \/ Sleep \/ Wake \/ Quit \/ Open

Spec == Init /\ [][Next]_vars

\* Keeps the check finite: two holds, three reports, one edit, one thread post.
Bound == hold <= 2 /\ sent <= 3 /\ version <= 1 /\ thread <= 1

\* Rules: each one a then-clause of scenarios/hum.md.
LeaseOnlyHum == lease # "none" => owner = "hum" /\ ~done
QuestionMeansYou == asked => owner = "user"
ReportsBeforeLapse == "ReportsBeforeLapse" \notin broke
ReadUntilApplied == (app = "up" /\ read < Len(gh)) => reading
OnceEach == "OnceEach" \notin broke
TakeBackWins == "TakeBackWins" \notin broke
StopEndsRuns == "StopEndsRuns" \notin broke
NoNewTodoAway == "NoNewTodoAway" \notin broke
NothingLost == "NothingLost" \notin broke
StaleWriteToThread == "StaleWriteToThread" \notin broke
CapStops == tries <= Cap
=============================================================================
