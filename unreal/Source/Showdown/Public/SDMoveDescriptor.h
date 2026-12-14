// Copyright (c) Showdown remake project. All rights reserved.

#pragma once

#include "Engine/DataAsset.h"
#include "Templates/SubclassOf.h"
#include "SDMoveDescriptor.generated.h"

class UAnimSequence;

/** Move kinds the v1 framework can execute; roster specials (buffs/shouts/counter/grab...) extend this in P5. */
UENUM(BlueprintType)
enum class ESDMoveType : uint8
{
	Melee,
	Projectile
};

/**
 * Data-driven move descriptor (P5 move-framework scaffold).
 * Authors describe a move once; USDCombatComponent::PerformMoveByName executes it —
 * melee routes through the existing trace path, projectiles through ASDProjectileActor.
 * CommitClip plugs authored strike animations in without code changes (ground rule #4:
 * strikes are authored in-engine; the clip plays on the combat slot when the move commits).
 */
UCLASS(BlueprintType, EditInlineNew, meta = (DisplayName = "Showdown Move"))
class SHOWDOWN_API USDMoveDescriptor : public UDataAsset
{
	GENERATED_BODY()

public:
	/** Unique key resolved by PerformMoveByName / input mapping. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move")
	FName MoveName = NAME_None;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move")
	ESDMoveType Type = ESDMoveType::Melee;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move", meta = (ClampMin = "0.0"))
	float Damage = 10.f;

	/** Seconds before this move may be used again (per-move, independent of melee cooldowns). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move", meta = (ClampMin = "0.0"))
	float CooldownSeconds = 0.5f;

	// --- Melee fields (component AttackRange still governs trace length in v1) ---

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Melee", meta = (EditCondition = "Type == ESDMoveType::Melee"))
	float ForwardLungeSpeed = 140.f;

	// --- Projectile fields ---

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	float ProjectileSpeed = 900.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	float ProjectileLifetimeSeconds = 1.5f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile", ClampMin = "1"))
	int32 ProjectileMaxHits = 1;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	float ProjectileRadius = 15.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	float ProjectileMuzzleOffset = 60.f;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	bool bProjectileArcsGravity = false;

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	float ProjectileArcGravityScale = 0.5f;

	/** Returning special (Sentinel's spear): after half the lifetime the projectile turns
	 *  and steers back to the thrower, dissipating on catch. Owner stays harm-ignored. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move|Projectile", meta = (EditCondition = "Type == ESDMoveType::Projectile"))
	bool bProjectileRecalls = false;

	/** Optional clip played on the combat slot when the move commits — authored strike anims land here. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Move")
	TObjectPtr<UAnimSequence> CommitClip = nullptr;
};