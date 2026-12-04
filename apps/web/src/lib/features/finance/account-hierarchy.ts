import type { AccountDto } from "$lib/api";

export interface AccountNode extends AccountDto {
  children: AccountNode[];
}

const accountCodeOrder = new Intl.Collator(undefined, { numeric: true });

export function buildAccountTree(accounts: AccountDto[]): AccountNode[] {
  const ordered = [...accounts].sort((first, second) =>
    accountCodeOrder.compare(first.code, second.code),
  );
  const byParent = new Map<string | null, AccountDto[]>();
  const ids = new Set(ordered.map((account) => account.id));
  for (const account of ordered) {
    const parent =
      account.parent_id && ids.has(account.parent_id)
        ? account.parent_id
        : null;
    const siblings = byParent.get(parent) ?? [];
    siblings.push(account);
    byParent.set(parent, siblings);
  }
  const visited = new Set<string>();
  function buildBranch(account: AccountDto): AccountNode[] {
    if (visited.has(account.id)) return [];
    visited.add(account.id);
    return [
      {
        ...account,
        children: (byParent.get(account.id) ?? []).flatMap(buildBranch),
      },
    ];
  }

  const roots = (byParent.get(null) ?? []).flatMap(buildBranch);
  // Keep legacy accounts with broken parent chains reachable for inspection.
  return [...roots, ...ordered.flatMap(buildBranch)];
}

export function nextAccountCode(
  accounts: AccountDto[],
  parent: AccountDto | null,
): string {
  const codes = new Set(accounts.map((account) => account.code));
  const prefix = parent
    ? /^\d+$/.test(parent.code)
      ? parent.code
      : `${parent.code}-`
    : "";
  const width = parent && parent.code.length > 1 ? 2 : 1;
  const limit = 10 ** width;
  for (let number = 1; number < limit; number++) {
    const candidate = prefix + String(number).padStart(width, "0");
    if (!codes.has(candidate)) return candidate;
  }
  const fallbackPrefix = parent ? `${parent.code}-` : "GL-";
  let number = 1;
  while (codes.has(fallbackPrefix + number)) number++;
  return fallbackPrefix + number;
}

export function canParentAccount(account: AccountDto): boolean {
  return (
    account.is_active &&
    !account.is_finance_default &&
    !account.entity_id &&
    !account.entity_type &&
    !["cash", "bank", "gateway_clearing"].includes(
      account.sub_type?.toLowerCase() ?? "",
    )
  );
}
