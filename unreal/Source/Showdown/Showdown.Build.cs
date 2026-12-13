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
			"InputCore", // FKey / EKeys for legacy key bindings (Enhanced Input IMC migration is a documented P3 follow-up)
			"Niagara"    // hit-spark FX auto-wire at OnAttackHit impact points
		});
	}
}