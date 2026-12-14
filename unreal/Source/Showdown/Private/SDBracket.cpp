#include "SDBracket.h"

void USDBracket::BuildBracket(const TArray<FString>& FighterNames)
{
	Rounds.Empty();
	if (FighterNames.Num() < 1)
	{
		return;
	}

	// Trivial field: one decided "match" makes the fighter the immediate champion.
	if (FighterNames.Num() == 1)
	{
		FSDBracketMatch Only;
		Only.PlayerA = FighterNames[0];
		Only.Winner = FighterNames[0];
		Rounds.Add(TArray<FSDBracketMatch>{Only});
		return;
	}

	// Round size = next power of two >= field size (standard bye padding).
	// ALL rounds are pre-created up front so winner placement and bye cascades
	// always have a target slot (dynamic creation deadlocks on odd fields).
	int32 RoundSize = 1;
	while (RoundSize < FighterNames.Num())
	{
		RoundSize *= 2;
	}

	// Rounds hold RoundSize/2, RoundSize/4, ... , 1 matches.
	int32 MatchesInRound = RoundSize / 2;
	while (MatchesInRound >= 1)
	{
		TArray<FSDBracketMatch> Round;
		for (int32 M = 0; M < MatchesInRound; ++M)
		{
			Round.Add(FSDBracketMatch());
		}
		Rounds.Add(Round);
		MatchesInRound /= 2;
	}

	// Seed the first round in insertion order; surplus slots stay empty (byes).
	for (int32 M = 0; M < Rounds[0].Num(); ++M)
	{
		if (M * 2 < FighterNames.Num())
		{
			Rounds[0][M].PlayerA = FighterNames[M * 2];
		}
		if (M * 2 + 1 < FighterNames.Num())
		{
			Rounds[0][M].PlayerB = FighterNames[M * 2 + 1];
		}
	}

	// One-sided matches are byes: auto-advance their occupant (cascades).
	PropagateAutoByes(0);
}

FSDBracketMatch USDBracket::GetMatch(int32 RoundIdx, int32 MatchIdx) const
{
	if (!Rounds.IsValidIndex(RoundIdx) || !Rounds[RoundIdx].IsValidIndex(MatchIdx))
	{
		return FSDBracketMatch();
	}
	return Rounds[RoundIdx][MatchIdx];
}

bool USDBracket::IsComplete() const
{
	if (Rounds.IsEmpty())
	{
		return false;
	}
	const TArray<FSDBracketMatch>& Final = Rounds.Last();
	return Final.Num() == 1 && Final[0].IsDecided();
}

FString USDBracket::GetChampion() const
{
	if (Rounds.IsEmpty())
	{
		return FString();
	}
	const TArray<FSDBracketMatch>& Final = Rounds.Last();
	if (Final.Num() == 1)
	{
		return Final[0].Winner;
	}
	return FString();
}

int32 USDBracket::GetCurrentRoundIndex() const
{
	for (int32 R = 0; R < Rounds.Num(); ++R)
	{
		for (const FSDBracketMatch& Match : Rounds[R])
		{
			// Both-sides-empty matches are padding in oversized rounds — never playable.
			const bool bPlayable = !Match.PlayerA.IsEmpty() || !Match.PlayerB.IsEmpty();
			if (!Match.IsDecided() && bPlayable)
			{
				return R;
			}
		}
	}
	return Rounds.Num() > 0 ? Rounds.Num() - 1 : 0;
}

bool USDBracket::SubmitResult(const FString& WinnerName, const FString& LoserName)
{
	if (IsComplete() || WinnerName.IsEmpty() || LoserName.IsEmpty())
	{
		return false;
	}

	const int32 RoundIdx = GetCurrentRoundIndex();
	if (!Rounds.IsValidIndex(RoundIdx))
	{
		return false;
	}

	for (int32 M = 0; M < Rounds[RoundIdx].Num(); ++M)
	{
		FSDBracketMatch& Match = Rounds[RoundIdx][M];
		if (Match.IsDecided())
		{
			continue;
		}
		const bool bAWins = (Match.PlayerA == WinnerName && Match.PlayerB == LoserName);
		const bool bBWins = (Match.PlayerB == WinnerName && Match.PlayerA == LoserName);
		if (!bAWins && !bBWins)
		{
			continue;
		}
		Match.Winner = WinnerName;
		AdvanceWinner(RoundIdx, M, WinnerName);
		return true;
	}

	return false; // pairing not in the current round (or sides swapped wrong)
}

void USDBracket::AdvanceWinner(int32 FromRound, int32 FromMatch, const FString& WinnerName)
{
	const int32 NextRound = FromRound + 1;
	if (!Rounds.IsValidIndex(NextRound))
	{
		return; // final round decided — champion stands (IsComplete picks it up)
	}

	const int32 TargetMatch = FromMatch / 2;
	const int32 TargetSlot = (FromMatch % 2) == 0 ? 0 : 1;
	if (!Rounds[NextRound].IsValidIndex(TargetMatch))
	{
		return; // malformed structure — ignore rather than crash
	}

	FSDBracketMatch& Target = Rounds[NextRound][TargetMatch];
	if (TargetSlot == 0)
	{
		Target.PlayerA = WinnerName;
	}
	else
	{
		Target.PlayerB = WinnerName;
	}

	// A placed winner can complete an instant bye downstream (odd fields).
	PropagateAutoByes(NextRound);
}

bool USDBracket::AreFeedersResolved(int32 RoundIdx, int32 MatchIdx) const
{
	if (RoundIdx <= 0)
	{
		return true; // seeded round: one-sided matches are permanent byes
	}
	const TArray<FSDBracketMatch>& Prev = Rounds[RoundIdx - 1];
	for (int32 F = MatchIdx * 2; F <= MatchIdx * 2 + 1; ++F)
	{
		if (!Prev.IsValidIndex(F))
		{
			return true; // short/malformed predecessor — treat as resolved, never hang
		}
		const FSDBracketMatch& Feeder = Prev[F];
		const bool bFeederPlayable = !Feeder.PlayerA.IsEmpty() || !Feeder.PlayerB.IsEmpty();
		if (bFeederPlayable && !Feeder.IsDecided())
		{
			return false; // a real feeder is still pending — the empty side may fill
		}
	}
	return true;
}

void USDBracket::PropagateAutoByes(int32 RoundIdx)
{
	bool bChanged = true;
	while (bChanged)
	{
		bChanged = false;
		if (!Rounds.IsValidIndex(RoundIdx))
		{
			return;
		}
		for (int32 M = 0; M < Rounds[RoundIdx].Num(); ++M)
		{
			FSDBracketMatch& Match = Rounds[RoundIdx][M];
			if (Match.IsDecided())
			{
				continue;
			}
			const bool bA = !Match.PlayerA.IsEmpty();
			const bool bB = !Match.PlayerB.IsEmpty();
			if (bA == bB) // both sides or neither: not a bye
			{
				continue;
			}
			if (!AreFeedersResolved(RoundIdx, M))
			{
				continue; // waiting on real feeders — NOT an auto-advance
			}
			Match.Winner = bA ? Match.PlayerA : Match.PlayerB;
			bChanged = true;
			AdvanceWinner(RoundIdx, M, Match.Winner);
		}
	}
}