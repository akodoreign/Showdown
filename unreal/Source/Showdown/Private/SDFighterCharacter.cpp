#include "SDFighterCharacter.h"

#include "Components/InputComponent.h"
#include "Engine/World.h"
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
	const float ActualDamage = Super::TakeDamage(DamageAmount, DamageEvent, EventInstigator, DamageCauser);

	if (ActualDamage <= 0.f || CombatState == ESDCombatState::KO)
	{
		return ActualDamage;
	}

	Health = FMath::Max(0.f, Health - ActualDamage);
	OnHealthChanged.Broadcast(Health, ActualDamage);
	OnDamagedBP(ActualDamage, DamageCauser ? DamageCauser : EventInstigator);

	if (Health <= 0.f)
	{
		SetCombatState(ESDCombatState::KO);
	}
	else
	{
		SetCombatState(ESDCombatState::HitReaction);
		RecoveryEndsAtTime = GetWorld()->GetTimeSeconds() + HitRecoverySeconds;
	}

	return ActualDamage;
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

	// Placeholder back-dash: replace with per-character dodge montages + motion warping in P3.
	const FVector Facing = GetActorForwardVector();
	LaunchCharacter(FVector(-Facing.X * DodgeImpulseSpeed, -Facing.Y * DodgeImpulseSpeed, 0.f),
		/*bXYOverride*/ true, /*bZOverride*/ false);
}