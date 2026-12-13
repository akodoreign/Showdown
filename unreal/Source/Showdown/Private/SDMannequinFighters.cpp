#include "SDMannequinFighters.h"

#include "Animation/AnimInstance.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "EngineUtils.h"
#include "Engine/World.h"
#include "Math/UnrealMathUtility.h"
#include "SDCombatComponent.h"
#include "UObject/ConstructorHelpers.h"

ASDMannyFighter::ASDMannyFighter()
{
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> MannyMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (MannyMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(MannyMesh.Object);
	}
	// Enhanced TP locomotion AnimBP (generated class). Guarded: non-fatal if absent.
	static ConstructorHelpers::FClassFinder<UAnimInstance> MannyAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (MannyAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(MannyAnimBP.Class);
	}
}

ASDQuinnFighter::ASDQuinnFighter()
{
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> QuinnMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Quinn.SKM_Quinn"));
	if (QuinnMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(QuinnMesh.Object);
	}
	// ABP_Quinn's montage slot name is not resolvable from asset strings; until a
	// real fighter AnimBP exists (P4), Quinn uses ABP_Manny's confirmed DefaultSlot.
	static ConstructorHelpers::FClassFinder<UAnimInstance> QuinnAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (QuinnAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(QuinnAnimBP.Class);
	}
}

void ASDQuinnFighter::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);

	// P3 sparring brain (stands in for the real AI opponent, P5): approach the
	// nearest living enemy, face it, and swing on a timer from neutral states.
	// Validates the full hit loop live in PIE — damage, block reduction,
	// knockback, hit-stop and hit reactions — before strikes have anims.
	if (GetCombatState() == ESDCombatState::KO)
	{
		return;
	}

	UWorld* World = GetWorld();
	if (!World || !CombatComponent)
	{
		return;
	}

	// (Re)acquire the sparring target when missing or downed.
	ASDFighterCharacter* Target = SparringTarget.Get();
	if (!Target || Target->GetCombatState() == ESDCombatState::KO)
	{
		Target = nullptr;
		float BestDistSq = TNumericLimits<float>::Max();
		for (TActorIterator<ASDFighterCharacter> It(World); It; ++It)
		{
			ASDFighterCharacter* Candidate = *It;
			if (!Candidate || Candidate == this)
			{
				continue;
			}
			if (Candidate->GetCombatState() == ESDCombatState::KO)
			{
				continue;
			}
			const float DistSq = FVector::DistSquared(Candidate->GetActorLocation(), GetActorLocation());
			if (DistSq < BestDistSq)
			{
				BestDistSq = DistSq;
				Target = Candidate;
			}
		}
		SparringTarget = Target;
	}

	if (!Target)
	{
		return;
	}

	const FVector ToTarget = Target->GetActorLocation() - GetActorLocation();
	FVector Flat = ToTarget;
	Flat.Z = 0.f;
	const float Dist = Flat.Size();
	if (Dist <= KINDA_SMALL_NUMBER)
	{
		return;
	}
	const FVector Dir = Flat / Dist;

	// Act only from neutral states so recovery frames stay authoritative.
	const ESDCombatState State = GetCombatState();
	if (State != ESDCombatState::Idle && State != ESDCombatState::Move)
	{
		return;
	}

	// Face the target so the forward attack trace can land.
	SetActorRotation(Dir.Rotation());

	if (Dist > CombatComponent->AttackRange * 0.75f)
	{
		// Occasionally halt the approach to throw from range (sparring variety —
		// exercises the projectile framework live without player input).
		const bool bActionReady = World->GetTimeSeconds() >= NextAISwingTime;
		if (bActionReady && Dist <= AIThrowMaxDist && FMath::FRand() < AISwingProjectileChance)
		{
			NextAISwingTime = World->GetTimeSeconds() + AISwingInterval;
			CombatComponent->PerformProjectileSpecial();
		}
		else
		{
			AddMovementInput(Dir, 1.f);
		}
	}
	else if (World->GetTimeSeconds() >= NextAISwingTime)
	{
		NextAISwingTime = World->GetTimeSeconds() + AISwingInterval;
		CombatComponent->PerformLightAttack();
	}
}