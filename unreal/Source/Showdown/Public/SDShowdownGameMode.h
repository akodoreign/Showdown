#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "SDShowdownGameMode.generated.h"

class ASDFighterCharacter;
class USDMatchRules;

/**
 * Showdown game mode: P2 placeholder default pawn + lifecycle owner of the
 * match rules. All scoring/clock/win state lives in USDMatchRules (a plain
 * UObject — reusable by UI/replays and directly constructible from headless
 * probes); this mode is a thin wrapper that lazily creates the rules, keeps
 * its world binding fresh, forwards KO notifications from the fighter damage
 * path, and drives StepRound every frame.
 */
UCLASS()
class SHOWDOWN_API ASDShowdownGameMode : public AGameModeBase
{
	GENERATED_BODY()

public:
	ASDShowdownGameMode();

	virtual void Tick(float DeltaSeconds) override;

	/** The live match rules (created on first use). */
	UFUNCTION(BlueprintPure, Category = "Showdown|Match")
	USDMatchRules* GetMatchRules() const { return MatchRules; }

	/** Forwards a fighter KO to the match rules (fighter damage path calls this). */
	void NotifyFighterKO(ASDFighterCharacter* Loser);

private:
	/** Creates the rules if needed and re-binds the world binding (cheap). */
	USDMatchRules* EnsureRules();

	UPROPERTY()
	TObjectPtr<USDMatchRules> MatchRules = nullptr;
};