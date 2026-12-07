---- MODULE PayoutSoDAndCancel ----
EXTENDS Naturals, FiniteSets

CONSTANTS Actors, Claims, EventIds, TotalCents

VARIABLES
  eventCancelled,  \* [EventIds -> BOOLEAN]
  eventPayLock,    \* [EventIds -> BOOLEAN]
  claimCreator,    \* [Claims -> Actors]
  claimReviewer,   \* [Claims -> {"none"} \cup Actors]
  claimPayer,      \* [Claims -> {"none"} \cup Actors]
  claimStatus,     \* [Claims -> {"pending", "approved", "paying", "paid"}]
  claimEvent,      \* [Claims -> EventIds]
  payCount,        \* [Claims -> 0..1]
  paidDuringCancel,\* BOOLEAN
  unallocatedCents,\* 0..TotalCents
  paidCents        \* 0..TotalCents

vars == <<eventCancelled, eventPayLock, claimCreator, claimReviewer, claimPayer, claimStatus, claimEvent, payCount, paidDuringCancel, unallocatedCents, paidCents>>

TypeOK ==
  /\ eventCancelled \in [EventIds -> BOOLEAN]
  /\ eventPayLock \in [EventIds -> BOOLEAN]
  /\ claimCreator \in [Claims -> Actors]
  /\ claimReviewer \in [Claims -> ({"none"} \cup Actors)]
  /\ claimPayer \in [Claims -> ({"none"} \cup Actors)]
  /\ claimStatus \in [Claims -> {"pending", "approved", "paying", "paid"}]
  /\ claimEvent \in [Claims -> EventIds]
  /\ payCount \in [Claims -> 0..1]
  /\ paidDuringCancel \in BOOLEAN
  /\ unallocatedCents \in 0..TotalCents
  /\ paidCents \in 0..TotalCents

Init ==
  /\ eventCancelled = [e \in EventIds |-> FALSE]
  /\ eventPayLock = [e \in EventIds |-> FALSE]
  /\ \E f \in [Claims -> Actors] : claimCreator = f
  /\ claimReviewer = [c \in Claims |-> "none"]
  /\ claimPayer = [c \in Claims |-> "none"]
  /\ claimStatus = [c \in Claims |-> "pending"]
  /\ \E g \in [Claims -> EventIds] : claimEvent = g
  /\ payCount = [c \in Claims |-> 0]
  /\ paidDuringCancel = FALSE
  /\ unallocatedCents = TotalCents
  /\ paidCents = 0

ApproveClaim(c, actor) ==
  /\ actor \in Actors
  /\ claimStatus[c] = "pending"
  /\ actor # claimCreator[c]
  /\ claimStatus' = [claimStatus EXCEPT ![c] = "approved"]
  /\ claimReviewer' = [claimReviewer EXCEPT ![c] = actor]
  /\ UNCHANGED <<eventCancelled, eventPayLock, claimCreator, claimPayer, claimEvent, payCount, paidDuringCancel, unallocatedCents, paidCents>>

BeginPayClaim(c, payer) ==
  /\ payer \in Actors
  /\ claimStatus[c] = "approved"
  /\ ~eventCancelled[claimEvent[c]]
  /\ ~eventPayLock[claimEvent[c]]
  /\ payer # claimCreator[c]
  /\ payer # claimReviewer[c]
  /\ claimStatus' = [claimStatus EXCEPT ![c] = "paying"]
  /\ claimPayer' = [claimPayer EXCEPT ![c] = payer]
  /\ eventPayLock' = [eventPayLock EXCEPT ![claimEvent[c]] = TRUE]
  /\ UNCHANGED <<eventCancelled, claimCreator, claimReviewer, claimEvent, payCount, paidDuringCancel, unallocatedCents, paidCents>>

CommitPayClaim(c, amt) ==
  /\ amt \in 1..TotalCents
  /\ amt <= unallocatedCents
  /\ claimStatus[c] = "paying"
  /\ payCount[c] = 0
  /\ paidDuringCancel' = (paidDuringCancel \/ eventCancelled[claimEvent[c]])
  /\ claimStatus' = [claimStatus EXCEPT ![c] = "paid"]
  /\ payCount' = [payCount EXCEPT ![c] = @ + 1]
  /\ eventPayLock' = [eventPayLock EXCEPT ![claimEvent[c]] = FALSE]
  /\ unallocatedCents' = unallocatedCents - amt
  /\ paidCents' = paidCents + amt
  /\ UNCHANGED <<eventCancelled, claimCreator, claimReviewer, claimPayer, claimEvent>>

CancelEvent(e) ==
  /\ ~eventCancelled[e]
  /\ ~eventPayLock[e]
  /\ eventCancelled' = [eventCancelled EXCEPT ![e] = TRUE]
  /\ UNCHANGED <<eventPayLock, claimCreator, claimReviewer, claimPayer, claimStatus, claimEvent, payCount, paidDuringCancel, unallocatedCents, paidCents>>

Next ==
  \/ \E c \in Claims, a \in Actors : ApproveClaim(c, a)
  \/ \E c \in Claims, a \in Actors : BeginPayClaim(c, a)
  \/ \E c \in Claims : CommitPayClaim(c, unallocatedCents)
  \/ \E e \in EventIds : CancelEvent(e)

SoDEnforced ==
  \A c \in Claims :
    claimStatus[c] \in {"paying", "paid"} =>
      (claimPayer[c] # claimCreator[c] /\ claimPayer[c] # claimReviewer[c] /\ claimReviewer[c] # claimCreator[c])

NoDoublePay ==
  \A c \in Claims : payCount[c] <= 1

NoPayOnCancelledEvent ==
  /\ ~paidDuringCancel
  /\ \A c \in Claims : claimStatus[c] = "paying" => ~eventCancelled[claimEvent[c]]

ExactSenConservation ==
  unallocatedCents + paidCents = TotalCents

Spec == Init /\ [][Next]_vars
====
