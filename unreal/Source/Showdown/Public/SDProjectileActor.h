// Copyright (c) Showdown remake project. All rights reserved.

#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Actor.h"
#include "SDProjectileActor.generated.h"

class USphereComponent;
class UNiagaraSystem;
class UNiagaraComponent;
class ASDFighterCharacter;

DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FSDProjectileHitSignature, ASDFighterCharacter*, Target, FVector, ImpactPoint);

/** Spawn parameters for a projectile move. P5 DataAssets will populate these from fighter descriptors. */
USTRUCT(BlueprintType)
struct FSDProjectileSpawnDesc
{
	GENERATED_BODY()

	/** Thrower — used as damage instigator and ignored in overlap checks. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	TWeakObjectPtr<AActor> Owner;

	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FVector StartLocation = FVector::ZeroVector;

	/** Travel direction (normalized internally); bake any launch arc into Z here. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FVector Direction = FVector::ForwardVector;

	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float Speed = 1200.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float Damage = 60.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float LifetimeSeconds = 1.5f;

	/** Fighters hit before the projectile dissipates (1 = single hit, >1 = pierces). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	int32 MaxHits = 1;

	/** Apply world gravity to vertical velocity each step (lobbed projectiles: pouches, coins, quake shards). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	bool bArcsGravity = false;

	/** Fraction of world gravity applied when bArcsGravity is true. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float ArcGravityScale = 0.5f;

	/** Returning special: turns toward the owner after half the lifetime and dissipates on catch (Sentinel's spear). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	bool bRecalls = false;

	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float SphereRadius = 12.f;
};

/**
 * Generic moving-damage-projectile framework (P4 groundwork for the P5 move system).
 * Design inspiration: thrown-spear/tanto/shuriken/pouch/arrow-style specials — no copied data.
 *
 * Movement and hit detection run through AdvanceProjectile() rather than engine overlap
 * events, so headless commandlet probes can drive real motion/lifetime/hit-detection QA
 * (damage application itself still requires a PIE world: APawn::ShouldTakeDamage gates on
 * an authoritative game mode). Hits reuse the /Game/FX/NS_HitSpark spark via the same
 * auto-wire pattern as melee; a dedicated trail waits for a future /Game/FX asset.
 */
UCLASS()
class SHOWDOWN_API ASDProjectileActor : public AActor
{
	GENERATED_BODY()

public:
	ASDProjectileActor();

	/** Spawns and configures a projectile from a descriptor; returns nullptr when the world is not ready. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Projectile", meta = (WorldContext = "World"))
	static ASDProjectileActor* SpawnSDProjectile(UWorld* World, const FSDProjectileSpawnDesc& Desc);

	virtual void Tick(float DeltaSeconds) override;

	/** One movement + hit-detection + lifetime step. Split out of Tick so headless probes can drive it. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Projectile")
	void AdvanceProjectile(float DeltaSeconds);

	/** Fires on each fighter connect (before damage resolution side effects). */
	UPROPERTY(BlueprintAssignable, Category = "Showdown|Projectile")
	FSDProjectileHitSignature OnProjectileHit;

protected:
	virtual void BeginPlay() override;

	/** Query-only collision anchor; hit detection is done manually via OverlapMultiByChannel. */
	UPROPERTY(VisibleAnywhere, Category = "Showdown")
	TObjectPtr<USphereComponent> CollisionSphere;

	// Live tunables — mirrored from the spawn descriptor, exposed for probes and tuning.
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	float Speed = 1200.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	float Damage = 60.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	float LifetimeSeconds = 1.5f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	int32 MaxHits = 1;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	bool bArcsGravity = false;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	float ArcGravityScale = 0.5f;

	/** Mirrored from the spawn descriptor: returning specials turn home after half their lifetime. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	bool bRecalls = false;

	/** True once the outbound half elapsed and the projectile steers back at the thrower (probe readback). */
	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Projectile")
	bool bRecalling = false;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Projectile")
	float SphereRadius = 12.f;

private:
	FVector Velocity = FVector::ZeroVector;
	TWeakObjectPtr<AActor> OwnerActor;
	TSet<TWeakObjectPtr<AActor>> ActorsAlreadyHit;
	float TimeAlive = 0.f;
	bool bExpired = false;

	/** Lazy-cached melee-spark asset (/Game/FX/NS_HitSpark) — no-op while the file is absent. */
	UPROPERTY()
	TObjectPtr<UNiagaraSystem> CachedHitSpark;

	/** Looping trail FX (auto-wired from /Game/FX/NS_Projectile when present). */
	UPROPERTY()
	TObjectPtr<UNiagaraSystem> CachedTrail;

	/** Trail component — subobject of this actor, so its lifetime follows the projectile. */
	UPROPERTY()
	TObjectPtr<UNiagaraComponent> TrailComponent;

	void Expire();
};