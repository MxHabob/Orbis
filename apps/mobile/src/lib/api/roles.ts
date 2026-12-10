import type { EffectiveContextDto } from "@orbis/sdk";

export function getRoleOptions(context: EffectiveContextDto | null): string[] {
  if (!context) return [];
  return [...new Set([context.effective_role, ...context.roles])].filter(
    (role) => role && role !== "guest",
  );
}

export function getRoleWorkspace(role: string) {
  if (role === "student") return "student";
  if (["guardian", "parent", "family"].includes(role)) return "guardian";
  if (role === "teacher") return "teacher";
  return "staff";
}

export function resolveActiveRole(
  context: EffectiveContextDto | null,
  selected: string | null,
) {
  const roles = getRoleOptions(context);
  return selected && roles.includes(selected)
    ? selected
    : (roles[0] ?? "guest");
}
