#include "SDFighterAnimInstance.h"

#include "SDFighterCharacter.h"

void USDFighterAnimInstance::NativeUpdateAnimation(float DeltaSeconds)
{
	Super::NativeUpdateAnimation(DeltaSeconds);

	ASDFighterCharacter* Fighter = Cast<ASDFighterCharacter>(TryGetPawnOwner());
	if (!Fighter)
	{
		return;
	}

	const FVector Velocity = Fighter->GetVelocity();
	Speed = Velocity.Size2D();

	// Movement direction relative to control rotation (0 = forward, + = right).
	const FVector LocalVelocity = Fighter->GetControlRotation().UnrotateVector(Velocity);
	Direction = FMath::RadiansToDegrees(FMath::Atan2(LocalVelocity.Y, LocalVelocity.X));

	CombatState = Fighter->GetCombatState();
}