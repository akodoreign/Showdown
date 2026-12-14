#pragma once

#include "CoreMinimal.h"
#include "UObject/Object.h"
#include "SDBracket.generated.h"

/** One matchup in a bracket round. Empty strings = bye slot / undecided side. */
USTRUCT(BlueprintType)
struct FSDBracketMatch
{
	GENERATED_BODY()

	UPROPERTY(EditAnywhere, BlueprintReadOnly, Category = "Bracket")
	FString PlayerA;

	UPROPERTY(EditAnywhere, BlueprintReadOnly, Category = "Bracket")
	FString PlayerB;

	/** Winner name once decided; empty while pending. */
	UPROPERTY(EditAnywhere, BlueprintReadOnly, Category = "Bracket")
	FString Winner;

	bool IsDecided() const { return Winner != TEXT(""); }
};

/**
 * Single-elimination tournament bracket (P5 v1): pure data + logic on a plain
 * UObject — same construction pattern as USDMatchRules, so headless probes can
 * build/submit/drive it directly and UI/match flow can reuse it later.
 * Fighter identity is name-string based for now (placeholder fighters carry
 * ASDFighterCharacter::Identity.DisplayName; real roster identities land with P4).
 * Odd field sizes get byes: a match against an empty slot auto-advances its
 * occupant at build time (and cascades through later rounds).
 */
UCLASS()
class SHOWDOWN_API USDBracket : public UObject
{
	GENERATED_BODY()

public:
	/** Build a fresh bracket from the fighter list (order = seeding order). */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Bracket")
	void BuildBracket(const TArray<FString>& FighterNames);

	/**
	 * Record a finished matchup in the current (earliest undecided) round.
	 * Rejects unknown pairings / wrong winners; propagates the winner and
	 * resolves any byes the result creates. Returns false when rejected.
	 */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Bracket")
	bool SubmitResult(const FString& WinnerName, const FString& LoserName);

	/** Number of rounds in the bracket (0 before BuildBracket). */
	UFUNCTION(BlueprintPure, Category = "Showdown|Bracket")
	int32 GetNumRounds() const { return Rounds.Num(); }

	/** Match at (RoundIdx, MatchIdx); default-constructed struct when out of bounds. */
	UFUNCTION(BlueprintPure, Category = "Showdown|Bracket")
	FSDBracketMatch GetMatch(int32 RoundIdx, int32 MatchIdx) const;

	/** Champion name once the bracket is complete; empty otherwise. */
	UFUNCTION(BlueprintPure, Category = "Showdown|Bracket")
	FString GetChampion() const;

	UFUNCTION(BlueprintPure, Category = "Showdown|Bracket")
	bool IsComplete() const;

	/** Earliest round with an undecided match (last round when finished). */
	UFUNCTION(BlueprintPure, Category = "Showdown|Bracket")
	int32 GetCurrentRoundIndex() const;

protected:
	void PropagateAutoByes(int32 RoundIdx);
	void AdvanceWinner(int32 FromRound, int32 FromMatch, const FString& WinnerName);

	/** True when every feeder match of (RoundIdx, MatchIdx) is decided or unplayable padding.
	 *  A one-sided match only counts as a bye once its feeders can never fill the empty side. */
	bool AreFeedersResolved(int32 RoundIdx, int32 MatchIdx) const;

	/** Rounds of matches; Rounds[r][m] = the m-th matchup of round r.
	 *  Plain (non-UPROPERTY) on purpose: UHT forbids nested TArray values, and
	 *  FSDBracketMatch holds no UObject pointers, so no GC registration is needed.
	 *  All access flows through the BlueprintCallable/Pure API below. */
	TArray<TArray<FSDBracketMatch>> Rounds;
};