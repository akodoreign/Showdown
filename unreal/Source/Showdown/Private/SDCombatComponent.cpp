#include "SDCombatComponent.h"

#include "Animation/AnimInstance.h"
#include "Animation/AnimSequence.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/DamageEvents.h"
#include "Engine/World.h"
#include "GameFramework/DamageType.h"
#include "Kismet/GameplayStatics.h"
#include "NiagaraFunctionLibrary.h"
#include "NiagaraSystem.h"
#include "SDProjectileActor.h"
#include "SDFighterCharacter.h"

namespace SDCombatAnimCatalog
{
	// Keys map to imported Lyra-pack AnimSequences under /Game/Animation/Lyra.
	// HitReactions: Front has Lgt/Med/Hvy; Back/Left/Right ship Lgt/Med only.
	static const TMap<FString, FString>& Entries()
	{
		static const TMap<FString, FString> Catalog = {
			{ TEXT("HitReact_Front_Lgt"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Front_Lgt_01") },
			{ TEXT("HitReact_Front_Med"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Front_Med_01") },
			{ TEXT("HitReact_Front_Hvy"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Front_Hvy_01") },
			{ TEXT("HitReact_Back_Lgt"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Back_Lgt_01") },
			{ TEXT("HitReact_Back_Med"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Back_Med_01") },
			{ TEXT("HitReact_Left_Lgt"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Left_Lgt_01") },
			{ TEXT("HitReact_Left_Med"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Left_Med_01") },
			{ TEXT("HitReact_Right_Lgt"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Right_Lgt_01") },
			{ TEXT("HitReact_Right_Med"), TEXT("/Game/Animation/Lyra/HitReactions/MM_HitReact_Right_Med_01") },
			{ TEXT("Dash_Front"), TEXT("/Game/Animation/Lyra/Dash/MM_Dash_Forward") },
			{ TEXT("Dash_Back"), TEXT("/Game/Animation/Lyra/Dash/MM_Dash_Backward") },
			{ TEXT("Dash_Left"), TEXT("/Game/Animation/Lyra/Dash/MM_Dash_Left") },
			{ TEXT("Dash_Right"), TEXT("/Game/Animation/Lyra/Dash/MM_Dash_Right") },
			{ TEXT("Death_Front"), TEXT("/Game/Animation/Lyra/death/MM_Death_Front_01") },
			{ TEXT("Death_Back"), TEXT("/Game/Animation/Lyra/death/MM_Death_Back_01") },
			{ TEXT("Death_Left"), TEXT("/Game/Animation/Lyra/death/MM_Death_Left_01") },
			{ TEXT("Death_Right"), TEXT("/Game/Animation/Lyra/death/MM_Death_Right_01") },
		};
		return Catalog;
	}
}

USDCombatComponent::USDCombatComponent()
{
	PrimaryComponentTick.bCanEverTick = false;
}

void USDCombatComponent::PerformLightAttack()
{
	TraceAndApplyDamage(LightDamage, LightCooldown, LightLungeSpeed);
}

void USDCombatComponent::PerformHeavyAttack()
{
	TraceAndApplyDamage(HeavyDamage, HeavyCooldown, HeavyLungeSpeed);
}

ASDProjectileActor* USDCombatComponent::PerformProjectileSpecial()
{
	AActor* Owner = GetOwner();
	UWorld* World = Owner ? Owner->GetWorld() : nullptr;
	if (!Owner || !World)
	{
		return nullptr;
	}
	if (ASDFighterCharacter* Fighter = Cast<ASDFighterCharacter>(Owner))
	{
		if (Fighter->GetCombatState() == ESDCombatState::KO)
		{
			return nullptr;
		}
	}

	const float Now = World->GetTimeSeconds();
	if (Now < NextProjectileAllowedTime)
	{
		return nullptr;
	}
	NextProjectileAllowedTime = Now + ProjectileCooldown;

	FSDProjectileSpawnDesc Desc;
	Desc.Owner = Owner;
	Desc.StartLocation = Owner->GetActorLocation()
		+ Owner->GetActorForwardVector() * ProjectileMuzzleOffset
		+ FVector(0.f, 0.f, TraceHeight);
	Desc.Direction = Owner->GetActorForwardVector();
	Desc.Speed = ProjectileSpeed;
	Desc.Damage = ProjectileDamage;
	Desc.LifetimeSeconds = ProjectileLifetime;
	Desc.SphereRadius = ProjectileRadius;
	Desc.MaxHits = 1;
	return ASDProjectileActor::SpawnSDProjectile(World, Desc);
}

bool USDCombatComponent::PerformScaledMeleeAttack(float Damage, float CooldownSeconds, float LungeSpeed)
{
	// Rensei focus-iai seam: caller-supplied scale on the proven trace path (same contract as
	// the melee descriptor branch — cooldown gates via NextAttackAllowedTime inside).
	return TraceAndApplyDamage(Damage, CooldownSeconds, LungeSpeed);
}

bool USDCombatComponent::PerformMoveByName(FName MoveName)
{
	AActor* Owner = GetOwner();
	UWorld* World = Owner ? Owner->GetWorld() : nullptr;
	if (!Owner || !World)
	{
		return false;
	}

	const USDMoveDescriptor* Move = nullptr;
	for (const TObjectPtr<USDMoveDescriptor>& Candidate : Moves)
	{
		if (Candidate && Candidate->MoveName == MoveName)
		{
			Move = Candidate;
			break;
		}
	}
	if (!Move)
	{
		return false;
	}

	if (ASDFighterCharacter* Fighter = Cast<ASDFighterCharacter>(Owner))
	{
		if (Fighter->GetCombatState() == ESDCombatState::KO)
		{
			return false;
		}
	}

	const float Now = World->GetTimeSeconds();
	if (const float* NextAllowed = NextMoveAllowedTimes.Find(MoveName))
	{
		if (Now < *NextAllowed)
		{
			return false;
		}
	}
	NextMoveAllowedTimes.Add(MoveName, Now + Move->CooldownSeconds);

	switch (Move->Type)
	{
	case ESDMoveType::Melee:
		// v1: trace length stays at the component AttackRange and the legacy attack
		// cooldown also applies — per-move hitbox shapes and frame-accurate startup/
		// active/recovery phases are P5 work; this path proves descriptor consumption.
		TraceAndApplyDamage(Move->Damage, Move->CooldownSeconds, Move->ForwardLungeSpeed);
		break;

	case ESDMoveType::Projectile:
		{
			FSDProjectileSpawnDesc Desc;
			Desc.Owner = Owner;
			Desc.StartLocation = Owner->GetActorLocation()
				+ Owner->GetActorForwardVector() * Move->ProjectileMuzzleOffset
				+ FVector(0.f, 0.f, TraceHeight);
			Desc.Direction = Owner->GetActorForwardVector();
			Desc.Speed = Move->ProjectileSpeed;
			Desc.Damage = Move->Damage;
			Desc.LifetimeSeconds = Move->ProjectileLifetimeSeconds;
			Desc.MaxHits = Move->ProjectileMaxHits;
			Desc.SphereRadius = Move->ProjectileRadius;
			Desc.bArcsGravity = Move->bProjectileArcsGravity;
			Desc.ArcGravityScale = Move->ProjectileArcGravityScale;
			Desc.bRecalls = Move->bProjectileRecalls;
			ASDProjectileActor::SpawnSDProjectile(World, Desc);
		}
		break;

	default:
		return false;
	}

	if (Move->CommitClip)
	{
		// Authored strike/special anims plug in here with zero code changes.
		PlayOnMesh(Move->CommitClip);
	}
	return true;
}

bool USDCombatComponent::PerformBreathBurst(float Damage)
{
	// Breath Technique v1 (brief §2.3): forward burst on the proven melee trace path,
	// zero lunge, shares the attack cooldown window. Hit-only by design — the fighter
	// pays the self-health cost via ApplyMoveCost so whiffs still hurt.
	return TraceAndApplyDamage(Damage, BreathCooldown, 0.f);
}

bool USDCombatComponent::TraceAndApplyDamage(float Damage, float Cooldown, float LungeSpeed)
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

	// Follow-through lunge on a committed swing (readable motion until strike anims exist).
	// Zero = stationary commitment (breath burst); never cancel the owner's momentum.
	if (LungeSpeed > KINDA_SMALL_NUMBER)
	{
		if (ACharacter* OwnerChar = Cast<ACharacter>(Owner))
		{
			OwnerChar->LaunchCharacter(Direction * LungeSpeed, /*bXYOverride*/ true, /*bZOverride*/ false);
		}
	}

	FCollisionQueryParams QueryParams(TEXT("ShowdownAttackTrace"), false, Owner);

	FHitResult Hit;
	const bool bHit = World->LineTraceSingleByChannel(Hit, Start, End, ECC_Pawn, QueryParams);

	if (bHit)
	{
		if (ASDFighterCharacter* Target = Cast<ASDFighterCharacter>(Hit.GetActor()))
		{
			// ShotDirection = travel direction (attacker -> victim), which is the reaction push direction.
			FPointDamageEvent DamageEvent(Damage, Hit, Direction, UDamageType::StaticClass());
			const bool bTargetBlocking = Target->GetCombatState() == ESDCombatState::Block;
			Target->TakeDamage(Damage, DamageEvent, Owner->GetInstigatorController(), Owner);

			// Knockback away from the hit: halved through block, skipped on a KO'd target (death clip owns its motion).
			if (Target->GetCombatState() != ESDCombatState::KO)
			{
				const float Scale = bTargetBlocking ? 0.5f : 1.f;
				Target->LaunchCharacter(Direction * KnockbackImpulseSpeed * Scale, /*bXYOverride*/ true, /*bZOverride*/ false);
			}

			// Hit-stop on clean connects only — blocked hits keep full time flow.
			if (bHitStopEnabled && !bTargetBlocking)
			{
				TriggerHitStop(World);
			}

			// Auto-wired hit spark: activates the moment /Game/FX/NS_HitSpark exists; silent no-op otherwise.
			if (!HitSparkSystem)
			{
				HitSparkSystem = Cast<UNiagaraSystem>(FSoftObjectPath(TEXT("/Game/FX/NS_HitSpark.NS_HitSpark")).TryLoad());
			}
			if (HitSparkSystem)
			{
				UNiagaraFunctionLibrary::SpawnSystemAtLocation(Owner, HitSparkSystem, Hit.ImpactPoint);
			}

			OnAttackHit.Broadcast(Target, Hit.ImpactPoint);
			return true;
		}
	}

	return false;
}

void USDCombatComponent::TriggerHitStop(UWorld* World)
{
	// Re-entrant hits keep the original freeze (the first pending restore wins).
	if (!World || bHitStopActive)
	{
		return;
	}

	bHitStopActive = true;
	const float PreviousDilation = UGameplayStatics::GetGlobalTimeDilation(World);
	TWeakObjectPtr<UWorld> WeakWorld(World);
	TWeakObjectPtr<USDCombatComponent> WeakSelf(this);

	World->GetTimerManager().SetTimer(
		HitStopTimerHandle,
		[WeakSelf, WeakWorld, PreviousDilation]()
		{
			if (USDCombatComponent* Self = WeakSelf.Get())
			{
				Self->bHitStopActive = false;
			}
			if (UWorld* WorldToRestore = WeakWorld.Get())
			{
				UGameplayStatics::SetGlobalTimeDilation(WorldToRestore, PreviousDilation);
			}
		},
		HitStopDuration, /*bLoop*/ false);

	UGameplayStatics::SetGlobalTimeDilation(World, HitStopScale);
}

UAnimSequence* USDCombatComponent::ResolveClip(const FString& Key)
{
	if (const TObjectPtr<UAnimSequence>* Found = LoadedClips.Find(Key))
	{
		return Found->Get();
	}

	const FString* Path = SDCombatAnimCatalog::Entries().Find(Key);
	if (!Path)
	{
		return nullptr;
	}

	UAnimSequence* Clip = Cast<UAnimSequence>(FSoftObjectPath(*Path).TryLoad());
	if (Clip)
	{
		LoadedClips.Add(Key, Clip);
	}
	else
	{
		UE_LOG(LogTemp, Warning, TEXT("SDCombat: catalog clip missing '%s' -> %s"), *Key, **Path);
	}
	return Clip;
}

float USDCombatComponent::PlayOnMesh(UAnimSequence* Clip)
{
	if (!Clip)
	{
		return 0.f;
	}

	AActor* Owner = GetOwner();
	if (!Owner)
	{
		return 0.f;
	}
	if (USkeletalMeshComponent* Mesh = Owner->FindComponentByClass<USkeletalMeshComponent>())
	{
		// 5.9: PlaySlotAnimationAsDynamicMontage lives on UAnimInstance, not the mesh component.
		if (UAnimInstance* Anim = Mesh->GetAnimInstance())
		{
			Anim->PlaySlotAnimationAsDynamicMontage(Clip, CombatSlotName, /*BlendInTime*/ 0.1f, /*BlendOutTime*/ 0.15f);
		}
		else
		{
			UE_LOG(LogTemp, Verbose, TEXT("SDCombat: no anim instance on %s yet; clip skipped"), *Owner->GetName());
		}
	}
	return Clip->GetPlayLength();
}

FString USDCombatComponent::DirectionKey(FVector WorldDir) const
{
	const AActor* Owner = GetOwner();
	if (!Owner || WorldDir.IsNearlyZero())
	{
		return TEXT("Front");
	}

	const FVector D = WorldDir.GetSafeNormal2D();
	const double F = FVector::DotProduct(D, Owner->GetActorForwardVector().GetSafeNormal2D());
	const double R = FVector::DotProduct(D, Owner->GetActorRightVector().GetSafeNormal2D());

	if (F >= R && F >= -R)
	{
		return TEXT("Front");
	}
	if (-F >= FMath::Abs(R))
	{
		return TEXT("Back");
	}
	return R > 0.0 ? TEXT("Right") : TEXT("Left");
}

TArray<FString> USDCombatComponent::WeightChain(ESDHitWeight Weight)
{
	switch (Weight)
	{
	case ESDHitWeight::Heavy:
		return { TEXT("Hvy"), TEXT("Med"), TEXT("Lgt") };
	case ESDHitWeight::Medium:
		return { TEXT("Med"), TEXT("Lgt") };
	default:
		return { TEXT("Lgt") };
	}
}

float USDCombatComponent::PlayHitReaction(FVector HitDirectionWorld, float DamageAmount)
{
	const ESDHitWeight Weight = DamageAmount >= HeavyHitThreshold ? ESDHitWeight::Heavy
		: (DamageAmount >= MediumHitThreshold ? ESDHitWeight::Medium : ESDHitWeight::Light);
	const FString Dir = DirectionKey(HitDirectionWorld);

	UAnimSequence* Clip = nullptr;
	for (const FString& W : WeightChain(Weight))
	{
		Clip = ResolveClip(FString::Printf(TEXT("HitReact_%s_%s"), *Dir, *W));
		if (Clip)
		{
			break;
		}
	}
	if (!Clip)
	{
		Clip = ResolveClip(TEXT("HitReact_Front_Lgt"));
	}
	return PlayOnMesh(Clip);
}

float USDCombatComponent::PlayDodgeClip(FVector DashDirectionWorld)
{
	return PlayOnMesh(ResolveClip(FString::Printf(TEXT("Dash_%s"), *DirectionKey(DashDirectionWorld))));
}

void USDCombatComponent::PlayDeathClip(FVector HitDirectionWorld)
{
	PlayOnMesh(ResolveClip(FString::Printf(TEXT("Death_%s"), *DirectionKey(HitDirectionWorld))));
}