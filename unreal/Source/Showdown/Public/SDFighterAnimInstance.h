#pragma once

#include "CoreMinimal.h"
#include "Animation/AnimInstance.h"
#include "SDFighterCharacter.h"
#include "SDFighterAnimInstance.generated.h"

/**
 * Shared anim-instance base for all fighters. Blueprint subclasses bind this
 * to character Blueprints; locomotion blending and per-move layering are built
 * on top in P2/P3 using engine tools (IK Rig, Control Rig, Motion Warping).
 */
UCLASS()
class SHOWDOWN_API USDFighterAnimInstance : public UAnimInstance
{
	GENERATED_BODY()

public:
	virtual void NativeUpdateAnimation(float DeltaSeconds) override;

protected:
	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Anim", meta = (AllowPrivateAccess = "true"))
	float Speed = 0.f;

	/** Local-space movement direction in degrees (0 = forward). */
	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Anim", meta = (AllowPrivateAccess = "true"))
	float Direction = 0.f;

	UPROPERTY(BlueprintReadOnly, Category = "Showdown|Anim", meta = (AllowPrivateAccess = "true"))
	ESDCombatState CombatState = ESDCombatState::Idle;
};