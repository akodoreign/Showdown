#include "Modules/ModuleManager.h"

class FShowdownModule : public IModuleInterface
{
public:
	virtual void StartupModule() override
	{
		UE_LOG(LogTemp, Log, TEXT("Showdown remake module started."));
	}

	virtual void ShutdownModule() override
	{
	}
};

IMPLEMENT_PRIMARY_GAME_MODULE(FShowdownModule, Showdown, "Showdown");