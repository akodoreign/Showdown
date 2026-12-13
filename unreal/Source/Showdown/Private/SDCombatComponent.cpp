#include "SDCombatComponent.h"

#include "Engine/DamageEvents.h"
#include "Engine/World.h"
#include "GameFramework/DamageType.h"
#include "SDFighterCharacter.h"

USDCombatComponent::USDCombatComponent()
{
	PrimaryComponentTick.bCanEverTick = false;
}

void USDCombatComponent::PerformLightAttack()
{
	TraceAndApplyDamage(LightDamage, LightCooldown);
}

void USDCombatComponent::PerformHeavyAttack()
{
	TraceAndApplyDamage(HeavyDamage, HeavyCooldown);
}

bool USDCombatComponent::TraceAndApplyDamage(float Damage, float Cooldown)
{
	AActor* Owner = GetOwner();
	UWorld* World = Owner ? Owner->GetWorld() : nullptr;
	if (!Owner || !World)
	{
		return false;
	}

	const float Now = World->GetTimeSeconds();
	if (Now < NextAttackAllowedTime)
	{
		return false;
	}
	NextAttackAllowedTime = Now + Cooldown;

	const FVector Start = Owner->GetActorLocation() + FVector(0.f, 0.f, TraceHeight);
	const FVector Direction = Owner->GetActorForwardVector();
	const FVector End = Start + Direction * AttackRange;

	FCollisionQueryParams QueryParams(TEXT("ShowdownAttackTrace"), false, Owner);

	FHitResult Hit;
	const bool bHit = World->LineTraceSingleByChannel(Hit, Start, End, ECC_Pawn, QueryParams);

	if (bHit)
	{
		if (ASDFighterCharacter* Target = Cast<ASDFighterCharacter>(Hit.GetActor()))
		{
			FPointDamageEvent DamageEvent(Damage, Hit, -Direction, UDamageType::StaticClass());
			Target->TakeDamage(Damage, DamageEvent, Owner->GetInstigatorController(), Owner);
			OnAttackHit.Broadcast(Target, Hit.ImpactPoint);
			return true;
		}
	}

	return false;
}