#include "SDMannequinFighters.h"

#include "Animation/AnimInstance.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/SkeletalMesh.h"
#include "UObject/ConstructorHelpers.h"

ASDMannyFighter::ASDMannyFighter()
{
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> MannyMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Manny.SKM_Manny"));
	if (MannyMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(MannyMesh.Object);
	}
	// Enhanced TP locomotion AnimBP (generated class). Guarded: non-fatal if absent.
	static ConstructorHelpers::FClassFinder<UAnimInstance> MannyAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Manny.ABP_Manny_C"));
	if (MannyAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(MannyAnimBP.Class);
	}
}

ASDQuinnFighter::ASDQuinnFighter()
{
	static ConstructorHelpers::FObjectFinder<USkeletalMesh> QuinnMesh(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Meshes/SKM_Quinn.SKM_Quinn"));
	if (QuinnMesh.Object)
	{
		GetMesh()->SetSkeletalMesh(QuinnMesh.Object);
	}
	static ConstructorHelpers::FClassFinder<UAnimInstance> QuinnAnimBP(
		TEXT("/Game/EnhancedThirdPerson/Characters/Mannequins/Animations/ABP_Quinn.ABP_Quinn_C"));
	if (QuinnAnimBP.Class)
	{
		GetMesh()->SetAnimInstanceClass(QuinnAnimBP.Class);
	}
}