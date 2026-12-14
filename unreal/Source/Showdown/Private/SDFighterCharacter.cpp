#include "SDFighterCharacter.h"

#include "Animation/AnimInstance.h"
#include "Camera/CameraComponent.h"
#include "Components/InputComponent.h"
#include "Components/SkeletalMeshComponent.h"
#include "Engine/DamageEvents.h"
#include "Engine/World.h"
#include "GameFramework/CharacterMovementComponent.h"
#include "GameFramework/SpringArmComponent.h"
#include "InputCoreTypes.h"
#include "Math/RotationMatrix.h"
#include "SDCombatComponent.h"
#include "SDShowdownGameMode.h"
#include "SDMatchRules.h"

ASDFighterCharacter::ASDFighterCharacter()
{
	PrimaryActorTick.bCanEverTick = true;

	CombatComponent = CreateDefaultSubobject<USDCombatComponent>(TEXT("Combat"));

	// Third-person rig (placeholder until the P3 camera-feel pass decides side-view vs orbit).
	// Pawn yaw follows the controller so attacks trace where the player looks.
	bUseControllerRotationYaw = true;

	USpringArmComponent* CameraBoom = CreateDefaultSubobject<USpringArmComponent>(TEXT("CameraBoom"));
	CameraBoom->SetupAttachment(RootComponent);
	CameraBoom->SetUsingAbsoluteRotation(false);
	CameraBoom->bUsePawnControlRotation = true;
	CameraBoom->TargetArmLength = 350.f;
	CameraBoom->SetRelativeRotation(FRotator(-8.f, 0.f, 0.f));

	UCameraComponent* FollowCamera = CreateDefaultSubobject<UCameraComponent>(TEXT("FollowCamera"));
	FollowCamera->SetupAttachment(CameraBoom, USpringArmComponent::SocketName);
	FollowCamera->bUsePawnControlRotation = false;
}

void ASDFighterCharacter::ApplyIdentityScale()
{
	// Old-game scaling convention (js/body-scale.js combatScale): uniform scale =
	// standing height / 1.78 m reference. Height 0/absent keeps the neutral 1.0.
	const float Scale = Identity.HeightMeters > 0.f ? Identity.HeightMeters / 1.78f : 1.f;
	SetActorScale3D(FVector(Scale, Scale, Scale));
}

void ASDFighterCharacter::BeginPlay()
{
	Super::BeginPlay();

	Health = MaxHealth;
	OnHealthChanged.Broadcast(Health, 0.f);

	// Remember the spawn spot for round resets (placeables and PIE spawns alike).
	RespawnLocation = GetActorLocation();
	RespawnRotation = GetActorRotation();
}

void ASDFighterCharacter::SetupPlayerInputComponent(UInputComponent* PlayerInputComponent)
{
	Super::SetupPlayerInputComponent(PlayerInputComponent);

	if (!PlayerInputComponent)
	{
		return;
	}

	// Scaffold bindings (keyboard). Enhanced Input data-asset IMC migration is the
	// documented follow-up; these legacy binds are BaseInput.ini-standard and safe.
	PlayerInputComponent->BindKey(EKeys::J, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnAttackLight);
	PlayerInputComponent->BindKey(EKeys::K, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnAttackHeavy);
	PlayerInputComponent->BindKey(EKeys::L, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnBlockStarted);
	PlayerInputComponent->BindKey(EKeys::L, EInputEvent::IE_Released, this, &ASDFighterCharacter::OnBlockEnded);
	PlayerInputComponent->BindKey(EKeys::LeftShift, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnDodge);
	PlayerInputComponent->BindKey(EKeys::U, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnThrowProjectile);
	PlayerInputComponent->BindKey(EKeys::I, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::PerformBreathTechnique);

	// Locomotion + look (axis names match BaseInput.ini: WASD + mouse).
	PlayerInputComponent->BindAxis(TEXT("MoveForward"), this, &ASDFighterCharacter::OnMoveForward);
	PlayerInputComponent->BindAxis(TEXT("MoveRight"), this, &ASDFighterCharacter::OnMoveRight);
	PlayerInputComponent->BindAxis(TEXT("Turn"), this, &ASDFighterCharacter::OnTurn);
	PlayerInputComponent->BindAxis(TEXT("LookUp"), this, &ASDFighterCharacter::OnLookUp);

	// Gamepad parity (defaults; rebinding UI lands with the P6 options screen).
	PlayerInputComponent->BindKey(EKeys::Gamepad_FaceButton_Bottom, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnAttackLight);   // Cross / A
	PlayerInputComponent->BindKey(EKeys::Gamepad_FaceButton_Left, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnAttackHeavy);     // Square / X
	PlayerInputComponent->BindKey(EKeys::Gamepad_FaceButton_Right, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnDodge);          // Circle / B
	PlayerInputComponent->BindKey(EKeys::Gamepad_RightShoulder, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnBlockStarted);      // RB hold
	PlayerInputComponent->BindKey(EKeys::Gamepad_RightShoulder, EInputEvent::IE_Released, this, &ASDFighterCharacter::OnBlockEnded);
	PlayerInputComponent->BindKey(EKeys::Gamepad_LeftShoulder, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnThrowProjectile);    // LB — projectile special
	PlayerInputComponent->BindKey(EKeys::Gamepad_DPad_Up, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::PerformBreathTechnique);      // DPad-Up — breath technique
}

void ASDFighterCharacter::Tick(float DeltaTime)
{
	Super::Tick(DeltaTime);

	const bool bInRecoverableState =
		CombatState == ESDCombatState::Attack ||
		CombatState == ESDCombatState::Dodge ||
		CombatState == ESDCombatState::HitReaction;

	if (bInRecoverableState && GetWorld()->GetTimeSeconds() >= RecoveryEndsAtTime)
	{
		SetCombatState(ESDCombatState::Idle);
	}
}

float ASDFighterCharacter::TakeDamage(float DamageAmount, struct FDamageEvent const& DamageEvent,
	AController* EventInstigator, class AActor* DamageCauser)
{
	const float RawDamage = Super::TakeDamage(DamageAmount, DamageEvent, EventInstigator, DamageCauser);

	if (RawDamage <= 0.f || CombatState == ESDCombatState::KO)
	{
		return RawDamage;
	}

	// Blocking absorbs most damage and negates the stagger/reaction (fighting-game norm).
	const bool bBlocked = CombatState == ESDCombatState::Block;
	const float ActualDamage = bBlocked ? RawDamage * BlockDamageMultiplier : RawDamage;

	// Training dojo (P5 stub): while training rules are active, damage floors the
	// fighter at TrainingFloorHealth so sessions never end in a KO.
	float HealthFloor = 0.f;
	if (ASDShowdownGameMode* GM = GetWorld()->GetAuthGameMode<ASDShowdownGameMode>())
	{
		if (const USDMatchRules* Rules = GM->GetMatchRules())
		{
			if (Rules->bTrainingMode)
			{
				HealthFloor = Rules->TrainingFloorHealth;
			}
		}
	}
	Health = FMath::Max(HealthFloor, Health - ActualDamage);
	OnHealthChanged.Broadcast(Health, ActualDamage);
	OnDamagedBP(ActualDamage, DamageCauser ? DamageCauser : EventInstigator);

	// Push direction (attacker -> victim) drives the directional reaction clip.
	FVector PushDir = GetActorForwardVector();
	if (DamageEvent.IsOfType(FPointDamageEvent::ClassID))
	{
		const FPointDamageEvent& PointEvent = static_cast<const FPointDamageEvent&>(DamageEvent);
		if (!PointEvent.ShotDirection.IsNearlyZero())
		{
			PushDir = PointEvent.ShotDirection.GetSafeNormal2D();
		}
	}
	else if (AActor* Source = DamageCauser ? DamageCauser : EventInstigator)
	{
		if (Source != this)
		{
			const FVector Away = GetActorLocation() - Source->GetActorLocation();
			if (!Away.IsNearlyZero())
			{
				PushDir = Away.GetSafeNormal2D();
			}
		}
	}

	if (Health <= 0.f)
	{
		SetCombatState(ESDCombatState::KO);
		if (CombatComponent)
		{
			CombatComponent->PlayDeathClip(PushDir);
		}
		if (UCharacterMovementComponent* Move = GetCharacterMovement())
		{
			Move->DisableMovement();
		}
		// Score the KO through the match rules when a proper game mode is running
		// (PIE-only auth path; headless/testbed runs keep the legacy self-reset).
		if (ASDShowdownGameMode* GM = GetWorld()->GetAuthGameMode<ASDShowdownGameMode>())
		{
			GM->NotifyFighterKO(this);
		}
		// Auto round-reset so the sparring arena keeps flowing.
		GetWorldTimerManager().SetTimer(RoundResetTimerHandle, this, &ASDFighterCharacter::HandleRoundReset, RespawnDelaySeconds, false);
	}
	else if (!bBlocked)
	{
		SetCombatState(ESDCombatState::HitReaction);
		// Clip-driven hitstun: lock out for the reaction animation's real length
		// (headless audit 2026-12-13: 0.7–1.33 s across the catalog); the tuning
		// constant is only the fallback when no clip resolves.
		float LockSeconds = HitRecoverySeconds;
		if (CombatComponent)
		{
			const float ClipLen = CombatComponent->PlayHitReaction(PushDir, ActualDamage);
			if (ClipLen > 0.f)
			{
				LockSeconds = ClipLen;
			}
		}
		RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + LockSeconds;
	}

	return ActualDamage;
}

bool ASDFighterCharacter::ApplyTestDamage(float DamageAmount, FVector PushDirection)
{
	FHitResult Hit;
	Hit.Location = GetActorLocation();
	FPointDamageEvent Event(DamageAmount, Hit, PushDirection.GetSafeNormal(), UDamageType::StaticClass());
	return TakeDamage(DamageAmount, Event, nullptr, this) > 0.f;
}

bool ASDFighterCharacter::ShouldTakeDamage(float Damage, FDamageEvent const& DamageEvent,
	AController* EventInstigator, AActor* DamageCauser) const
{
	// Deliberate override of APawn's gate: drop its !GetAuthGameMode() and role checks so the
	// fighter is hittable in every world it can exist in (production, PIE, headless testbeds).
	// Keep only sanity guards — non-positive damage and the CanBeDamaged flag.
	return Damage > 0.f && CanBeDamaged();
}

float ASDFighterCharacter::ApplyMoveCost(float Cost)
{
	if (Cost <= 0.f || CombatState == ESDCombatState::KO)
	{
		return 0.f;
	}

	// Floor: self-cost is risk/reward, not suicide — never KO your own fighter.
	// The dojo floor (if training rules are active) can only raise it.
	float HealthFloor = 1.f;
	if (ASDShowdownGameMode* GM = GetWorld()->GetAuthGameMode<ASDShowdownGameMode>())
	{
		if (const USDMatchRules* Rules = GM->GetMatchRules())
		{
			if (Rules->bTrainingMode)
			{
				HealthFloor = FMath::Max(HealthFloor, Rules->TrainingFloorHealth);
			}
		}
	}

	const float Before = Health;
	Health = FMath::Max(HealthFloor, Health - Cost);
	const float Applied = Before - Health;
	if (Applied > 0.f)
	{
		// HUD/UI feedback only — deliberately no OnDamagedBP / stagger / KO path.
		OnHealthChanged.Broadcast(Health, Applied);
	}
	return Applied;
}

void ASDFighterCharacter::PerformBreathTechnique()
{
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + BreathRecoverySeconds;

	// Burst first (hit feedback), then pay the cost — risk lands even on a whiff.
	CombatComponent->PerformBreathBurst(BreathDamage);
	ApplyMoveCost(BreathHealthCost);
}

bool ASDFighterCharacter::CanAct() const
{
	return CombatState == ESDCombatState::Idle || CombatState == ESDCombatState::Move;
}

void ASDFighterCharacter::SetCombatState(ESDCombatState NewState)
{
	if (NewState == CombatState)
	{
		return;
	}

	const ESDCombatState OldState = CombatState;
	CombatState = NewState;

	OnCombatStateChanged.Broadcast(NewState, OldState);
	OnCombatStateChangedBP(NewState, OldState);
}

void ASDFighterCharacter::OnAttackLight()
{
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + LightRecoverySeconds;
	// Data-driven first (P5 move framework); direct call is the fallback.
	if (!(LightMoveName != NAME_None && CombatComponent->PerformMoveByName(LightMoveName)))
	{
		CombatComponent->PerformLightAttack();
	}
}

void ASDFighterCharacter::OnAttackHeavy()
{
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + HeavyRecoverySeconds;
	// Data-driven first (P5 move framework); direct call is the fallback.
	if (!(HeavyMoveName != NAME_None && CombatComponent->PerformMoveByName(HeavyMoveName)))
	{
		CombatComponent->PerformHeavyAttack();
	}
}

void ASDFighterCharacter::OnBlockStarted()
{
	if (CanAct())
	{
		SetCombatState(ESDCombatState::Block);
	}
}

void ASDFighterCharacter::OnBlockEnded()
{
	if (CombatState == ESDCombatState::Block)
	{
		SetCombatState(ESDCombatState::Idle);
	}
}

void ASDFighterCharacter::OnThrowProjectile()
{
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + LightRecoverySeconds;
	// Data-driven first (P5 move framework); direct call is the fallback.
	if (!(ThrowMoveName != NAME_None && CombatComponent->PerformMoveByName(ThrowMoveName)))
	{
		CombatComponent->PerformProjectileSpecial();
	}
}

void ASDFighterCharacter::OnDodge()
{
	if (!CanAct())
	{
		return;
	}

	SetCombatState(ESDCombatState::Dodge);

	// Dash where the fighter is already moving; back-dash when standing still.
	// The clip direction matches the launch direction via DirectionKey().
	FVector Velocity2D = GetVelocity();
	Velocity2D.Z = 0.f;
	const FVector DashDir = Velocity2D.Size() > 50.f ? Velocity2D.GetSafeNormal() : -GetActorForwardVector();

	LaunchCharacter(DashDir * DodgeImpulseSpeed, /*bXYOverride*/ true, /*bZOverride*/ false);

	// Clip-driven dodge lockout (audit: dash clips ~0.93–1.0 s vs the old fixed 0.5 s).
	float LockSeconds = DodgeRecoverySeconds;
	if (CombatComponent)
	{
		const float ClipLen = CombatComponent->PlayDodgeClip(DashDir);
		if (ClipLen > 0.f)
		{
			LockSeconds = ClipLen;
		}
	}
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + LockSeconds;
}

void ASDFighterCharacter::OnMoveForward(float Value)
{
	// Walking commits only from neutral states (attack/dodge/hitstun lock locomotion).
	const ESDCombatState State = GetCombatState();
	if (Value == 0.f || (State != ESDCombatState::Idle && State != ESDCombatState::Move))
	{
		return;
	}

	if (const AController* C = GetController())
	{
		FRotator ControlRot = C->GetControlRotation();
		ControlRot.Pitch = 0.f;
		ControlRot.Roll = 0.f;
		AddMovementInput(FRotationMatrix(ControlRot).GetUnitAxis(EAxis::X), Value);
	}
}

void ASDFighterCharacter::OnMoveRight(float Value)
{
	const ESDCombatState State = GetCombatState();
	if (Value == 0.f || (State != ESDCombatState::Idle && State != ESDCombatState::Move))
	{
		return;
	}

	if (const AController* C = GetController())
	{
		FRotator ControlRot = C->GetControlRotation();
		ControlRot.Pitch = 0.f;
		ControlRot.Roll = 0.f;
		AddMovementInput(FRotationMatrix(ControlRot).GetUnitAxis(EAxis::Y), Value);
	}
}

void ASDFighterCharacter::OnTurn(float Value)
{
	if (Value != 0.f)
	{
		AddControllerYawInput(Value);
	}
}

void ASDFighterCharacter::OnLookUp(float Value)
{
	if (Value != 0.f)
	{
		AddControllerPitchInput(Value);
	}
}

void ASDFighterCharacter::HandleRoundReset()
{
	// Clear any in-flight montage (death clips can outlast the reset delay) so the
	// fighter does not teleport mid-death-animation and snap back afterwards.
	if (USkeletalMeshComponent* SkelMesh = GetMesh())
	{
		if (UAnimInstance* Anim = SkelMesh->GetAnimInstance())
		{
			Anim->Montage_Stop(0.25f, nullptr);
		}
	}

	// Restore a clean standing state at the remembered spawn spot.
	Health = MaxHealth;
	OnHealthChanged.Broadcast(Health, 0.f);

	if (UCharacterMovementComponent* Move = GetCharacterMovement())
	{
		Move->SetMovementMode(MOVE_Walking);
		Move->Velocity = FVector::ZeroVector;
	}

	SetActorLocation(RespawnLocation, false, nullptr, ETeleportType::TeleportPhysics);
	SetActorRotation(RespawnRotation);
	SetCombatState(ESDCombatState::Idle);
	RecoveryEndsAtTime = -1.f;
}