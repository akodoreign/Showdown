// Copyright (c) Showdown remake project. All rights reserved.

#include "SDProjectileActor.h"

#include "Components/SphereComponent.h"
#include "Engine/DamageEvents.h"
#include "Engine/OverlapResult.h"
#include "Engine/World.h"
#include "NiagaraComponent.h"
#include "NiagaraFunctionLibrary.h"
#include "NiagaraSystem.h"
#include "SDFighterCharacter.h"

namespace SDProjectileRecall
{
	/** Catch distance: a recalling projectile inside this range of the thrower dissipates (caught). */
	constexpr float CatchRadiusUU = 60.f;
	/** Absolute round-trip budget for returning projectiles — a fleeing thrower still gets expiry. */
	constexpr float HardCapMultiplier = 2.f;
}

ASDProjectileActor::ASDProjectileActor()
{
	PrimaryActorTick.bCanEverTick = true;
	PrimaryActorTick.bStartWithTickEnabled = true;

	CollisionSphere = CreateDefaultSubobject<USphereComponent>(TEXT("CollisionSphere"));
	CollisionSphere->SetSphereRadius(12.f);
	// Query-only anchor: hit detection is driven manually by OverlapMultiByChannel inside
	// AdvanceProjectile so commandlet probes can exercise motion/detection without engine events.
	CollisionSphere->SetCollisionEnabled(ECollisionEnabled::QueryOnly);
	CollisionSphere->SetGenerateOverlapEvents(false);
	RootComponent = CollisionSphere;
}

ASDProjectileActor* ASDProjectileActor::SpawnSDProjectile(UWorld* World, const FSDProjectileSpawnDesc& Desc)
{
	if (!World)
	{
		return nullptr;
	}

	ASDProjectileActor* Projectile = World->SpawnActor<ASDProjectileActor>(
		ASDProjectileActor::StaticClass(), Desc.StartLocation, FRotator::ZeroRotator);
	if (!Projectile)
	{
		return nullptr;
	}

	Projectile->OwnerActor = Desc.Owner.Get();
	Projectile->Speed = Desc.Speed;
	Projectile->Damage = Desc.Damage;
	Projectile->LifetimeSeconds = Desc.LifetimeSeconds;
	Projectile->MaxHits = Desc.MaxHits;
	Projectile->bArcsGravity = Desc.bArcsGravity;
	Projectile->ArcGravityScale = Desc.ArcGravityScale;
	Projectile->bRecalls = Desc.bRecalls;
	Projectile->SphereRadius = Desc.SphereRadius;
	Projectile->CollisionSphere->SetSphereRadius(Desc.SphereRadius);
	Projectile->Velocity = Desc.Direction.GetSafeNormal() * Desc.Speed;
	return Projectile;
}

void ASDProjectileActor::BeginPlay()
{
	Super::BeginPlay();

	// Trail FX auto-wire (same pattern as the hit spark): Frank's looping ribbon at
	// /Game/FX/NS_Projectile. The component is a subobject of this actor, so the
	// effect lifetime follows the projectile exactly — expiry/destroy takes it down.
	CachedTrail = Cast<UNiagaraSystem>(FSoftObjectPath(TEXT("/Game/FX/NS_Projectile.NS_Projectile")).TryLoad());
	if (CachedTrail)
	{
		TrailComponent = NewObject<UNiagaraComponent>(this, TEXT("ProjectileTrail"));
		TrailComponent->SetAsset(CachedTrail);
		TrailComponent->SetupAttachment(RootComponent);
		TrailComponent->RegisterComponent();
		TrailComponent->SetAutoActivate(true); // continuous emitter for the whole flight
	}
}

void ASDProjectileActor::Tick(float DeltaSeconds)
{
	AdvanceProjectile(DeltaSeconds);
}

void ASDProjectileActor::AdvanceProjectile(float DeltaSeconds)
{
	if (bExpired || DeltaSeconds <= 0.f)
	{
		return;
	}

	UWorld* World = GetWorld();
	if (!World)
	{
		return;
	}

	TimeAlive += DeltaSeconds;

	// Returning specials (Sentinel's spear): after the outbound half of the lifetime the
	// projectile turns and steers at the thrower's CURRENT position. Hits stay live on both
	// legs; the owner remains ignore-listed, so a returning throw never hurts its thrower.
	if (bRecalls && !bRecalling && TimeAlive >= LifetimeSeconds * 0.5f)
	{
		bRecalling = true;
	}

	if (bRecalling)
	{
		if (const AActor* OwnerRef = OwnerActor.Get())
		{
			const FVector ToOwner = OwnerRef->GetActorLocation() - GetActorLocation();
			if (ToOwner.Size() <= SDProjectileRecall::CatchRadiusUU)
			{
				Expire(); // caught at the thrower — clean dissipate
				return;
			}
			Velocity = ToOwner.GetSafeNormal() * Speed;
		}
		// Thrower gone mid-recall: keep flying; the hard cap below ends it.
	}
	else if (bArcsGravity)
	{
		Velocity.Z += World->GetGravityZ() * ArcGravityScale * DeltaSeconds;
	}

	const FVector NextLocation = GetActorLocation() + Velocity * DeltaSeconds;
	SetActorLocation(NextLocation, /*bSweep*/ false, nullptr, ETeleportType::TeleportPhysics);

	// Manual overlap query on the Pawn channel — deterministic and headless-drivable.
	FCollisionQueryParams QueryParams(TEXT("ShowdownProjectileOverlap"), /*bTraceComplex*/ false, OwnerActor.Get());
	TArray<FOverlapResult> Overlaps;
	World->OverlapMultiByChannel(
		Overlaps, GetActorLocation(), FQuat::Identity, ECC_Pawn,
		FCollisionShape::MakeSphere(SphereRadius), QueryParams);

	AController* InstigatorController = nullptr;
	if (AActor* OwnerRef = OwnerActor.Get())
	{
		if (APawn* OwnerPawn = Cast<APawn>(OwnerRef))
		{
			InstigatorController = OwnerPawn->GetController();
		}
	}

	bool bMaxHitsReached = false;
	for (const FOverlapResult& Result : Overlaps)
	{
		ASDFighterCharacter* Target = Cast<ASDFighterCharacter>(Result.GetActor());
		if (!Target || Target == OwnerActor.Get() || ActorsAlreadyHit.Contains(Target))
		{
			continue;
		}
		if (Target->GetCombatState() == ESDCombatState::KO)
		{
			continue;
		}
		ActorsAlreadyHit.Add(Target);

		const FVector TravelDirection = Velocity.GetSafeNormal();

		// Synthetic hit result: the base point-damage path passes events through unmodified (engine-verified).
		FHitResult Hit;
		Hit.ImpactPoint = Target->GetActorLocation();
		Hit.ImpactNormal = -TravelDirection;

		FPointDamageEvent DamageEvent(Damage, Hit, TravelDirection, UDamageType::StaticClass());
		Target->TakeDamage(Damage, DamageEvent, InstigatorController, this);

		// Spark FX reuses the melee hit-spark asset — auto-wires once /Game/FX/NS_HitSpark exists.
		if (!CachedHitSpark)
		{
			CachedHitSpark = Cast<UNiagaraSystem>(FSoftObjectPath(TEXT("/Game/FX/NS_HitSpark.NS_HitSpark")).TryLoad());
		}
		if (CachedHitSpark)
		{
			UNiagaraFunctionLibrary::SpawnSystemAtLocation(this, CachedHitSpark, Hit.ImpactPoint);
		}

		OnProjectileHit.Broadcast(Target, Hit.ImpactPoint);

		if (ActorsAlreadyHit.Num() >= MaxHits)
		{
			bMaxHitsReached = true;
			break;
		}
	}

	const float LifeCap = bRecalling ? LifetimeSeconds * SDProjectileRecall::HardCapMultiplier : LifetimeSeconds;
	if (bMaxHitsReached || TimeAlive >= LifeCap)
	{
		Expire();
	}
}

void ASDProjectileActor::Expire()
{
	bExpired = true;
	Destroy();
}