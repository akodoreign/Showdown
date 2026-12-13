#pragma once

#include "CoreMinimal.h"
#include "SDFighterCharacter.h"
#include "SDMannequinFighters.generated.h"

/**
 * Placeholder P2 fighters using the UE5 mannequins (Manny/Quinn) from the
 * Enhanced Third Person content pack, verified loading 131/131 under UE 5.9
 * (headless probe, 2026-12-13). Mesh only on purpose: no AnimClass is set here —
 * animation gets wired in P3 through the purchased Lyra FBX pack retargeted onto
 * the mannequin skeleton (user-approved ground-rule #4 exception).
 */

UCLASS()
class SHOWDOWN_API ASDMannyFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDMannyFighter();
};

UCLASS()
class SHOWDOWN_API ASDQuinnFighter : public ASDFighterCharacter
{
	GENERATED_BODY()

public:
	ASDQuinnFighter();
};