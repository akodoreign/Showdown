#pragma once

#include "CoreMinimal.h"
#include "SDFighterCharacter.h"
#include "SDMannequinFighters.generated.h"

/**
 * Placeholder P2 fighters using the UE5 mannequins (Manny/Quinn) from the
 * Enhanced Third Person content pack, verified loading 131/131 under UE 5.9
 * (headless probe, 2026-12-13). Both bind ABP_Manny's locomotion + DefaultSlot
 * montage path (P3); per-fighter Blueprints and real animation return in P4.
 * Quinn doubles as the P3 sparring partner: a minimal approach-and-swing brain
 * stands in for the full AI opponent until P5.
 */

UCLASS()
class SHOWDOWN_API ASDMannyFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDMannyFighter();

	virtual void BeginPlay() override;
};

UCLASS()
class SHOWDOWN_API ASDQuinnFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDQuinnFighter();

	virtual void BeginPlay() override;
	virtual void Tick(float DeltaTime) override;

protected:
	/** Minimum seconds between AI swings — sparring pace, not attack spam. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|AI")
	float AISwingInterval = 1.4f;

	/** Chance to throw a projectile instead of closing in when the action timer fires (sparring variety). */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|AI", meta = (ClampMin = "0.0", ClampMax = "1.0"))
	float AISwingProjectileChance = 0.35f;

	/** Never throw from beyond this distance — walk in first. */
	UPROPERTY(EditDefaultsOnly, Category = "Showdown|AI")
	float AIThrowMaxDist = 600.f;

private:
	float NextAISwingTime = 0.f;
	TWeakObjectPtr<ASDFighterCharacter> SparringTarget;
};

/**
 * P4 roster expansion v2 — HIRUMA NATSUKO (fighter brief §1 row 1, working name "The Sentinel"):
 * Scout of the Kaiu Wall, Crab clan, yari spear. Mid-range zoner/poker; signature is the
 * THROWN SPEAR THAT RETURNS — rides the projectile framework's bProjectileRecalls path
 * (outbound half-lifetime, then steers home at the thrower, dissipates on catch).
 * Identity record retained per user decision 2026-12-15 (fighter-identities.md #1; sex F is
 * source-recorded, not inferred). Placeholder rig: Manny mesh + ABP_Manny DefaultSlot until
 * the MetaHuman pass; yari prop + authored strike anims are the owed asset work.
 */
UCLASS()
class SHOWDOWN_API ASDHirumaNatsukoFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDHirumaNatsukoFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v3 — KAKITA RENSEI (fighter brief §1 row 2, working name "The Heir"):
 * Duelist of the Kakita Academy, Crane clan, katana. Rushdown/burst ace; signature is the
 * sheathed-stance IAI rush. v1 lands the kit as data-driven melee moves on the proven path;
 * Focus-stack scaling (stacks -> iai damage/distance) is the next increment. First consumer
 * of the MASTER KATANA asset set direction — that shared mesh/material/anim set later pays
 * forward to 5+ katana roster slots (Shizue, Yasurugi, Shogen, Sayo, kodachi/nodachi tier).
 * Identity retained per user decision 2026-12-15 (fighter-identities.md #2; sex M source-recorded).
 * Placeholder rig: Manny mesh + ABP_Manny DefaultSlot until the MetaHuman pass.
 */
UCLASS()
class SHOWDOWN_API ASDKakitaRenseiFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDKakitaRenseiFighter();

	virtual void BeginPlay() override;

	/** Focus resource (brief §1 row 2): passive accumulation up to the cap; the special key
	 *  reroutes to a focus-scaled iai that spends ALL stacks (base path when empty). */
	virtual void Tick(float DeltaSeconds) override;
	virtual void OnThrowProjectile() override;
	/** Round reset clears the focus resource (base restores health/position). */
	virtual void HandleRoundReset() override;

	/** Gain one stack (capped at FocusStackMax) — probe seam and future on-hit gain hook. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Focus")
	void GainFocusStack();

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Focus", meta = (ClampMin = "1"))
	int32 FocusStackMax = 3;

	/** Seconds of standing time per passive stack. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Focus", meta = (ClampMin = "0.5"))
	float FocusGainIntervalSeconds = 3.5f;

	/** Extra iai damage per spent stack (base mirrors DA_RenseiIaiRush). */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Focus")
	float IaiDamagePerStack = 6.f;

	/** Extra lunge speed per spent stack on the focus iai. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Focus")
	float IaiLungePerStack = 90.f;

	/** Stacks currently held (UI/probe readback). Spent entirely by the focus iai. */
	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Focus")
	int32 FocusStacks = 0;

private:
	float FocusAccumulator = 0.f;
};

/**
 * P4 roster expansion v1 — TOGASHI YOSAI (fighter brief §2.3, landed under the working
 * name "Inksworn"; internal move-key/asset names keep it until the kit-authoring pass).
 * Tattooed Monk of the Dragon: close-range risk/reward brawler, first fighter to force
 * the unarmed strike pipeline. Identity record retained verbatim from js/roster.js per
 * user decision 2026-12-15 (fighter-identities.md is the authoritative table).
 * Placeholder rig until the MetaHuman+ink-tattoo pass: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDTogashiYosaiFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDTogashiYosaiFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v4 — KITSUKI GENDO (fighter brief §1 row 3, working name "The Inquisitor"):
 * Magistrate of the Dragon, Dragon clan, bo + jitte. All-round tactician; signature is the
 * Deduce buff → flurry payoff. The buff layer lands as a next increment (same pattern as Rensei's
 * focus stacks); v1 puts the kit on the proven data-driven melee path. Bo prop direction shares
 * with Haruki (The Adept) later — two roster slots on the bo. Identity retained per user decision
 * 2026-12-15 (fighter-identities.md #3). Placeholder rig: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDKitsukiGendoFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDKitsukiGendoFighter();

	virtual void BeginPlay() override;

	/** Deduce resource v1 (brief §1 row 3): stacks are gained on CLEAN landed melee hits
	 *  (blocked hits don't count — they're reading YOU); the Flurry payoff spends them all. */
	virtual void OnThrowProjectile() override;
	virtual void HandleRoundReset() override;

	/** Gain one stack (capped) — probe seam; the on-hit listener calls this too. */
	UFUNCTION(BlueprintCallable, Category = "Showdown|Gendo")
	void GainDeduceStack();

	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Gendo", meta = (ClampMin = "1"))
	int32 DeduceStackMax = 3;

	/** Extra flurry damage per spent stack. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Gendo")
	float FlurryDamagePerStack = 7.f;

	/** Extra lunge speed per spent stack on the flurry. */
	UPROPERTY(EditAnywhere, BlueprintReadWrite, Category = "Showdown|Gendo")
	float FlurryLungePerStack = 80.f;

	/** Stacks currently held (UI/probe readback). Spent entirely by the flurry payoff. */
	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Gendo")
	int32 DeduceStacks = 0;

private:
	/** Clean-hit listener on the component's OnAttackHit (AActor* signature — cast inside);
	 *  skips non-fighters, blocked hits and KO'd targets. */
	UFUNCTION()
	void HandleAttackHit(AActor* HitTarget, FVector ImpactPoint);
};

/**
 * P4 roster expansion v5 — ISAWA HARUKI (fighter brief §1 row 5, working name "The Adept"):
 * Shugenja of the Phoenix, Phoenix clan, bo. Zoner/healer hybrid; signature is the elemental
 * projectile kit + chip-heal. v1 lands the projectile side on the proven framework (fire bolt
 * on the special key); the heal mechanic and element variety are later increments. Bo prop
 * direction shares with Gendo (two roster slots on the bo). Identity retained per user decision
 * 2026-12-15 (fighter-identities.md #5; sex UNKNOWN in source — flagged for user confirmation,
 * stored as NAME_None rather than guessed). Placeholder rig: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDIsawaHarukiFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDIsawaHarukiFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v6 — AKODO SHIZUE (fighter brief §1 row 4, working name "The Marshal"):
 * Tactician of the Lion, Lion clan, katana. Charge/pressure role; banner field officer whose
 * signature is the armor-through-attacks charge (Lion's Charge) plus command-buff/shout support
 * flavor. v1 lands the charge kit on the proven melee path; the poise ("armor-through") property
 * and Command/Roar buffs are later increments — same staged pattern as Rensei/Gendo resources.
 * First recorded consumer of the master-katana shared asset direction (with Yasurugi/Shogen/Sayo
 * + kodachi/nodachi tier). Identity retained per user decision 2026-12-15 (fighter-identities.md
 * #4; sex F source-recorded). Placeholder rig: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDAkodoShizueFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDAkodoShizueFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v7 — SHOSURO MITSUE (fighter brief §1 row 6, working name "The Masque"):
 * Shinobi of Many Faces, Scorpion clan, tanto. Trickster/mixup role; signature is the blinding
 * powder + behind-teleport (Vanish). v1 lands the trickster kit on proven paths — fast dagger
 * melee + a shuriken projectile special on the existing framework; poison stacking, blinding
 * powder and the Vanish teleport are later increments. Tantō rides the kodachi/nodachi-tier
 * prop direction noted with the master-katana shared set. Identity retained per user decision
 * 2026-12-15 (fighter-identities.md #6; sex F source-recorded). Placeholder rig: Manny mesh
 * + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDShosuroMitsueFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDShosuroMitsueFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v8 — IDE TAMOTSU (fighter brief §1 row 7, working name "The Envoy"):
 * Emissary of the Unicorn, Unicorn clan, yumi. Ranged harasser/support; steppe horse-lord whose
 * signature is arrow pressure + the bribery stun (Barter Coin). v1 makes him the roster's first
 * full-projectile fighter — all three keys fire arrows/coins on the proven framework; the coin
 * STUN effect, Words of Peace debuff shout and the Ki-Rin song super are later increments. First
 * consumer of the yumi (bow) prop direction — no other roster slot uses it yet. Identity retained
 * per user decision 2026-12-15 (fighter-identities.md #7; sex M source-recorded). Placeholder
 * rig: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDIdeTamotsuFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDIdeTamotsuFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v9 — SAYO (fighter brief §1 row 8, working name "The Rootwasher"):
 * Wave-Woman Herbalist, Ronin, improvised katana. Attrition/counter role; riverside
 * herbalist-ronin whose signature is poison pouches + self-remedy. v1 lands the attrition kit
 * on proven paths — wind-rush cut, counter-flavored heavy bite, and the Bitter Root poison lob
 * projectile special; Field Dressing heal, the true Wolf's Bite counter and poison stacking are
 * later increments. Katana rides the master-katana shared asset direction (improvised tier).
 * Identity retained per user decision 2026-12-15 (fighter-identities.md row 8; sex F
 * source-recorded). Placeholder rig: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDSayoFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDSayoFighter();

	virtual void BeginPlay() override;
};

/**
 * P4 roster expansion v10 — HIDA SACHIKO (fighter brief §1 row 10, working name "The Bulwark"):
 * Veteran of the Wall, Crab clan, tetsubo. Heavy tank role; slow, armored, guard-breaking wall
 * veteran. v1 lands the club kit on proven melee paths — a heavy poke, the Tetsubo Crush rising
 * smash and the Quake Slam special; the armor buff (poise — shared system with Shizue's charge),
 * guard-break property and quake shockwave radius are later increments. First consumer of the
 * tetsubo prop direction (two-hand heavy club, 1.5 m per source weapon config). Identity retained
 * per user decision 2026-12-15 (fighter-identities.md row 10; sex F source-recorded). Placeholder
 * rig: Manny mesh + ABP_Manny DefaultSlot.
 */
UCLASS()
class SHOWDOWN_API ASDHidaSachikoFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDHidaSachikoFighter();

	virtual void BeginPlay() override;
};