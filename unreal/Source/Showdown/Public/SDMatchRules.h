#pragma once

#include "CoreMinimal.h"
#include "UObject/Object.h"
#include "SDMatchRules.generated.h"

class ASDFighterCharacter;
class UWorld;

DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FSDMatchRoundEndedSignature, ASDFighterCharacter*, Loser, ASDFighterCharacter*, Winner);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_OneParam(FSDMatchMatchEndedSignature, ASDFighterCharacter*, Winner);

/**
 * Showdown match rules (P5 v1): round scoring, round clock and win states,
 * extracted from the game mode into a plain UObject so it is reusable (UI,
 * replays, debug) and directly constructible from headless probes.
 * Owners call Initialize(World) once, then drive it: StepRound(Dt) each tick
 * (or AdvanceRoundClock manually), NotifyFighterKO from damage paths.
 * v1 semantics:
 *  - Each KO scores one round win for a surviving opponent (Health > 0).
 *  - Duplicate KOs of an already-scored loser are ignored until that fighter
 *    recovers to full health (next round) or BeginNextRound() is called.
 *  - Round-clock timeout awards the round to the higher-health-percentage
 *    survivor; equal health is a draw (no score, clock restarts).
 *  - First to RoundsToWin wins the match; match end freezes scoring.
 */
UCLASS()
class SHOWDOWN_API USDMatchRules : public UObject
{
	GENERATED_BODY()

public:
	/** Bind the rules to a world (needed for opponent scans). Call once. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Match")
	void Initialize(UWorld* InWorld);

	/** Rounds a fighter must win to take the match. */
	UPROPERTY(EditAnywhere, BlueprintReadOnly, Category = "Showdown|Match")
	int32 RoundsToWin = 2;

	/** Training dojo mode (P5 stub): no scoring, no round clock, damage floors at TrainingFloorHealth. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Match")
	bool bTrainingMode = false;

	/** Health floor while training — fighters can be hit but never KO'd. */
	UPROPERTY(EditAnywhere, BlueprintReadOnly, Category = "Showdown|Match", meta = (ClampMin = "1.0"))
	float TrainingFloorHealth = 1.f;

	/** Seconds per round; timeout scores by remaining health percentage. */
	UPROPERTY(EditAnywhere, BlueprintReadOnly, Category = "Showdown|Match")
	float RoundTimeSeconds = 99.f;

	/** Seconds left in the current round (counts down; resets each round). */
	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Match")
	float RoundTimeRemaining = 99.f;

	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Match")
	bool bMatchOver = false;

	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Match")
	TObjectPtr<ASDFighterCharacter> MatchWinner = nullptr;

	UPROPERTY(BlueprintAssignable, Category = "Showdown|Match")
	FSDMatchRoundEndedSignature OnRoundEnded;

	UPROPERTY(BlueprintAssignable, Category = "Showdown|Match")
	FSDMatchMatchEndedSignature OnMatchEnded;

	/** Rounds won by the given fighter (0 when unknown). */
	UFUNCTION(BlueprintCallable, BlueprintPure, Category = "Showdown|Match")
	int32 GetRoundWins(AActor* Fighter) const;

	/** Score a KO: one round win for a surviving opponent; duplicate-KO guarded. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Match")
	void NotifyFighterKO(ASDFighterCharacter* Loser);

	/**
	 * Advances the round clock by Dt seconds. Returns true when this call
	 * resolved a timeout (round scored as draw or by health percentage and
	 * restarted). No-ops after match over.
	 */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Match")
	bool AdvanceRoundClock(float Dt);

	/** Per-tick drive: drops recovered losers from the KO guard, then advances the clock. */
	void StepRound(float Dt);

	/** Explicitly starts the next round: clears KO-score guards and restarts the clock. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Match")
	void BeginNextRound();

protected:
	/** Finds the surviving opponent of Loser (v1: 2-fighter matches), or nullptr. */
	ASDFighterCharacter* FindSurvivingOpponent(const ASDFighterCharacter* Loser) const;

	void ScoreRoundWin(ASDFighterCharacter* Winner, ASDFighterCharacter* Loser);

	TWeakObjectPtr<UWorld> RulesWorld;

	UPROPERTY()
	TMap<TWeakObjectPtr<ASDFighterCharacter>, int32> RoundWins;

	/** Losers already scored this round; cleared as they recover to full health. */
	TSet<TWeakObjectPtr<ASDFighterCharacter>> ScoredLosers;
};