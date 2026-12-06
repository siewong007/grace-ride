---- MODULE RecoveryAndLastAdmin ----
EXTENDS Naturals, FiniteSets

CONSTANTS Admins, TokenIds

ASSUME Cardinality(Admins) >= 2

VARIABLES
  active,       \* [Admins -> BOOLEAN]
  isSuper,      \* [Admins -> BOOLEAN]
  rank,         \* [Admins -> 0..2] (0 = superadmin, 1 = president/admin, 2 = staff)
  tokenUsed,    \* [TokenIds -> BOOLEAN]
  tokenTarget,  \* [TokenIds -> Admins]
  tokenUsedCnt  \* [TokenIds -> 0..1]

vars == <<active, isSuper, rank, tokenUsed, tokenTarget, tokenUsedCnt>>

ActiveSuperadmins == {a \in Admins : active[a] /\ isSuper[a]}

TypeOK ==
  /\ active \in [Admins -> BOOLEAN]
  /\ isSuper \in [Admins -> BOOLEAN]
  /\ rank \in [Admins -> 0..2]
  /\ tokenUsed \in [TokenIds -> BOOLEAN]
  /\ tokenTarget \in [TokenIds -> Admins]
  /\ tokenUsedCnt \in [TokenIds -> 0..1]

Init ==
  /\ active = [a \in Admins |-> TRUE]
  /\ \E s \in Admins :
       /\ isSuper = [a \in Admins |-> a = s]
       /\ rank = [a \in Admins |-> IF a = s THEN 0 ELSE 1]
  /\ tokenUsed = [t \in TokenIds |-> FALSE]
  /\ \E f \in [TokenIds -> Admins] : tokenTarget = f
  /\ tokenUsedCnt = [t \in TokenIds |-> 0]

DisableOrDemote(a) ==
  /\ a \in Admins
  /\ active[a]
  /\ (isSuper[a] => Cardinality(ActiveSuperadmins) > 1)
  /\ active' = [active EXCEPT ![a] = FALSE]
  /\ UNCHANGED <<isSuper, rank, tokenUsed, tokenTarget, tokenUsedCnt>>

PromoteSuper(actor, target) ==
  /\ actor \in Admins /\ target \in Admins
  /\ active[actor] /\ active[target]
  /\ isSuper[actor]
  /\ isSuper' = [isSuper EXCEPT ![target] = TRUE]
  /\ rank' = [rank EXCEPT ![target] = 0]
  /\ UNCHANGED <<active, tokenUsed, tokenTarget, tokenUsedCnt>>

ConsumeResetToken(actor, tid) ==
  /\ actor \in Admins
  /\ active[actor]
  /\ ~tokenUsed[tid]
  /\ LET tgt == tokenTarget[tid]
     IN /\ rank[actor] <= rank[tgt]
        /\ (actor # tgt \/ isSuper[actor])
        /\ tokenUsed' = [tokenUsed EXCEPT ![tid] = TRUE]
        /\ tokenUsedCnt' = [tokenUsedCnt EXCEPT ![tid] = @ + 1]
  /\ UNCHANGED <<active, isSuper, rank, tokenTarget>>

Next ==
  \/ \E a \in Admins : DisableOrDemote(a)
  \/ \E a, b \in Admins : PromoteSuper(a, b)
  \/ \E a \in Admins, t \in TokenIds : ConsumeResetToken(a, t)

AtLeastOneActiveSuperadmin == Cardinality(ActiveSuperadmins) >= 1
SingleUseResetToken == \A t \in TokenIds : tokenUsedCnt[t] <= 1
RankEnforcedOnReset == \A t \in TokenIds : tokenUsed[t] => tokenUsedCnt[t] = 1

Spec == Init /\ [][Next]_vars
====
