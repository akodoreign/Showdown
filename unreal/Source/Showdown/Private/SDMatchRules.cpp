#include "SDMatchRules.h"

#include "SDFighterCharacter.h"
#include "EngineUtils.h"
#include "Engine/World.h"

void USDMatchRules::Initialize(UWorld* InWorld)
{
	RulesWorld = InWorld;
}

void USDMatchRules::StepRound(float Dt)
{
	if (bMatchOver || bTrainingMode)
	{
		return; // dojo sessions have no round clock
	}

	// Drop losers that have fully recovered — they can be scored again next round.
	for (auto It = ScoredLosers.CreateIterator(); It; ++It)
	{
		const ASDFighterCharacter* F = It->Get();
		if (!F || F->GetCurrentHealth() >= F->GetMaxHealth())
		{
			It.RemoveCurrent();
		}
	}

	AdvanceRoundClock(Dt);
}

ASDFighterCharacter* USDMatchRules::FindSurvivingOpponent(const ASDFighterCharacter* Loser) const
{
	UWorld* World = RulesWorld.Get();
	if (!World)
	{
		return nullptr;
	}

	// v1: 2-fighter matches — any other fighter still standing.
	for (TActorIterator<ASDFighterCharacter> It(World); It; ++It)
	{
		ASDFighterCharacter* Candidate = *It;
		if (Candidate != Loser && Candidate->GetCurrentHealth() > 0.f)
		{
			return Candidate;
		}
	}
	return nullptr;
}

int32 USDMatchRules::GetRoundWins(AActor* Fighter) const
{
	const int32* Found = RoundWins.Find(TWeakObjectPtr<ASDFighterCharacter>(Cast<ASDFighterCharacter>(Fighter)));
	return Found ? *Found : 0;
}

void USDMatchRules::NotifyFighterKO(ASDFighterCharacter* Loser)
{
	if (!Loser || bMatchOver || bTrainingMode)
	{
		return; // training KOs are never scored (health floor keeps them alive anyway)
	}
	if (ScoredLosers.Contains(TWeakObjectPtr<ASDFighterCharacter>(Loser)))
	{
		return; // already scored this round — duplicate hits on a downed fighter don't re-score
	}

	ScoredLosers.Add(Loser);
	ASDFighterCharacter* Winner = FindSurvivingOpponent(Loser);
	if (Winner)
	{
		ScoreRoundWin(Winner, Loser);
	}
	else
	{
		OnRoundEnded.Broadcast(Loser, nullptr); // nobody standing: round ends without a score
	}
}

void USDMatchRules::ScoreRoundWin(ASDFighterCharacter* Winner, ASDFighterCharacter* Loser)
{
	int32& Wins = RoundWins.FindOrAdd(Winner);
	++Wins;
	OnRoundEnded.Broadcast(Loser, Winner);

	if (Wins >= RoundsToWin)
	{
		bMatchOver = true;
		MatchWinner = Winner;
		OnMatchEnded.Broadcast(Winner);
	}
}

bool USDMatchRules::AdvanceRoundClock(float Dt)
{
	if (bMatchOver || bTrainingMode || Dt <= 0.f)
	{
		return false;
	}

	RoundTimeRemaining -= Dt;
	if (RoundTimeRemaining > 0.f)
	{
		return false;
	}

	// Timeout: the standing fighter with the higher health percentage takes the
	// round; equal percentages are a draw. The clock restarts either way.
	ASDFighterCharacter* Best = nullptr;
	float BestPct = -1.f;
	bool bTie = false;
	UWorld* World = RulesWorld.Get();
	if (World)
	{
		for (TActorIterator<ASDFighterCharacter> It(World); It; ++It)
		{
			ASDFighterCharacter* F = *It;
			if (F->GetCurrentHealth() <= 0.f || F->GetMaxHealth() <= 0.f)
			{
				continue;
			}
			const float Pct = F->GetCurrentHealth() / F->GetMaxHealth();
			if (Pct > BestPct)
			{
				BestPct = Pct;
				Best = F;
				bTie = false;
			}
			else if (FMath::IsNearlyEqual(Pct, BestPct, KINDA_SMALL_NUMBER))
			{
				bTie = true;
			}
		}
	}

	RoundTimeRemaining = RoundTimeSeconds;

	if (Best && !bTie)
	{
		ScoreRoundWin(Best, nullptr);
	}
	else
	{
		OnRoundEnded.Broadcast(nullptr, nullptr);
	}
	return true;
}

void USDMatchRules::BeginNextRound()
{
	ScoredLosers.Empty();
	RoundTimeRemaining = RoundTimeSeconds;
}