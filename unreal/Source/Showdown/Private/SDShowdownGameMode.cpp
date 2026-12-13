#include "SDShowdownGameMode.h"

#include "SDFighterCharacter.h"
#include "SDMannequinFighters.h"

ASDShowdownGameMode::ASDShowdownGameMode()
{
	// P2 placeholder: Manny is the default possessed pawn, so PIE on SD_Arena
	// yields a visible mesh-carrying fighter. Per-fighter Blueprints return in P4.
	DefaultPawnClass = ASDMannyFighter::StaticClass();
}