#pragma once

#include "CoreMinimal.h"
#include "GameFramework/Character.h"
#include "SDFighterCharacter.generated.h"

class USDCombatComponent;

/** Core combat state for a fighter. Extended per-move later via montages/AnimBP states. */
UENUM(BlueprintType)
enum class ESDCombatState : uint8
{
	Idle        UMETA(DisplayName = "Idle"),
	Move        UMETA(DisplayName = "Move"),
	Attack      UMETA(DisplayName = "Attack"),
	Block       UMETA(DisplayName = "Block"),
	Dodge       UMETA(DisplayName = "Dodge"),
	HitReaction UMETA(DisplayName = "Hit Reaction"),
	KO          UMETA(DisplayName = "KO")
};

DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FOnSDHealthChanged, float, NewHealth, float, DamageTaken);
DECLARE_DYNAMIC_MULTICAST_DELEGATE_TwoParams(FOnSDCombatStateChanged, ESDCombatState, NewState, ESDCombatState, OldState);

/** Retained identity record per fighter (user decision 2026-12-15: name/sex/role/class/
 *  height/clan/build carry over from the old game as DATA; assets are rebuilt from scratch).
 *  Full roster table: unreal/docs/fighter-identities.md. */
USTRUCT(BlueprintType)
struct FSDFighterIdentity
{
	GENERATED_BODY()

	/** Full display name — bracket/UI readout key (e.g. "Togashi Yosai"). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FString DisplayName;

	/** Role/title (e.g. "Tattooed Monk of the Dragon"); empty for scaffold placeholders. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FString Title;

	/** Clan (the roster's "class") — e.g. "Dragon"; empty for scaffold placeholders. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FString ClanName;

	/** Weapon class key from the old roster ("fists", "yari", "katana", ...). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FName WeaponClass = NAME_None;

	/** Standing height in meters — canonical source js/body-scale.js; drives actor scale. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, meta = (ClampMin = "0.5"))
	float HeightMeters = 1.78f;

	/** Old roster pose scale, retained for reference. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float ScaleFactor = 1.f;

	/** Old roster build multiplier — future morph/proportion pass input. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	float BuildScale = 1.f;

	/** INFERRED only — the old game recorded no sex field (None/M/F); confirm with user. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite)
	FName Sex = NAME_None;
};

/**
 * Base fighter pawn for the Showdown remake.
 *
 * Scaffold-phase design: lightweight C++ state machine + combat component,
 * with BlueprintImplementableEvent hooks so VFX, montages and per-character
 * logic live in Blueprints/content, not here. Movement uses the stock
 * ACharacter movement (walk/jump/crouch) until tuned in P2/P3.
 */
UCLASS()
class SHOWDOWN_API ASDFighterCharacter : public ACharacter
{
	GENERATED_BODY()

public:
	ASDFighterCharacter();

	virtual void SetupPlayerInputComponent(UInputComponent* PlayerInputComponent) override;

	// Public so USDCombatComponent can apply damage (AActor keeps TakeDamage protected by default).
	virtual float TakeDamage(float DamageAmount, struct FDamageEvent const& DamageEvent,
		class AController* EventInstigator, class AActor* DamageCauser) override;

	/** APawn's base gate rejects ALL damage when no auth game mode exists (engine Pawn.cpp:
	 *  !GetWorld()->GetAuthGameMode() → false). Production always runs the arena GM, but a
	 *  fighter should never depend on one to be hittable — KO scoring already degrades
	 *  gracefully without a GM. Keep only the two sanity guards (positive damage + flag). */
	virtual bool ShouldTakeDamage(float Damage, struct FDamageEvent const& DamageEvent,
		class AController* EventInstigator, class AActor* DamageCauser) const override;

	/** Test seam: point-damage with an explicit push direction (drives the same path as real hits). */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	bool ApplyTestDamage(float DamageAmount, FVector PushDirection);

	/** Self-inflicted move cost (breath-technique family): subtracts health WITHOUT hit
	 *  reaction, block math or KO flow — the risk/reward resource path kept distinct from
	 *  TakeDamage. Never drops below 1 HP (self-cost cannot end a round) and respects the
	 *  training floor when dojo rules are active. Returns the cost actually applied. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	float ApplyMoveCost(float Cost);

	/** Breath Technique (brief §2.3): stationary forward burst that pays BreathHealthCost
	 *  even on a whiff (channeling commitment). Bound to I / Gamepad DPad-Up; roster-wide
	 *  until per-fighter kits diverge in P5 DataAssets. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	void PerformBreathTechnique();

	UFUNCTION(BlueprintPure, Category = "Showdown|Combat")
	ESDCombatState GetCombatState() const { return CombatState; }

	/** Public health readbacks (match rules / UI). */
	UFUNCTION(BlueprintPure, Category = "Showdown|Combat")
	float GetCurrentHealth() const { return Health; }

	UFUNCTION(BlueprintPure, Category = "Showdown|Combat")
	float GetMaxHealth() const { return MaxHealth; }

	/** Training/debug seam: teleport to the captured spawn spot and clear combat state. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	void ResetToSpawnPoint() { HandleRoundReset(); }

protected:
	virtual void BeginPlay() override;
	virtual void Tick(float DeltaTime) override;

	/** Uniform actor scale from Identity.HeightMeters (old-game convention, js/body-scale.js:
	 *  standing height ÷ 1.78 m reference). Call at the end of a subclass constructor after
	 *  filling Identity — probe-visible without needing BeginPlay. */
	void ApplyIdentityScale();

	// --- Protected combat seam (roster subclass overrides; moved from private, logic unchanged) ---

	/** Special-key handler: data-first throw routing with direct fallback. Virtual so roster
	 *  fighters reroute the special (Rensei's focus-scaled iai consumes stacks here). */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Combat")
	virtual void OnThrowProjectile();

	bool CanAct() const;
	void SetCombatState(ESDCombatState NewState);

	/** World-time deadline of the current action lockout (Attack/Dodge/HitReaction states). */
	float RecoveryEndsAtTime = -1.f;

	/** KO -> restore health/state/movement and return to the spawn spot after RespawnDelaySeconds.
	 *  Virtual seam: roster fighters clear per-round resources here (Rensei's focus stacks). */
	UFUNCTION()
	virtual void HandleRoundReset();

	/** Traces, damage application and attack cooldowns. */
	UPROPERTY(VisibleAnywhere, BlueprintReadOnly, Category = "Showdown|Combat")
	TObjectPtr<USDCombatComponent> CombatComponent;

	// Data-driven move keys resolved against USDCombatComponent::Moves (P5 framework).
	// Handlers try the descriptor first and fall back to direct component calls, so a
	// missing asset degrades to legacy behavior. NAME_None = fighter has no such move.
	UPROPERTY(EditDefaultsOnly, BlueprintReadOnly, Category = "Showdown|Moves")
	FName LightMoveName = NAME_None;

	UPROPERTY(EditDefaultsOnly, BlueprintReadOnly, Category = "Showdown|Moves")
	FName HeavyMoveName = NAME_None;

	UPROPERTY(EditDefaultsOnly, BlueprintReadOnly, Category = "Showdown|Moves")
	FName ThrowMoveName = NAME_None;

	/** Retained identity record (name/title/clan/weapon/height/build…) — single source
	 *  for UI, bracket readouts and proportion passes. Supersedes the old FighterTag. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Identity")
	FSDFighterIdentity Identity;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Combat")
	float MaxHealth = 100.f;

	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Combat")
	float Health = 100.f;

	// --- Tuning (defaults; per-fighter DataAssets come in P4/P5) ---

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float LightRecoverySeconds = 0.35f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float HeavyRecoverySeconds = 0.6f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float DodgeRecoverySeconds = 0.5f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float HitRecoverySeconds = 0.6f;

	/** Damage multiplier while Blocking (no stagger/reaction through block). */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float BlockDamageMultiplier = 0.25f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float DodgeImpulseSpeed = 650.f;

	/** Seconds a KO'd fighter lies down before the round auto-resets (sparring keeps flowing). */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float RespawnDelaySeconds = 3.f;

	// --- Breath Technique tunables (brief §2.3 risk/reward identity) ---

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float BreathDamage = 10.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float BreathHealthCost = 4.f;

	UPROPERTY(EditDefaultsOnly, Category = "Showdown|Tuning")
	float BreathRecoverySeconds = 0.8f;

	UPROPERTY(BlueprintAssignable, Category = "Showdown|Combat")
	FOnSDHealthChanged OnHealthChanged;

	UPROPERTY(BlueprintAssignable, Category = "Showdown|Combat")
	FOnSDCombatStateChanged OnCombatStateChanged;

	// --- Blueprint hooks (content-side VFX / animation / per-character logic) ---

	UFUNCTION(BlueprintImplementableEvent, Category = "Showdown|Combat")
	void OnCombatStateChangedBP(ESDCombatState NewState, ESDCombatState OldState);

	UFUNCTION(BlueprintImplementableEvent, Category = "Showdown|Combat")
	void OnDamagedBP(float DamageTaken, AActor* DamageInstigator);

private:
	// Placeholder input handlers; bound to raw keys until the Enhanced Input migration (P3).
	void OnAttackLight();
	void OnAttackHeavy();
	void OnBlockStarted();
	void OnBlockEnded();
	void OnDodge();

	// Locomotion/look axis handlers (BaseInput.ini names: WASD + mouse).
	void OnMoveForward(float Value);
	void OnMoveRight(float Value);
	void OnTurn(float Value);
	void OnLookUp(float Value);

	FTimerHandle RoundResetTimerHandle;
	FVector RespawnLocation = FVector::ZeroVector;
	FRotator RespawnRotation = FRotator::ZeroRotator;

	ESDCombatState CombatState = ESDCombatState::Idle;
};