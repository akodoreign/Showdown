#pragma once

#include "CoreMinimal.h"
#include "Components/ActorComponent.h"
#include "Engine/TimerHandle.h"
#include "SDMoveDescriptor.h"
#include "SDCombatComponent.generated.h"

class UAnimSequence;
class UNiagaraSystem;
class UWorld;
class ASDProjectileActor;

DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FOnSDAttackHit, AActor*, HitTarget, FVector, ImpactPoint);

/**
 * Combat resolution + combat-animation playback.
 * Forward line trace for hits (socket hitboxes replace this in P5) plus a clip
 * catalog over the imported Lyra animation set: directional hit reactions,
 * dash clips and death clips played as dynamic montages through the anim BP's
 * slot node (DefaultSlot confirmed on ABP_Manny; slot name is an instance
 * property because ABP_Quinn's slot could not be resolved from asset strings).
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

	/**
	 * Fires a descriptor-built projectile special — the first consumer of the P4 projectile
	 * framework and a placeholder until P5 DataAssets populate FSDProjectileSpawnDesc.
	 * Returns the spawned actor, or nullptr on cooldown / KO / missing world.
	 */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	ASDProjectileActor* PerformProjectileSpecial();

	/** Data-driven move list (P5 framework): descriptors authored per fighter, executed by name. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Moves")
	TArray<TObjectPtr<USDMoveDescriptor>> Moves;

	/**
	 * Breath Technique burst (fighter brief §2.3): forward burst riding the proven melee trace
	 * path with zero lunge. Hit-only — the self-health cost is the fighter's call (ApplyMoveCost),
	 * so whiffs still hurt (channeling commitment). Cone FX/socket hitbox supersede this in P5.
	 */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	bool PerformBreathBurst(float Damage);

	/** Caller-scaled melee execute (Rensei focus-iai seam): damage/cooldown/lunge supplied by
	 *  the caller ride the proven trace path — subclass resources scale moves without exposing
	 *  the private cooldown internals. Returns the trace-path result (false on gate/KO). */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	bool PerformScaledMeleeAttack(float Damage, float CooldownSeconds, float LungeSpeed);

	/** Executes a descriptor from Moves by key (per-move cooldown; CommitClip plays on commit). Returns false when unknown/on cooldown/KO. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Moves")
	bool PerformMoveByName(FName MoveName);

	/** Play the hit-reaction clip for a world-space push direction + damage size. Returns the played clip length (0 if none) so callers can drive clip-accurate hitstun. */
	float PlayHitReaction(FVector HitDirectionWorld, float DamageAmount);

	/** Play the dodge/dash clip matching the launch direction (world space). Returns the played clip length (0 if none). */
	float PlayDodgeClip(FVector DashDirectionWorld);

	/** Play the directional death clip (KO). */
	void PlayDeathClip(FVector HitDirectionWorld);

	UPROPERTY(BlueprintAssignable, Category = "Showdown|Combat")
	FOnSDAttackHit OnAttackHit;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float LightDamage = 8.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float HeavyDamage = 16.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float AttackRange = 110.f;

	/** Follow-through launch on a committed swing — readable motion until strike anims are authored. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float LightLungeSpeed = 140.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float HeavyLungeSpeed = 240.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float TraceHeight = 45.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float LightCooldown = 0.35f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float HeavyCooldown = 0.7f;

	/** Breath-burst rhythm gate (shares the attack cooldown window by design). */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float BreathCooldown = 1.0f;

	/** Horizontal launch applied to a hit target (halved through block). */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float KnockbackImpulseSpeed = 220.f;

	/** Brief global time-dilation freeze on clean connects. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	bool bHitStopEnabled = true;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat", meta = (ClampMin = "0.01", ClampMax = "1.0"))
	float HitStopScale = 0.05f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat", meta = (ClampMin = "0.01", ClampMax = "0.3"))
	float HitStopDuration = 0.06f;

	/** Slot node name in the active AnimBP that combat clips blend through. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Anim")
	FName CombatSlotName = TEXT("DefaultSlot");

	/** Damage thresholds mapping to Light/Medium/Heavy reaction variants. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Anim")
	float MediumHitThreshold = 8.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Anim")
	float HeavyHitThreshold = 14.f;

	// Projectile-special tunables (P5 move DataAssets will supersede these scalars).
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Projectile")
	float ProjectileDamage = 40.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Projectile")
	float ProjectileSpeed = 900.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Projectile")
	float ProjectileLifetime = 1.5f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Projectile")
	float ProjectileRadius = 15.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Projectile")
	float ProjectileCooldown = 1.2f;

	/** Spawn offset in front of the owner so the projectile clears the thrower's capsule. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat|Projectile")
	float ProjectileMuzzleOffset = 60.f;

private:
	enum class ESDHitWeight : uint8 { Light, Medium, Heavy };

	float NextAttackAllowedTime = 0.f;
	float NextProjectileAllowedTime = 0.f;

	/** Per-move cooldowns for the data-driven Moves path (independent of legacy tunables). */
	TMap<FName, float> NextMoveAllowedTimes;

	bool TraceAndApplyDamage(float Damage, float Cooldown, float LungeSpeed);

	/** Resolve + lazily load a catalog clip by key (see SDCombatAnimCatalog). */
	UAnimSequence* ResolveClip(const FString& Key);

	/** Play a clip on the owner's skeletal mesh through CombatSlotName; returns its length (0 if none). */
	float PlayOnMesh(UAnimSequence* Clip);

	/** Map a world push direction onto Front/Back/Left/Right in owner space. */
	FString DirectionKey(FVector WorldDir) const;

	/** Weight chain used for fallbacks (e.g. side/back have no Heavy clips). */
	static TArray<FString> WeightChain(ESDHitWeight Weight);

	/** Brief global time-dilation freeze on clean connects (no-op while one is pending). */
	void TriggerHitStop(UWorld* World);

	FTimerHandle HitStopTimerHandle;
	bool bHitStopActive = false;

	// GC-tracked cache of resolved clips.
	UPROPERTY()
	TMap<FString, TObjectPtr<UAnimSequence>> LoadedClips;

	// Lazily resolved hit spark (activates automatically once /Game/FX/NS_HitSpark exists).
	UPROPERTY()
	TObjectPtr<UNiagaraSystem> HitSparkSystem;
};