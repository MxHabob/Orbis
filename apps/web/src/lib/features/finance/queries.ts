import {
  createQuery,
  createMutation,
  useQueryClient,
} from "@tanstack/svelte-query";
import * as m from "$lib/paraglide/messages";
import { isAr } from "$lib/core/i18n";
import {
  api,
  queryKeys,
  type AccountDto,
  type StudentFeeDto,
  type PaymentDto,
  type CurrencyDto,
  type JournalEntryDto,
  type DiscountTemplateDto,
  type FeeTemplateDto,
  type StudentFeeFilterParams,
  type FinanceOverviewFilter,
  type PaymentFilterParams,
  type CreateDiscountTemplateRequest,
  type CreateFeeTemplateRequest,
  type UpdateFeeTemplateRequest,
  type GenerateFeeRequest,
  type ProcessPaymentRequest,
  type CreateAccountRequest,
  type UpdateAccountRequest,
  type CreateJournalEntryRequest,
  type ReverseJournalRequest,
  type SplitFeeRequest,
  type RefundStudentFeeRequest,
  type StatementResponseDto,
  type StatementFilterParams,
  type ProcessDisbursementRequest,
  type CreateSubAccountRequest,
  type SettleGatewayPayoutRequest,
  type PostPayrollRequest,
  type DisbursePayrollRequest,
  type CostCenterDto,
  type CreateCostCenterRequest,
  type UpdateCostCenterRequest,
  type AccountBalanceDto,
  type AccountBalancesQuery,
  type SetOpeningBalanceRequest,
  type DualCurrencyEntryRequest,
  type InterBranchEntryRequest,
} from "$lib/api";

import { authStore } from "$lib/stores";
import { treasuryKind } from "./treasury-policy";

/** Fetch the server-calculated finance overview for the selected scope. */
export function createFinanceOverviewQuery(
  orgId: () => string,
  filter: () => FinanceOverviewFilter,
) {
  return createQuery(() => {
    const params = filter();
    return {
      queryKey: [...queryKeys.finance.overview(orgId()), params],
      queryFn: () => api.getFinanceOverview(params),
      enabled: Boolean(orgId()),
      staleTime: 60_000,
    };
  });
}

export function createCashierAssignmentQuery(orgId: () => string) {
  return createQuery(() => ({
    queryKey: queryKeys.org.settings(orgId()),
    queryFn: () => api.getSettings(),
    enabled: Boolean(orgId()) && Boolean(authStore.userId),
    staleTime: 5 * 60 * 1000,
    select: (settings) => settings.finance?.cashier_cash_accounts ?? {},
  }));
}

/** Treasuries for an organization. */
export function isCashOrBankAccount(account: AccountDto): boolean {
  return treasuryKind(account) !== undefined;
}

export function createCashAccountsQuery(
  orgId: () => string,
  enabled: () => boolean = () => true,
) {
  return createQuery(() => ({
    ...accountQueryOptions(orgId()),
    enabled: Boolean(orgId()) && enabled(),
    select: (accounts) => accounts.filter(isCashOrBankAccount),
  }));
}

/** Payments list. */
export function createPaymentsQuery(
  orgId: () => string,
  filter?: () => PaymentFilterParams | undefined,
  enabled: () => boolean = () => true,
  limit?: number,
) {
  return createQuery<PaymentDto[]>(() => {
    const params = filter?.();
    const key = queryKeys.finance.payments(orgId(), params);
    return {
      queryKey: limit === undefined ? key : [...key, "recent", limit],
      queryFn: async () =>
        limit === undefined
          ? api.listPayments(params)
          : (
              await api.listPaymentsPaginated({
                ...params,
                page: 1,
                page_size: limit,
              })
            ).items,
      enabled: Boolean(orgId()) && enabled(),
      staleTime: 2 * 60 * 1000,
    };
  });
}

/** Ledger accounts query. */
export function accountQueryOptions(orgId: string) {
  return {
    queryKey: queryKeys.finance.accounts(orgId),
    queryFn: () => api.listAccounts(),
    staleTime: 5 * 60 * 1000,
  };
}

export function createAccountsQuery(
  orgId: () => string,
  enabled: () => boolean = () => true,
) {
  return createQuery(() => ({
    ...accountQueryOptions(orgId()),
    enabled: Boolean(orgId()) && enabled(),
  }));
}

/** Transaction/leaf accounts query. */
export function createTransactionAccountsQuery(orgId: string | (() => string)) {
  const getOrgId = typeof orgId === "function" ? orgId : () => orgId;
  return createQuery<AccountDto[]>(() => ({
    queryKey: queryKeys.finance.accounts(getOrgId()),
    queryFn: () => api.listAccounts(),
    enabled: !!getOrgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Fee templates query. */
export function createFeeTemplatesQuery(orgId: string | (() => string)) {
  const getOrgId = typeof orgId === "function" ? orgId : () => orgId;
  return createQuery<FeeTemplateDto[]>(() => ({
    queryKey: queryKeys.finance.feeTemplates(getOrgId()),
    queryFn: () => api.listFeeTemplates(),
    enabled: !!getOrgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Student fees. Pass orgId to get all fees for org, or enrollmentId / filter params. */
export function createStudentFeesQuery(
  orgOrEnrollmentId: () => string,
  filter?: (() => StudentFeeFilterParams | undefined) | StudentFeeFilterParams,
  enabled: (() => boolean) | boolean = () => true,
) {
  const getFilter =
    typeof filter === "function"
      ? filter
      : () => (typeof filter === "object" ? filter : undefined);
  const getEnabled =
    typeof enabled === "function"
      ? enabled
      : () => (typeof enabled === "boolean" ? enabled : true);
  return createQuery<StudentFeeDto[]>(() => ({
    queryKey: queryKeys.finance.studentFees(orgOrEnrollmentId(), getFilter()),
    queryFn: () => api.listStudentFees(getFilter()),
    enabled: !!orgOrEnrollmentId() && getEnabled(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Currencies query. */
export function createCurrenciesQuery(orgId: () => string) {
  return createQuery<CurrencyDto[]>(() => ({
    queryKey: [...queryKeys.finance.currencies(), orgId()],
    queryFn: () => api.listCurrencies(),
    enabled: !!orgId(),
    staleTime: 10 * 60 * 1000,
  }));
}

/** Journal entries query. */
export function createJournalEntriesQuery(orgId: () => string) {
  return createQuery<JournalEntryDto[]>(() => ({
    queryKey: queryKeys.finance.journalEntries(orgId()),
    queryFn: () => api.listJournalEntries(),
    enabled: !!orgId(),
    staleTime: 2 * 60 * 1000,
  }));
}

/** Single journal entry query. */
export function createJournalEntryQuery(id: () => string) {
  return createQuery<JournalEntryDto>(() => ({
    queryKey: queryKeys.finance.journalEntry(id()),
    queryFn: () => api.getJournalEntry(id()),
    enabled: !!id(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Discount templates query. */
export function createDiscountTemplatesQuery(orgId: () => string) {
  return createQuery<DiscountTemplateDto[]>(() => ({
    queryKey: queryKeys.finance.discountTemplates(orgId()),
    queryFn: () => api.listDiscountTemplates(),
    enabled: !!orgId(),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Create discount template mutation */
export function createDiscountTemplateMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: CreateDiscountTemplateRequest) =>
      api.createDiscountTemplate(req),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.discountTemplates(),
      });
    },
  }));
}

/** Create fee template mutation */
export function createFeeTemplateMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: CreateFeeTemplateRequest) => api.createFeeTemplate(req),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.feeTemplates(),
      });
    },
  }));
}

/** Generate student fee mutation */
export function createGenerateFeeMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: GenerateFeeRequest) => api.generateStudentFee(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.studentFees(),
      });
    },
  }));
}

/** Process payment mutation */
export async function refreshPaymentData(
  client: ReturnType<typeof useQueryClient>,
  orgId: string,
) {
  await Promise.all([
    client.invalidateQueries({ queryKey: queryKeys.finance.overview(orgId) }),
    client.invalidateQueries({
      queryKey: queryKeys.finance.paymentsForOrg(orgId),
    }),
    client.invalidateQueries({
      queryKey: queryKeys.finance.studentFeesForOrg(orgId),
    }),
    client.invalidateQueries({
      queryKey: queryKeys.finance.studentFeeSummary(orgId),
    }),
    client.invalidateQueries({
      queryKey: queryKeys.finance.journalEntries(orgId),
    }),
    client.invalidateQueries({ queryKey: queryKeys.finance.accounts(orgId) }),
    client.invalidateQueries({ queryKey: queryKeys.finance.statement() }),
  ]);
}

export function createProcessPaymentMutation(orgId: () => string) {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: ProcessPaymentRequest) => api.processPayment(req),
    onSuccess: () => {
      void refreshPaymentData(queryClient, orgId());
    },
  }));
}

/** Create account mutation */
export function createAccountMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: CreateAccountRequest) => api.createAccount(req),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

export interface AvailablePaymentMethod {
  id: string;
  name: string;
  is_digital_gateway: boolean;
  requires_source_token: boolean;
  supports_checkout_link: boolean;
  input_mode: string;
}

export function manualPaymentMethods(): AvailablePaymentMethod[] {
  return [
    {
      id: "cash",
      name: m.finance_ui_payment_method_cash(),
      is_digital_gateway: false,
      requires_source_token: false,
      supports_checkout_link: false,
      input_mode: "none",
    },
    {
      id: "bank_transfer",
      name: m.finance_ui_payment_method_bank_transfer(),
      is_digital_gateway: false,
      requires_source_token: false,
      supports_checkout_link: false,
      input_mode: "reference",
    },
    {
      id: "check",
      name: m.finance_ui_payment_method_bank_check(),
      is_digital_gateway: false,
      requires_source_token: false,
      supports_checkout_link: false,
      input_mode: "reference",
    },
  ];
}

export function createAvailablePaymentMethodsQuery(orgId: () => string) {
  return createQuery(() => ({
    queryKey: [...queryKeys.integration.list(orgId()), "payment-capabilities"],
    queryFn: async (): Promise<AvailablePaymentMethod[]> => {
      const manual = manualPaymentMethods();
      const methodLabels: Record<string, () => string> = {
        mada: m.finance_ui_payment_method_mada,
        credit_card: m.finance_ui_payment_method_credit_card,
        apple_pay: m.finance_ui_payment_method_apple_pay,
        other: m.finance_ui_payment_method_wallet,
      };
      const capabilities =
        await api.discoverIntegrationCapabilities("payment-gateway");
      const byId = new Map<string, AvailablePaymentMethod>();
      for (const cap of capabilities) {
        if (byId.has(cap.method_id)) continue;
        const labelFn = methodLabels[cap.method_id];
        if (!labelFn) continue;
        const providerLabel = isAr()
          ? cap.display_name_ar || cap.display_name
          : cap.display_name || cap.provider_id;
        byId.set(cap.method_id, {
          id: cap.method_id,
          name: `${labelFn()} (${providerLabel})`,
          is_digital_gateway: true,
          requires_source_token: cap.requires_source_token,
          supports_checkout_link: cap.input_mode === "checkout_redirect",
          input_mode: cap.input_mode,
        });
      }
      return [...manual, ...byId.values()];
    },
    enabled: Boolean(orgId()),
    staleTime: 5 * 60 * 1000,
  }));
}

/** Update account mutation */
export function createUpdateAccountMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({ id, req }: { id: string; req: UpdateAccountRequest }) =>
      api.updateAccount(id, req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Delete account mutation */
export function createDeleteAccountMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteAccount(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Update fee template mutation */
export function createUpdateFeeTemplateMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({ id, req }: { id: string; req: UpdateFeeTemplateRequest }) =>
      api.updateFeeTemplate(id, req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.feeTemplates(),
      });
    },
  }));
}

/** Delete fee template mutation */
export function createDeleteFeeTemplateMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteFeeTemplate(id),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.feeTemplates(),
      });
    },
  }));
}

/** Delete discount template mutation */
export function createDeleteDiscountTemplateMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteDiscountTemplate(id),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.discountTemplates(),
      });
    },
  }));
}

/** Delete student fee mutation */
export function createDeleteStudentFeeMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteStudentFee(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.studentFees(),
      });
    },
  }));
}

/** Delete payment mutation */
export function createDeletePaymentMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deletePayment(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.payments(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.studentFees(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Create journal entry mutation */
export function createCreateJournalEntryMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: CreateJournalEntryRequest) => api.createJournalEntry(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Reverse journal entry mutation */
export function createReverseJournalEntryMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({ id, req }: { id: string; req: ReverseJournalRequest }) =>
      api.reverseJournalEntry(id, req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Delete journal entry mutation */
export function createDeleteJournalEntryMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteJournalEntry(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Split student fee mutation */
export function createSplitStudentFeeMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({ id, req }: { id: string; req: SplitFeeRequest }) =>
      api.splitStudentFee(id, req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.studentFees(),
      });
    },
  }));
}

/** Refund student fee mutation */
export function createRefundStudentFeeMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({ id, req }: { id: string; req: RefundStudentFeeRequest }) =>
      api.refundStudentFee(id, req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.studentFees(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.payments(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Account statement query */
export function createAccountStatementQuery(
  filter: () => StatementFilterParams,
  enabled: () => boolean = () => true,
) {
  return createQuery<StatementResponseDto>(() => ({
    queryKey: queryKeys.finance.statement(filter()),
    queryFn: () => api.getAccountStatement(filter()),
    enabled: enabled(),
    staleTime: 60 * 1000,
    refetchOnMount: "always",
  }));
}

/** Process disbursement (سند صرف) mutation */
export function createProcessDisbursementMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: ProcessDisbursementRequest) =>
      api.processDisbursement(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.statement(),
      });
    },
  }));
}

/** Create sub-account mutation */
export function createCreateSubAccountMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: CreateSubAccountRequest) => api.createSubAccount(req),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
    },
  }));
}

/** Settle gateway payout mutation */
export function createSettleGatewayPayoutMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: SettleGatewayPayoutRequest) =>
      api.settleGatewayPayout(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.statement(),
      });
    },
  }));
}

/** Post payroll accrual mutation */
export function createPostPayrollAccrualMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: PostPayrollRequest) => api.postPayrollAccrual(req),
    onSuccess: () => {
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.statement(),
      });
    },
  }));
}

/** Disburse payroll mutation */
export function createDisbursePayrollMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: DisbursePayrollRequest) => api.disbursePayroll(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.overview() });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.accounts(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.journalEntries(),
      });
      queryClient.invalidateQueries({
        queryKey: queryKeys.finance.statement(),
      });
    },
  }));
}

/** Cost Centers queries & mutations */
export function createCostCentersQuery(
  orgId: () => string,
  enabled: () => boolean = () => true,
) {
  return createQuery<CostCenterDto[]>(() => ({
    queryKey: queryKeys.finance.costCenters(orgId()),
    queryFn: () => api.listCostCenters(),
    enabled: Boolean(orgId()) && enabled(),
    staleTime: 5 * 60 * 1000,
  }));
}

export function createCreateCostCenterMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: CreateCostCenterRequest) => api.createCostCenter(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
    },
  }));
}

export function createUpdateCostCenterMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({ id, req }: { id: string; req: UpdateCostCenterRequest }) =>
      api.updateCostCenter(id, req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
    },
  }));
}

export function createDeleteCostCenterMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (id: string) => api.deleteCostCenter(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
    },
  }));
}

/** Normalized Account Balances query & Opening Balance mutation */
export function createAccountBalancesQuery(
  orgId: () => string,
  params?: () => AccountBalancesQuery | undefined,
  enabled: () => boolean = () => true,
) {
  return createQuery<AccountBalanceDto[]>(() => {
    const q = params?.();
    return {
      queryKey: queryKeys.finance.accountBalances(orgId(), q),
      queryFn: () => api.listAccountBalances(q),
      enabled: Boolean(orgId()) && enabled(),
      staleTime: 60 * 1000,
    };
  });
}

export function createSetOpeningBalanceMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: SetOpeningBalanceRequest) => api.setOpeningBalance(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
    },
  }));
}

export function createDualCurrencyEntryMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: DualCurrencyEntryRequest) =>
      api.createDualCurrencyEntry(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
    },
  }));
}

export function createInterBranchEntryMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (req: InterBranchEntryRequest) =>
      api.createInterBranchEntry(req),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
    },
  }));
}

export function createCloseCalendarAccountingMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: ({
      calendarId,
      retainedEarningsAccountId,
    }: {
      calendarId: string;
      retainedEarningsAccountId: string;
    }) => api.closeCalendarAccounting(calendarId, retainedEarningsAccountId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
      queryClient.invalidateQueries({ queryKey: ["academic"] });
    },
  }));
}

export function createEnsureBranchClearingAccountMutation() {
  const queryClient = useQueryClient();
  return createMutation(() => ({
    mutationFn: (orgUnitId: string) =>
      api.ensureBranchClearingAccount(orgUnitId),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: queryKeys.finance.all });
      queryClient.invalidateQueries({ queryKey: ["org"] });
    },
  }));
}
