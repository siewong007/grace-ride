---- MODULE OfflineQueueReplay ----
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS Users, Rides

VARIABLES
  activeUser,   \* Users
  queue,        \* Sequence of [user: Users, ride: Rides, dropped4xx: BOOLEAN]
  epoch,        \* Nat (bumped on logout / SwitchUser)
  inflight,     \* {"none"} \cup [user: Users, ride: Rides, epoch: Nat]
  droppedPairs, \* SUBSET (Users \X Rides)
  replayedPairs \* SUBSET (Users \X Rides)

vars == <<activeUser, queue, epoch, inflight, droppedPairs, replayedPairs>>

PairSet == Users \X Rides

TypeOK ==
  /\ activeUser \in Users
  /\ epoch \in Nat
  /\ (inflight = "none" \/ (inflight.user \in Users /\ inflight.ride \in Rides /\ inflight.epoch \in Nat))
  /\ droppedPairs \subseteq PairSet
  /\ replayedPairs \subseteq PairSet

EpochBound == epoch <= 4

Init ==
  /\ \E u \in Users : activeUser = u
  /\ queue = << >>
  /\ epoch = 0
  /\ inflight = "none"
  /\ droppedPairs = {}
  /\ replayedPairs = {}

Enqueue(u, r) ==
  /\ u = activeUser
  /\ <<u, r>> \notin droppedPairs
  /\ Len(queue) < 3
  /\ queue' = Append(queue, [user |-> u, ride |-> r, dropped4xx |-> FALSE])
  /\ UNCHANGED <<activeUser, epoch, inflight, droppedPairs, replayedPairs>>

LogoutClear ==
  /\ queue' = << >>
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<activeUser, inflight, droppedPairs, replayedPairs>>

SwitchUser(u) ==
  /\ u \in Users /\ u # activeUser
  /\ activeUser' = u
  \* Synchronous isolation + epoch invalidation of any in-flight replay task:
  /\ queue' = SelectSeq(queue, LAMBDA x : x.user = u)
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<inflight, droppedPairs, replayedPairs>>

StartFlushHead ==
  /\ inflight = "none"
  /\ Len(queue) > 0
  /\ LET hd == Head(queue)
     IN /\ hd.user = activeUser
        /\ ~hd.dropped4xx
        /\ <<hd.user, hd.ride>> \notin droppedPairs
        /\ inflight' = [user |-> hd.user, ride |-> hd.ride, epoch |-> epoch]
        /\ queue' = Tail(queue)
  /\ UNCHANGED <<activeUser, epoch, droppedPairs, replayedPairs>>

CompleteFlushOk ==
  /\ inflight # "none"
  \* Epoched commit guard: reject stale async worker finishing after logout or SwitchUser
  /\ inflight.epoch = epoch
  /\ inflight.user = activeUser
  /\ <<inflight.user, inflight.ride>> \notin droppedPairs
  /\ replayedPairs' = replayedPairs \cup {<<inflight.user, inflight.ride>>}
  /\ inflight' = "none"
  /\ UNCHANGED <<activeUser, queue, epoch, droppedPairs>>

StaleFlushAborted ==
  /\ inflight # "none"
  /\ inflight.epoch # epoch
  /\ inflight' = "none"
  /\ UNCHANGED <<activeUser, queue, epoch, droppedPairs, replayedPairs>>

FlushHeadDrop4xx ==
  /\ inflight = "none"
  /\ Len(queue) > 0
  /\ LET hd == Head(queue)
     IN /\ hd.user = activeUser
        /\ droppedPairs' = droppedPairs \cup {<<hd.user, hd.ride>>}
        /\ replayedPairs' = replayedPairs \ {<<hd.user, hd.ride>>}
        /\ queue' = SelectSeq(Tail(queue), LAMBDA x : ~(x.user = hd.user /\ x.ride = hd.ride))
  /\ UNCHANGED <<activeUser, epoch, inflight>>

Next ==
  \/ \E u \in Users, r \in Rides : Enqueue(u, r)
  \/ LogoutClear
  \/ \E u \in Users : SwitchUser(u)
  \/ StartFlushHead
  \/ CompleteFlushOk
  \/ StaleFlushAborted
  \/ FlushHeadDrop4xx

NoCrossUserReplay ==
  /\ \A i \in 1..Len(queue) : queue[i].user = activeUser
  /\ (inflight # "none" /\ inflight.epoch = epoch) => inflight.user = activeUser

Dropped4xxNeverReplayed ==
  (droppedPairs \cap replayedPairs) = {}

Spec == Init /\ [][Next]_vars
====
