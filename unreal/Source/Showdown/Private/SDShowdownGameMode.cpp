#include "SDShowdownGameMode.h"

#include "SDFighterCharacter.h"

ASDShowdownGameMode::ASDShowdownGameMode()
{
	DefaultPawnClass = ASDFighterCharacter::StaticClass();
}