import { SvelteSet } from "svelte/reactivity";
import {
  periodOverrideTargets,
  type PeriodOverrideTarget,
} from "$lib/api/period-override";

function targetKey(target: PeriodOverrideTarget): string {
  return `${target.override_type}:${target.entity_id}:${target.period_id}`;
}

class PeriodOverrideStore {
  request = $state<{
    orgId: string;
    targets: PeriodOverrideTarget[];
    reason: string;
    draftPreserved?: boolean;
  } | null>(null);

  private submittedKeys = new SvelteSet<string>();

  open(
    orgId: string,
    targets: PeriodOverrideTarget[],
    options?: { draftPreserved?: boolean },
  ): boolean {
    if (!orgId || targets.length === 0) return false;
    const unique = new Map(
      targets.map((target) => [targetKey(target), target]),
    );
    this.request = {
      orgId,
      targets: [...unique.values()],
      reason: "",
      draftPreserved: options?.draftPreserved,
    };
    return true;
  }

  handleError(
    orgId: string,
    error: unknown,
    options?: { draftPreserved?: boolean },
  ): boolean {
    return this.open(orgId, periodOverrideTargets(error), options);
  }

  markSubmitted(targets: PeriodOverrideTarget[]) {
    for (const target of targets) {
      this.submittedKeys.add(targetKey(target));
    }
  }

  isPending(target: PeriodOverrideTarget): boolean {
    return this.submittedKeys.has(targetKey(target));
  }

  hasAnyPending(targets: PeriodOverrideTarget[]): boolean {
    return targets.some((target) => this.submittedKeys.has(targetKey(target)));
  }

  dismiss() {
    this.request = null;
  }
}

export const periodOverrides = new PeriodOverrideStore();
