#include "SDShowdownGameMode.h"

#include "SDFighterCharacter.h"
#include "SDMannequinFighters.h"
#include "SDMatchRules.h"

ASDShowdownGameMode::ASDShowdownGameMode()
{
	// P2 placeholder: Manny is the default possessed pawn, so PIE on SD_Arena
	// yields a visible mesh-carrying fighter. Per-fighter Blueprints return in P4.
	DefaultPawnClass = ASDMannyFighter::StaticClass();
}

USDMatchRules* ASDShowdownGameMode::EnsureRules()
{
	if (!MatchRules)
	{
		MatchRules = NewObject<USDMatchRules>(this);
	}
	// Re-bind every use: the rules must always see the live world (cheap weak store).
	MatchRules->Initialize(GetWorld());
	return MatchRules;
}

void ASDShowdownGameMode::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);
	EnsureRules()->StepRound(DeltaSeconds);
}

void ASDShowdownGameMode::NotifyFighterKO(ASDFighterCharacter* Loser)
{
	EnsureRules()->NotifyFighterKO(Loser);
}