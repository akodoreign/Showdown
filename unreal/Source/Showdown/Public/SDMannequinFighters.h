#pragma once

#include "CoreMinimal.h"
#include "SDFighterCharacter.h"
#include "SDMannequinFighters.generated.h"

/**
 * Placeholder P2 fighters using the UE5 mannequins (Manny/Quinn) from the
 * Enhanced Third Person content pack, verified loading 131/131 under UE 5.9
 * (headless probe, 2026-12-13). Both bind ABP_Manny's locomotion + DefaultSlot
 * montage path (P3); per-fighter Blueprints and real animation return in P4.
 * Quinn doubles as the P3 sparring partner: a minimal approach-and-swing brain
 * stands in for the full AI opponent until P5.
 */

UCLASS()
class SHOWDOWN_API ASDMannyFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDMannyFighter();

	virtual void BeginPlay() override;
};

UCLASS()
class SHOWDOWN_API ASDQuinnFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDQuinnFighter();

	virtual void BeginPlay() override;
	virtual void Tick(float DeltaTime) override;

protected:
	/** Minimum seconds between AI swings — sparring pace, not attack spam. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|AI")
	float AISwingInterval = 1.4f;

	/** Chance to throw a projectile instead of closing in when the action timer fires (sparring variety). */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|AI", meta = (ClampMin = "0.0", ClampMax = "1.0"))
	float AISwingProjectileChance = 0.35f;

	/** Never throw from beyond this distance — walk in first. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|AI")
	float AIThrowMaxDist = 600.f;

private:
	float NextAISwingTime = 0.f;
	TWeakObjectPtr<ASDFighterCharacter> SparringTarget;
};