#pragma once

#include "CoreMinimal.h"
#include "GameFramework/GameModeBase.h"
#include "SDShowdownGameMode.generated.h"

/** Minimal game mode for the scaffold: spawns a fighter pawn per player. */
UCLASS()
class SHOWDOWN_API ASDShowdownGameMode : public AGameModeBase
{
	GENERATED_BODY()

public:
	ASDShowdownGameMode();
};