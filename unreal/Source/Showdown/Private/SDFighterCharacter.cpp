#include "SDFighterCharacter.h"

#include "Components/InputComponent.h"
#include "Engine/DamageEvents.h"
#include "Engine/World.h"
#include "GameFramework/CharacterMovementComponent.h"
#include "InputCoreTypes.h"
#include "SDCombatComponent.h"

ASDFighterCharacter::ASDFighterCharacter()
{
	PrimaryActorTick.bCanEverTick = true;

	CombatComponent = CreateDefaultSubobject<USDCombatComponent>(TEXT("Combat"));
}

void ASDFighterCharacter::BeginPlay()
{
	Super::BeginPlay();

	Health = MaxHealth;
	OnHealthChanged.Broadcast(Health, 0.f);
}

void ASDFighterCharacter::SetupPlayerInputComponent(UInputComponent* PlayerInputComponent)
{
	Super::SetupPlayerInputComponent(PlayerInputComponent);

	if (!PlayerInputComponent)
	{
		return;
	}

	// Scaffold bindings (keyboard). Replaced by Enhanced Input actions/IMC in P3.
	PlayerInputComponent->BindKey(EKeys::J, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnAttackLight);
	PlayerInputComponent->BindKey(EKeys::K, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnAttackHeavy);
	PlayerInputComponent->BindKey(EKeys::L, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnBlockStarted);
	PlayerInputComponent->BindKey(EKeys::L, EInputEvent::IE_Released, this, &ASDFighterCharacter::OnBlockEnded);
	PlayerInputComponent->BindKey(EKeys::LeftShift, EInputEvent::IE_Pressed, this, &ASDFighterCharacter::OnDodge);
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

	Health = FMath::Max(0.f, Health - ActualDamage);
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
	}
	else if (!bBlocked)
	{
		SetCombatState(ESDCombatState::HitReaction);
		RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + HitRecoverySeconds;
		if (CombatComponent)
		{
			CombatComponent->PlayHitReaction(PushDir, ActualDamage);
		}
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
	CombatComponent->PerformLightAttack();
}

void ASDFighterCharacter::OnAttackHeavy()
{
	if (!CanAct() || !CombatComponent)
	{
		return;
	}

	SetCombatState(ESDCombatState::Attack);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + HeavyRecoverySeconds;
	CombatComponent->PerformHeavyAttack();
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

void ASDFighterCharacter::OnDodge()
{
	if (!CanAct())
	{
		return;
	}

	SetCombatState(ESDCombatState::Dodge);
	RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + DodgeRecoverySeconds;

	// Dash where the fighter is already moving; back-dash when standing still.
	// The clip direction matches the launch direction via DirectionKey().
	FVector Velocity2D = GetVelocity();
	Velocity2D.Z = 0.f;
	const FVector DashDir = Velocity2D.Size() > 50.f ? Velocity2D.GetSafeNormal() : -GetActorForwardVector();

	LaunchCharacter(DashDir * DodgeImpulseSpeed, /*bXYOverride*/ true, /*bZOverride*/ false);
	if (CombatComponent)
	{
		CombatComponent->PlayDodgeClip(DashDir);
	}
}