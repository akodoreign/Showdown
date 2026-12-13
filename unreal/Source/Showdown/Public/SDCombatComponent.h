#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "SDCombatComponent.generated.h"

DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FOnSDAttackHit, AActor*, HitTarget, FVector, ImpactPoint);

/**
 * Scaffold combat resolution: forward line trace + damage + cooldowns.
 * Replaced/augmented in P3 by socket-based hitboxes, motion warping and
 * Niagara spawn hooks — the OnAttackHit delegate is the content-side seam.
 */
UCLASS(ClassGroup = (Showdown), meta = (BlueprintSpawnableComponent))
class SHOWDOWN_API USDCombatComponent : public UActorComponent
{
	GENERATED_BODY()

public:
	USDCombatComponent();

	// Called by ASDFighterCharacter input handlers.
	void PerformLightAttack();
	void PerformHeavyAttack();

	UPROPERTY(BlueprintAssignable, Category = "Showdown|Combat")
	FOnSDAttackHit OnAttackHit;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float LightDamage = 8.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float HeavyDamage = 16.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float AttackRange = 110.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float TraceHeight = 45.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float LightCooldown = 0.35f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float HeavyCooldown = 0.7f;

private:
	float NextAttackAllowedTime = 0.f;

	bool TraceAndApplyDamage(float Damage, float Cooldown);
};