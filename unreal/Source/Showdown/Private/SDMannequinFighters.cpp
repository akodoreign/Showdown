#include "SDMannequinFighters.h"

#include "Animation/AnimInstance.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "EngineUtils.h"
#include "Engine/World.h"
#include "Math/UnrealMathUtility.h"
#include "SDCombatComponent.h"
#include "SDMoveDescriptor.h"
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

	// Data-driven move keys (/Game/DataMoves descriptors, P5 framework).
	LightMoveName = TEXT("MannyLightSwing");
	HeavyMoveName = TEXT("MannyHeavySwing");
	ThrowMoveName = TEXT("MannyThrow");
	FighterTag = TEXT("Manny");
}

void ASDMannyFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework). The keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes him.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_MannyLightSwing.DA_MannyLightSwing"),
			TEXT("/Game/DataMoves/DA_MannyHeavySwing.DA_MannyHeavySwing"),
			TEXT("/Game/DataMoves/DA_MannyThrow.DA_MannyThrow"),
		};
		for (const TCHAR* Path : MovePaths)
		{
			if (USDMoveDescriptor* Move = Cast<USDMoveDescriptor>(FSoftObjectPath(Path).TryLoad()))
			{
				CombatComponent->Moves.Add(Move);
			}
		}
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

	// Data-driven move keys (/Game/DataMoves descriptors, P5 framework).
	LightMoveName = TEXT("QuinnLightSwing");
	ThrowMoveName = TEXT("QuinnThrow");
	FighterTag = TEXT("Quinn");
}

void ASDQuinnFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework). The Tick brain falls back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes him.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_QuinnLightSwing.DA_QuinnLightSwing"),
			TEXT("/Game/DataMoves/DA_QuinnThrow.DA_QuinnThrow"),
		};
		for (const TCHAR* Path : MovePaths)
		{
			if (USDMoveDescriptor* Move = Cast<USDMoveDescriptor>(FSoftObjectPath(Path).TryLoad()))
			{
				CombatComponent->Moves.Add(Move);
			}
		}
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
			// Data-driven first; direct call is the missing-asset fallback.
			if (!CombatComponent->PerformMoveByName(ThrowMoveName))
			{
				CombatComponent->PerformProjectileSpecial();
			}
		}
		else
		{
			AddMovementInput(Dir, 1.f);
		}
	}
	else if (World->GetTimeSeconds() >= NextAISwingTime)
	{
		NextAISwingTime = World->GetTimeSeconds() + AISwingInterval;
		// Data-driven first; direct call is the missing-asset fallback.
		if (!CombatComponent->PerformMoveByName(LightMoveName))
		{
			CombatComponent->PerformLightAttack();
		}
	}
}

ASDInkswornFighter::ASDInkswornFighter()
{
	// Placeholder rig until the MetaHuman+decal pass: broad 1.05 build on Manny's mesh
	// (fighter brief §2.3), ABP_Manny's confirmed DefaultSlot montage path (Quinn pattern).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> InkswornMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (InkswornMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(InkswornMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> InkswornAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (InkswornAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(InkswornAnimBP.Class);
	}
	SetActorScale3D(FVector(1.05f, 1.05f, 1.05f));

	// Brawler tuning: slightly sturdier, faster hands (brief: close-range pressure).
	MaxHealth = 110.f;
	LightRecoverySeconds = 0.3f;
	HeavyRecoverySeconds = 0.55f;

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 16).
	LightMoveName = TEXT("InkswornLightPalm");
	HeavyMoveName = TEXT("InkswornFireFistRise");
	ThrowMoveName = TEXT("InkswornRavenPalm");
	FighterTag = TEXT("Inksworn");
}

void ASDInkswornFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes him.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_InkswornLightPalm.DA_InkswornLightPalm"),
			TEXT("/Game/DataMoves/DA_InkswornFireFistRise.DA_InkswornFireFistRise"),
			TEXT("/Game/DataMoves/DA_InkswornRavenPalm.DA_InkswornRavenPalm"),
		};
		for (const TCHAR* Path : MovePaths)
		{
			if (USDMoveDescriptor* Move = Cast<USDMoveDescriptor>(FSoftObjectPath(Path).TryLoad()))
			{
				CombatComponent->Moves.Add(Move);
			}
		}
	}
}