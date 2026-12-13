using UnrealBuildTool;

public class Showdown : ModuleRules
{
	public Showdown(ReadOnlyTargetRules Target) : base(Target)
	{
		PCHUsage = PCHUsageMode.UseExplicitOrSharedPCHs;

		PublicDependencyModuleNames.AddRange(new string[]
		{
			"Core",
			"CoreUObject",
			"Engine",
			"InputCore" // FKey / EKeys for legacy key bindings (migrating to EnhancedInput in P3)
		});
	}
}