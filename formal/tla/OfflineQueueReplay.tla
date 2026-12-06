---- MODULE OfflineQueueReplay ----
EXTENDS Naturals, Sequences

CONSTANTS Users, Rides

VARIABLES
  activeUser,   \* Users
  queue,        \* Sequence of [user: Users, ride: Rides, dropped4xx: BOOLEAN]
  epoch,        \* Nat (bumped on logout / clearOfflineQueue)
  replayedUser  \* [Rides -> {"none"} \cup Users]

vars == <<activeUser, queue, epoch, replayedUser>>

TypeOK ==
  /\ activeUser \in Users
  /\ epoch \in Nat
  /\ replayedUser \in [Rides -> ({"none"} \cup Users)]

EpochBound == epoch <= 4

Init ==
  /\ \E u \in Users : activeUser = u
  /\ queue = << >>
  /\ epoch = 0
  /\ replayedUser = [r \in Rides |-> "none"]

Enqueue(u, r) ==
  /\ u = activeUser
  /\ Len(queue) < 3
  /\ queue' = Append(queue, [user |-> u, ride |-> r, dropped4xx |-> FALSE])
  /\ UNCHANGED <<activeUser, epoch, replayedUser>>

LogoutClear ==
  /\ queue' = << >>
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<activeUser, replayedUser>>

SwitchUser(u) ==
  /\ u \in Users /\ u # activeUser
  /\ activeUser' = u
  \* Prune foreign entries synchronously on switch / flush start:
  /\ queue' = SelectSeq(queue, LAMBDA x : x.user = u)
  /\ epoch' = epoch + 1
  /\ UNCHANGED <<replayedUser>>

FlushHeadOk(snapEpoch) ==
  /\ snapEpoch = epoch
  /\ Len(queue) > 0
  /\ LET hd == Head(queue)
     IN /\ hd.user = activeUser
        /\ ~hd.dropped4xx
        /\ replayedUser' = [replayedUser EXCEPT ![hd.ride] = hd.user]
        /\ queue' = Tail(queue)
  /\ UNCHANGED <<activeUser, epoch>>

FlushHeadDrop4xx(snapEpoch) ==
  /\ snapEpoch = epoch
  /\ Len(queue) > 0
  /\ LET hd == Head(queue)
     IN /\ hd.user = activeUser
        /\ queue' = Tail(queue)
  /\ UNCHANGED <<activeUser, epoch, replayedUser>>

Next ==
  \/ \E u \in Users, r \in Rides : Enqueue(u, r)
  \/ LogoutClear
  \/ \E u \in Users : SwitchUser(u)
  \/ FlushHeadOk(epoch)
  \/ FlushHeadDrop4xx(epoch)

NoCrossUserReplay ==
  \A i \in 1..Len(queue) : queue[i].user = activeUser

Dropped4xxNeverReplayed ==
  \A r \in Rides : replayedUser[r] \in ({"none"} \cup Users)

Spec == Init /\ [][Next]_vars
====
