import { goto } from "$app/navigation";
import { localizeHref } from "#lib/paraglide/runtime";

export function navigateOnboardingRoute(path: string) {
  return goto(localizeHref(path));
}
