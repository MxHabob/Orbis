import { expect, test } from "bun:test";
import type { AccountDto } from "$lib/api";
import {
  buildAccountTree,
  canParentAccount,
  nextAccountCode,
} from "./account-hierarchy";

function account(code: string, parentId?: string): AccountDto {
  return {
    id: code,
    code,
    parent_id: parentId,
    name: code,
    org_id: "org",
    is_active: true,
    account_type: "asset",
    currency: "SAR",
    allow_multi_currency: false,
    balances: {},
    is_control_account: false,
    is_system_account: false,
    is_finance_default: false,
    created_at: "2025-01-01",
    updated_at: "2025-01-01",
    version: 1,
  };
}

test("suggests a child code without colliding with another branch", () => {
  const parent = account("1101");
  const accounts = [
    parent,
    account("110101", "other"),
    account("110102", parent.id),
  ];
  expect(nextAccountCode(accounts, parent)).toBe("110103");
  expect(nextAccountCode([account("01")], account("01"))).toBe("0101");
});

test("keeps orphaned and cyclic accounts visible once each", () => {
  const root = account("1");
  const child = account("11", "1");
  const orphan = account("2", "missing");
  const first = account("3", "4");
  const second = account("4", "3");
  const result = buildAccountTree([child, second, orphan, first, root]);
  expect(result.map((node) => node.id)).toEqual(["1", "2", "3"]);
  expect(result[0].children.map((node) => node.id)).toEqual(["11"]);
  expect(result[2].children[0].children).toEqual([]);
});

test("excludes fixed accounts, posting cashboxes, and inactive accounts as parents", () => {
  const parent = account("11");
  expect(canParentAccount(parent)).toBeTrue();
  expect(canParentAccount({ ...parent, is_finance_default: true })).toBeFalse();
  expect(canParentAccount({ ...parent, sub_type: "cash" })).toBeFalse();
  expect(canParentAccount({ ...parent, is_active: false })).toBeFalse();
});
