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