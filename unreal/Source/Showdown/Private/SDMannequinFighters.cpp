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
	// Placeholder identity — scaffold test fighter, NOT a roster character.
	Identity.DisplayName = TEXT("Manny");
	Identity.Title = TEXT("Scaffold placeholder");
	ApplyIdentityScale();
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
	// Placeholder identity — scaffold sparring partner, NOT a roster character.
	Identity.DisplayName = TEXT("Quinn");
	Identity.Title = TEXT("Scaffold placeholder");
	ApplyIdentityScale();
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

ASDTogashiYosaiFighter::ASDTogashiYosaiFighter()
{
	// Placeholder rig until the MetaHuman+decal pass (Manny mesh + confirmed DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> YosaiMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (YosaiMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(YosaiMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> YosaiAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (YosaiAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(YosaiAnimBP.Class);
	}

	// Brawler tuning: slightly sturdier, faster hands (brief: close-range pressure).
	MaxHealth = 110.f;
	LightRecoverySeconds = 0.3f;
	HeavyRecoverySeconds = 0.55f;

	// Retained identity record — verbatim from js/roster.js entry 'yosai' + js/body-scale.js
	// (user decision 2026-12-15: identity data carries over; assets are rebuilt). Authoritative
	// table: unreal/docs/fighter-identities.md.
	Identity.DisplayName = TEXT("Togashi Yosai");
	Identity.Title = TEXT("Tattooed Monk of the Dragon");
	Identity.ClanName = TEXT("Dragon");
	Identity.WeaponClass = TEXT("fists");
	Identity.HeightMeters = 1.9558f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 1.04f;    // old roster pose scale (reference only)
	Identity.BuildScale = 1.05f;     // old roster build (future morph/proportion pass input)
	Identity.Sex = TEXT("M");        // INFERRED — source records no sex field; confirm with user
	ApplyIdentityScale();            // 1.9558 / 1.78 ≈ 1.099 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 16). Internal
	// key/asset names keep the working name until the kit-authoring pass realigns them to
	// the retained move list (Dragon's Breath / Arrowroot / Fire Fist / Raven Tattoo).
	LightMoveName = TEXT("InkswornLightPalm");
	HeavyMoveName = TEXT("InkswornFireFistRise");
	ThrowMoveName = TEXT("InkswornRavenPalm");
}

void ASDTogashiYosaiFighter::BeginPlay()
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

ASDHirumaNatsukoFighter::ASDHirumaNatsukoFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> NatsukoMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (NatsukoMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(NatsukoMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> NatsukoAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (NatsukoAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(NatsukoAnimBP.Class);
	}

	// Scout tuning: quick hands for pokes; her old-game walk advantage (2.6) maps to a
	// future movement-tuning pass — recovery here marks the fast attack cadence.
	MaxHealth = 100.f;
	LightRecoverySeconds = 0.32f;
	HeavyRecoverySeconds = 0.6f;

	// Retained identity record — verbatim from js/roster.js entry 'natsuko' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #1.
	Identity.DisplayName = TEXT("Hiruma Natsuko");
	Identity.Title = TEXT("Scout of the Kaiu Wall");
	Identity.ClanName = TEXT("Crab");
	Identity.WeaponClass = TEXT("yari");
	Identity.HeightMeters = 1.9050f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 0.95f;    // old roster pose scale (reference only)
	Identity.BuildScale = 0.95f;     // slender build — future morph/proportion pass input
	Identity.Sex = TEXT("F");        // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();            // 1.9050 / 1.78 ≈ 1.070 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 19). Her throw
	// is the signature RETURNING SPEAR: projectile type with bProjectileRecalls = true.
	LightMoveName = TEXT("NatsukoQuickThrust");
	HeavyMoveName = TEXT("NatsukoSweepingArc");
	ThrowMoveName = TEXT("NatsukoThrownSpear");
}

void ASDHirumaNatsukoFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes her.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_NatsukoQuickThrust.DA_NatsukoQuickThrust"),
			TEXT("/Game/DataMoves/DA_NatsukoSweepingArc.DA_NatsukoSweepingArc"),
			TEXT("/Game/DataMoves/DA_NatsukoThrownSpear.DA_NatsukoThrownSpear"),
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


ASDKakitaRenseiFighter::ASDKakitaRenseiFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> RenseiMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (RenseiMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(RenseiMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> RenseiAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (RenseiAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(RenseiAnimBP.Class);
	}

	// Duelist tuning: fastest hands on the roster, slightly frail — burst rushdown identity.
	MaxHealth = 95.f;
	LightRecoverySeconds = 0.28f;
	HeavyRecoverySeconds = 0.5f;

	// Retained identity record — verbatim from js/roster.js entry 'rensei' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #2.
	Identity.DisplayName = TEXT("Kakita Rensei");
	Identity.Title = TEXT("Duelist of the Kakita Academy");
	Identity.ClanName = TEXT("Crane");
	Identity.WeaponClass = TEXT("katana");
	Identity.HeightMeters = 1.7272f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 0.97f;    // old roster pose scale (reference only)
	Identity.BuildScale = 0.88f;     // slender duelist build — future morph pass input
	Identity.Sex = TEXT("M");        // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();            // 1.7272 / 1.78 ≈ 0.970 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 20). The throw/special
	// key carries his signature IAI RUSH as a long-lunge melee dash; Focus-stack damage/distance
	// scaling lands in the next increment (stacks -> burst), per brief §1 row 2.
	LightMoveName = TEXT("RenseiQuickCut");
	HeavyMoveName = TEXT("RenseiHeavySlash");
	ThrowMoveName = TEXT("RenseiIaiRush");
}

void ASDKakitaRenseiFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes him.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_RenseiQuickCut.DA_RenseiQuickCut"),
			TEXT("/Game/DataMoves/DA_RenseiHeavySlash.DA_RenseiHeavySlash"),
			TEXT("/Game/DataMoves/DA_RenseiIaiRush.DA_RenseiIaiRush"),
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


void ASDKakitaRenseiFighter::Tick(float DeltaSeconds)
{
	Super::Tick(DeltaSeconds);

	// Passive focus accumulation — only while alive and below the cap.
	if (GetCombatState() == ESDCombatState::KO || FocusStacks >= FocusStackMax)
	{
		FocusAccumulator = 0.f;
		return;
	}
	FocusAccumulator += DeltaSeconds;
	while (FocusAccumulator >= FocusGainIntervalSeconds && FocusStacks < FocusStackMax)
	{
		FocusAccumulator -= FocusGainIntervalSeconds;
		++FocusStacks;
	}
	if (FocusStacks >= FocusStackMax)
	{
		FocusAccumulator = 0.f;
	}
}

void ASDKakitaRenseiFighter::OnThrowProjectile()
{
	// No stacks: base data-driven iai dash path (asset values, nothing spent).
	if (FocusStacks <= 0)
	{
		Super::OnThrowProjectile();
		return;
	}
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	const int32 StacksSpent = FocusStacks;
	FocusStacks = 0;
	FocusAccumulator = 0.f;

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + HeavyRecoverySeconds;

	// Scaling: the floor mirrors DA_RenseiIaiRush (20 dmg / 350 lunge) so the zero-stack dash
	// and a one-stack focus iai stay comparable; every spent stack adds on top of both.
	const float Damage = 20.f + IaiDamagePerStack * static_cast<float>(StacksSpent);
	const float LungeSpeed = 350.f + IaiLungePerStack * static_cast<float>(StacksSpent);
	CombatComponent->PerformScaledMeleeAttack(Damage, HeavyRecoverySeconds, LungeSpeed);
}

void ASDKakitaRenseiFighter::HandleRoundReset()
{
	// Per-round resource clear: focus stacks never carry across rounds.
	FocusStacks = 0;
	FocusAccumulator = 0.f;
	Super::HandleRoundReset();
}

void ASDKakitaRenseiFighter::GainFocusStack()
{
	FocusStacks = FMath::Min(FocusStacks + 1, FocusStackMax);
}


ASDKitsukiGendoFighter::ASDKitsukiGendoFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> GendoMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (GendoMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(GendoMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> GendoAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (GendoAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(GendoAnimBP.Class);
	}

	// Tactician tuning: mid cadence, slightly sturdier than base — measured all-rounder.
	MaxHealth = 105.f;
	LightRecoverySeconds = 0.38f;
	HeavyRecoverySeconds = 0.65f;

	// Retained identity record — verbatim from js/roster.js entry 'gendo' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #3.
	Identity.DisplayName = TEXT("Kitsuki Gendo");
	Identity.Title = TEXT("Magistrate of the Dragon");
	Identity.ClanName = TEXT("Dragon");
	Identity.WeaponClass = TEXT("bo+jitte");
	Identity.HeightMeters = 1.8034f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 1.0f;     // old roster pose scale (reference only)
	Identity.BuildScale = 0.95f;     // future morph/proportion pass input
	Identity.Sex = TEXT("M");        // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();            // 1.8034 / 1.78 ≈ 1.013 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 22). Special key
	// carries the flurry-payoff dash; the Deduce buff → scaling layer is the next increment
	// (Rensei focus-stacks pattern), per brief §1 row 3.
	LightMoveName = TEXT("GendoBoStrike");
	HeavyMoveName = TEXT("GendoJitteBash");
	ThrowMoveName = TEXT("GendoFlurryPayoff");
}

void ASDKitsukiGendoFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes him.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_GendoBoStrike.DA_GendoBoStrike"),
			TEXT("/Game/DataMoves/DA_GendoJitteBash.DA_GendoJitteBash"),
			TEXT("/Game/DataMoves/DA_GendoFlurryPayoff.DA_GendoFlurryPayoff"),
		};
		for (const TCHAR* Path : MovePaths)
		{
			if (USDMoveDescriptor* Move = Cast<USDMoveDescriptor>(FSoftObjectPath(Path).TryLoad()))
			{
				CombatComponent->Moves.Add(Move);
			}
		}
	}

	// Deduce v1 wiring: every clean melee connect deepens the read (blocked hits / KO'd
	// targets skip inside the listener). RemoveAll first = idempotent even on a repeated BeginPlay.
	if (CombatComponent)
	{
		CombatComponent->OnAttackHit.RemoveAll(this);
		CombatComponent->OnAttackHit.AddDynamic(this, &ASDKitsukiGendoFighter::HandleAttackHit);
	}
}


void ASDKitsukiGendoFighter::HandleAttackHit(AActor* HitTargetRaw, FVector ImpactPoint)
{
	(void)ImpactPoint;

	// Blocked hits and already-KO'd targets don't deepen the read; non-fighter hits (none today) skip.
	ASDFighterCharacter* HitTarget = Cast<ASDFighterCharacter>(HitTargetRaw);
	if (!HitTarget || HitTarget == this)
	{
		return;
	}
	const ESDCombatState TargetState = HitTarget->GetCombatState();
	if (TargetState == ESDCombatState::Block || TargetState == ESDCombatState::KO)
	{
		return;
	}
	GainDeduceStack();
}

void ASDKitsukiGendoFighter::GainDeduceStack()
{
	DeduceStacks = FMath::Min(DeduceStacks + 1, DeduceStackMax);
}

void ASDKitsukiGendoFighter::OnThrowProjectile()
{
	// No stacks: base data-driven flurry-payoff path (asset values, nothing spent).
	if (DeduceStacks <= 0)
	{
		Super::OnThrowProjectile();
		return;
	}
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	const int32 StacksSpent = DeduceStacks;
	DeduceStacks = 0;

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + HeavyRecoverySeconds;

	// Scaling: floor mirrors DA_GendoFlurryPayoff (22 dmg / 300 lunge); every spent stack adds.
	const float Damage = 22.f + FlurryDamagePerStack * static_cast<float>(StacksSpent);
	const float LungeSpeed = 300.f + FlurryLungePerStack * static_cast<float>(StacksSpent);
	CombatComponent->PerformScaledMeleeAttack(Damage, HeavyRecoverySeconds, LungeSpeed);
}

void ASDKitsukiGendoFighter::HandleRoundReset()
{
	// Per-round resource clear: Deduce stacks never carry across rounds.
	DeduceStacks = 0;
	Super::HandleRoundReset();
}


ASDIsawaHarukiFighter::ASDIsawaHarukiFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> HarukiMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (HarukiMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(HarukiMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> HarukiAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (HarukiAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(HarukiAnimBP.Class);
	}

	// Zoner tuning: deliberate casts, slightly frail — temple mage at range.
	MaxHealth = 95.f;
	LightRecoverySeconds = 0.4f;
	HeavyRecoverySeconds = 0.7f;

	// Retained identity record — verbatim from js/roster.js entry 'haruki' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #5.
	Identity.DisplayName = TEXT("Isawa Haruki");
	Identity.Title = TEXT("Shugenja of the Phoenix");
	Identity.ClanName = TEXT("Phoenix");
	Identity.WeaponClass = TEXT("bo");
	Identity.HeightMeters = 1.6764f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 0.98f;    // old roster pose scale (reference only)
	Identity.BuildScale = 0.9f;      // slender build — future morph pass input
	// Sex UNKNOWN: the source records none and bust art gives no read — stored as NAME_None
	// rather than guessed (fighter-identities.md flags her for user confirmation).
	ApplyIdentityScale();            // 1.6764 / 1.78 ≈ 0.942 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 24). The special
	// key carries the elemental fire bolt (projectile DA on the proven framework); element
	// variety + chip-heal are later increments per brief §1 row 5.
	LightMoveName = TEXT("HarukiStaffPoke");
	HeavyMoveName = TEXT("HarukiGalePush");
	ThrowMoveName = TEXT("HarukiFireBolt");
}

void ASDIsawaHarukiFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes her.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_HarukiStaffPoke.DA_HarukiStaffPoke"),
			TEXT("/Game/DataMoves/DA_HarukiGalePush.DA_HarukiGalePush"),
			TEXT("/Game/DataMoves/DA_HarukiFireBolt.DA_HarukiFireBolt"),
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


ASDAkodoShizueFighter::ASDAkodoShizueFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> ShizueMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (ShizueMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(ShizueMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> ShizueAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (ShizueAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(ShizueAnimBP.Class);
	}

	// Charge/pressure tuning: aggressive cadence, sturdier than the duelists — a Lion officer.
	MaxHealth = 105.f;
	LightRecoverySeconds = 0.32f;
	HeavyRecoverySeconds = 0.6f;

	// Retained identity record — verbatim from js/roster.js entry 'shizue' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #4.
	Identity.DisplayName = TEXT("Akodo Shizue");
	Identity.Title = TEXT("Tactician of the Lion");
	Identity.ClanName = TEXT("Lion");
	Identity.WeaponClass = TEXT("katana");
	Identity.HeightMeters = 1.651f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 1.02f;   // old roster pose scale (reference only)
	Identity.BuildScale = 1.0f;     // standard build — future morph pass input
	Identity.Sex = TEXT("F");       // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();           // 1.651 / 1.78 ≈ 0.9275 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 25). The special
	// key carries the Lion's Charge rush; poise ("armor-through-attacks") + Command/Roar buff
	// increments are later per brief §1 row 4.
	LightMoveName = TEXT("ShizueLungeCut");
	HeavyMoveName = TEXT("ShizueFlameSlash");
	ThrowMoveName = TEXT("ShizueLionsCharge");
}

void ASDAkodoShizueFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes her.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_ShizueLungeCut.DA_ShizueLungeCut"),
			TEXT("/Game/DataMoves/DA_ShizueFlameSlash.DA_ShizueFlameSlash"),
			TEXT("/Game/DataMoves/DA_ShizueLionsCharge.DA_ShizueLionsCharge"),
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


ASDShosuroMitsueFighter::ASDShosuroMitsueFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> MitsueMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (MitsueMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(MitsueMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> MitsueAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (MitsueAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(MitsueAnimBP.Class);
	}

	// Trickster tuning: quick hands, lighter frame — mixup pressure over raw power.
	MaxHealth = 90.f;
	LightRecoverySeconds = 0.3f;
	HeavyRecoverySeconds = 0.55f;

	// Retained identity record — verbatim from js/roster.js entry 'mitsue' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #6.
	Identity.DisplayName = TEXT("Shosuro Mitsue");
	Identity.Title = TEXT("Shinobi of Many Faces");
	Identity.ClanName = TEXT("Scorpion");
	Identity.WeaponClass = TEXT("tanto");
	Identity.HeightMeters = 1.651f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 0.96f;   // old roster pose scale (reference only)
	Identity.BuildScale = 0.86f;    // slight frame — future morph pass input
	Identity.Sex = TEXT("F");       // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();           // 1.651 / 1.78 ≈ 0.9275 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 26). The special
	// key carries the shuriken fan as a single projectile v1 (spread is a later increment);
	// poison stacking + Vanish teleport follow per brief §1 row 6.
	LightMoveName = TEXT("MitsueTantoSlash");
	HeavyMoveName = TEXT("MitsuePoisonEdge");
	ThrowMoveName = TEXT("MitsueShurikenFan");
}

void ASDShosuroMitsueFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes her.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_MitsueTantoSlash.DA_MitsueTantoSlash"),
			TEXT("/Game/DataMoves/DA_MitsuePoisonEdge.DA_MitsuePoisonEdge"),
			TEXT("/Game/DataMoves/DA_MitsueShurikenFan.DA_MitsueShurikenFan"),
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


ASDIdeTamotsuFighter::ASDIdeTamotsuFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> TamotsuMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (TamotsuMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(TamotsuMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> TamotsuAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (TamotsuAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(TamotsuAnimBP.Class);
	}

	// Ranged harasser tuning: deliberate draw cadence, sturdy horse-lord frame.
	MaxHealth = 100.f;
	LightRecoverySeconds = 0.42f;
	HeavyRecoverySeconds = 0.75f;

	// Retained identity record — verbatim from js/roster.js entry 'tamotsu' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md #7.
	Identity.DisplayName = TEXT("Ide Tamotsu");
	Identity.Title = TEXT("Emissary of the Unicorn");
	Identity.ClanName = TEXT("Unicorn");
	Identity.WeaponClass = TEXT("yumi");
	Identity.HeightMeters = 1.8288f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 1.0f;     // old roster pose scale (reference only)
	Identity.BuildScale = 1.18f;     // broad horse-lord build — future morph pass input
	Identity.Sex = TEXT("M");        // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();            // 1.8288 / 1.78 ≈ 1.0274 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 27). Roster's first
	// full-projectile kit: light = fast arrow, heavy = heavy arrow, special = Barter Coin lob
	// (the stun effect is a later increment per brief §1 row 7).
	LightMoveName = TEXT("TamotsuArrowShot");
	HeavyMoveName = TEXT("TamotsuHeavyArrow");
	ThrowMoveName = TEXT("TamotsuBarterCoin");
}

void ASDIdeTamotsuFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes him.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_TamotsuArrowShot.DA_TamotsuArrowShot"),
			TEXT("/Game/DataMoves/DA_TamotsuHeavyArrow.DA_TamotsuHeavyArrow"),
			TEXT("/Game/DataMoves/DA_TamotsuBarterCoin.DA_TamotsuBarterCoin"),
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


ASDSayoFighter::ASDSayoFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> SayoMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (SayoMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(SayoMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> SayoAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (SayoAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(SayoAnimBP.Class);
	}

	// Attrition tuning: measured mid cadence — the river outlasts you.
	MaxHealth = 98.f;
	LightRecoverySeconds = 0.36f;
	HeavyRecoverySeconds = 0.62f;

	// Retained identity record — verbatim from js/roster.js entry 'sayo' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md row 8.
	Identity.DisplayName = TEXT("Sayo");
	Identity.Title = TEXT("Wave-Woman Herbalist");
	Identity.ClanName = TEXT("Ronin");
	Identity.WeaponClass = TEXT("katana");
	Identity.HeightMeters = 1.6256f; // canonical standing height (js/body-scale.js) — shortest on roster
	Identity.ScaleFactor = 0.9f;     // old roster pose scale (reference only)
	Identity.BuildScale = 0.85f;     // slight frame — future morph pass input
	Identity.Sex = TEXT("F");        // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();            // 1.6256 / 1.78 ≈ 0.9133 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 28). Special key
	// carries the Bitter Root poison lob; Field Dressing heal + true counter are later
	// increments per brief §1 row 8.
	LightMoveName = TEXT("SayoWindCut");
	HeavyMoveName = TEXT("SayoWolfBite");
	ThrowMoveName = TEXT("SayoBitterRoot");
}

void ASDSayoFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes her.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_SayoWindCut.DA_SayoWindCut"),
			TEXT("/Game/DataMoves/DA_SayoWolfBite.DA_SayoWolfBite"),
			TEXT("/Game/DataMoves/DA_SayoBitterRoot.DA_SayoBitterRoot"),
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


ASDHidaSachikoFighter::ASDHidaSachikoFighter()
{
	// Placeholder rig until the MetaHuman pass (Manny mesh + ABP_Manny DefaultSlot path).
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> SachikoMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (SachikoMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(SachikoMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> SachikoAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (SachikoAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(SachikoAnimBP.Class);
	}

	// Heavy tank tuning: sturdiest on the roster, deliberate club cadence — the wall does not hurry.
	MaxHealth = 115.f;
	LightRecoverySeconds = 0.6f;
	HeavyRecoverySeconds = 0.9f;

	// Retained identity record — verbatim from js/roster.js entry 'sachiko' + js/body-scale.js
	// (user decision 2026-12-15). Authoritative table: unreal/docs/fighter-identities.md row 10.
	Identity.DisplayName = TEXT("Hida Sachiko");
	Identity.Title = TEXT("Veteran of the Wall");
	Identity.ClanName = TEXT("Crab");
	Identity.WeaponClass = TEXT("tetsubo");
	Identity.HeightMeters = 1.8542f; // canonical standing height (js/body-scale.js)
	Identity.ScaleFactor = 1.0f;     // old roster pose scale (reference only)
	Identity.BuildScale = 1.22f;     // heaviest build on roster — future morph pass input
	Identity.Sex = TEXT("F");        // source-recorded (dialogue bust art), not inferred
	ApplyIdentityScale();            // 1.8542 / 1.78 ≈ 1.0417 uniform scale

	// Data-driven move keys (/Game/DataMoves descriptors — authored by probe 29). Special key
	// carries the Quake Slam; armor buff + guard-break property are later increments (poise
	// system shared with Shizue's charge per brief rows 4/10).
	LightMoveName = TEXT("SachikoWallPoke");
	HeavyMoveName = TEXT("SachikoTetsuboCrush");
	ThrowMoveName = TEXT("SachikoQuakeSlam");
}

void ASDHidaSachikoFighter::BeginPlay()
{
	Super::BeginPlay();

	// Data-driven move assets (P5 framework); keybind handlers fall back to direct
	// component calls when a descriptor is missing, so a lost asset never mutes her.
	if (CombatComponent && CombatComponent->Moves.Num() == 0)
	{
		static const TCHAR* const MovePaths[] = {
			TEXT("/Game/DataMoves/DA_SachikoWallPoke.DA_SachikoWallPoke"),
			TEXT("/Game/DataMoves/DA_SachikoTetsuboCrush.DA_SachikoTetsuboCrush"),
			TEXT("/Game/DataMoves/DA_SachikoQuakeSlam.DA_SachikoQuakeSlam"),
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
