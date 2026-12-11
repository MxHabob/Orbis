import type { ApiTransport } from "../transport";
import {
  createAccount as sdk_createAccount,
  listAccounts as sdk_listAccounts,
  getAccount as sdk_getAccount,
  updateAccount as sdk_updateAccount,
  deleteAccount as sdk_deleteAccount,
  createFeeTemplate as sdk_createFeeTemplate,
  getFeeTemplate as sdk_getFeeTemplate,
  updateFeeTemplate as sdk_updateFeeTemplate,
  deleteFeeTemplate as sdk_deleteFeeTemplate,
  listFeeTemplates as sdk_listFeeTemplates,
  generateFee as sdk_generateFee,
  deleteStudentFee as sdk_deleteStudentFee,
  processPayment as sdk_processPayment,
  deletePayment as sdk_deletePayment,
  listJournalEntries as sdk_listJournalEntries,
  getJournalEntry as sdk_getJournalEntry,
  createJournalEntry as sdk_createJournalEntry,
  reverseJournalEntry as sdk_reverseJournalEntry,
  deleteJournalEntry as sdk_deleteJournalEntry,
  splitFee as sdk_splitFee,
  refundFee as sdk_refundFee,
  listDiscountTemplates as sdk_listDiscountTemplates,
  createDiscountTemplate as sdk_createDiscountTemplate,
  deleteDiscountTemplate as sdk_deleteDiscountTemplate,
} from "@orbis/sdk";
import type {
  AccountDto,
  CreateAccountRequest,
  UpdateAccountRequest,
  FeeTemplateDto,
  CreateFeeTemplateRequest,
  UpdateFeeTemplateRequest,
  StudentFeeDto,
  StudentFeeSummaryDto,
  GenerateFeeRequest,
  PaymentDto,
  ProcessPaymentRequest,
  CurrencyDto,
  CurrencyInput,
  PaginatedList,
  JournalEntryDto,
  CreateJournalEntryRequest,
  ReverseJournalRequest,
  SplitFeeRequest,
  RefundStudentFeeRequest,
  DiscountTemplateDto,
  CreateDiscountTemplateRequest,
  StudentFeeFilterParams,
  FinanceOverviewFilter,
  FinanceOverviewDto,
  PaymentFilterParams,
  StatementResponseDto,
  StatementFilterParams,
  ProcessDisbursementRequest,
  CreateSubAccountRequest,
  CostCenterDto,
  CreateCostCenterRequest,
  UpdateCostCenterRequest,
  AccountBalanceDto,
  AccountBalancesQuery,
  SetOpeningBalanceRequest,
  DualCurrencyEntryRequest,
  InterBranchEntryRequest,
  SettleGatewayPayoutRequest,
  PostPayrollRequest,
  DisbursePayrollRequest,
} from "../types";

export function createFinanceApi(transport: ApiTransport) {
  const api = {
    // ── Finance ─────────────────────────────────────────────────
    async createAccount(req: CreateAccountRequest): Promise<AccountDto> {
      return transport.call(
        sdk_createAccount({ client: transport.client, body: req }),
      );
    },

    async listAccounts(): Promise<AccountDto[]> {
      return (
        transport.call(sdk_listAccounts({ client: transport.client })) ?? []
      );
    },

    async getAccount(id: string): Promise<AccountDto> {
      return transport.call(
        sdk_getAccount({ client: transport.client, path: { id } }),
      );
    },

    async updateAccount(
      id: string,
      req: UpdateAccountRequest,
    ): Promise<AccountDto> {
      return transport.call(
        sdk_updateAccount({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteAccount(id: string): Promise<boolean> {
      await transport.call(
        sdk_deleteAccount({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async createFeeTemplate(
      req: CreateFeeTemplateRequest,
    ): Promise<FeeTemplateDto> {
      return transport.call(
        sdk_createFeeTemplate({ client: transport.client, body: req }),
      );
    },

    async getFeeTemplate(id: string): Promise<FeeTemplateDto> {
      return transport.call(
        sdk_getFeeTemplate({ client: transport.client, path: { id } }),
      );
    },

    async updateFeeTemplate(
      id: string,
      req: UpdateFeeTemplateRequest,
    ): Promise<FeeTemplateDto> {
      return transport.call(
        sdk_updateFeeTemplate({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteFeeTemplate(id: string): Promise<boolean> {
      await transport.call(
        sdk_deleteFeeTemplate({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async listFeeTemplates(): Promise<FeeTemplateDto[]> {
      return (
        transport.call(sdk_listFeeTemplates({ client: transport.client })) ?? []
      );
    },

    async generateStudentFee(req: GenerateFeeRequest): Promise<StudentFeeDto> {
      return transport.call(
        sdk_generateFee({ client: transport.client, body: req }),
      );
    },

    async getStudentFeeSummary(
      filter?: Pick<
        StudentFeeFilterParams,
        "student_id" | "org_unit_id" | "from_date" | "to_date" | "currency_code"
      >,
    ): Promise<StudentFeeSummaryDto[]> {
      const query = new URLSearchParams();
      for (const [key, value] of Object.entries(filter ?? {})) {
        if (value) query.set(key, value);
      }
      const queryString = query.toString();
      return transport.fetchApi(
        `/api/v1/student-fees/summary${queryString ? `?${queryString}` : ""}`,
      );
    },

    async getFinanceOverview(
      filter?: FinanceOverviewFilter,
    ): Promise<FinanceOverviewDto> {
      const query = new URLSearchParams();
      for (const [key, value] of Object.entries(filter ?? {})) {
        if (value) query.set(key, value);
      }
      const queryString = query.toString();
      return transport.fetchApi(
        `/api/v1/finance/overview${queryString ? `?${queryString}` : ""}`,
      );
    },

    async listStudentFees(
      filter?: StudentFeeFilterParams,
    ): Promise<StudentFeeDto[]> {
      const firstPage = await api.listStudentFeesPaginated({
        ...filter,
        page: 1,
        page_size: 100,
      });
      if (firstPage.total_pages <= 1) return firstPage.items;
      const remainingPages = await Promise.all(
        Array.from({ length: firstPage.total_pages - 1 }, (_, index) =>
          api.listStudentFeesPaginated({
            ...filter,
            page: index + 2,
            page_size: 100,
          }),
        ),
      );
      return firstPage.items.concat(
        ...remainingPages.map((page) => page.items),
      );
    },

    async listStudentFeesPaginated(
      filter?: StudentFeeFilterParams,
    ): Promise<PaginatedList<StudentFeeDto>> {
      const query = new URLSearchParams();
      for (const [key, value] of Object.entries({
        ...filter,
        page_size: Math.min(Math.max(filter?.page_size ?? 50, 1), 100),
      })) {
        if (value !== undefined && value !== null)
          query.set(key, String(value));
      }
      return transport.fetchApi(`/api/v1/student-fees?${query.toString()}`);
    },

    async deleteStudentFee(id: string): Promise<boolean> {
      await transport.call(
        sdk_deleteStudentFee({ client: transport.client, path: { id } }),
      );
      return true;
    },

    gatewayPaymentStatus(id: string) {
      return transport.fetchApi<{ status: string | null }>(
        `/api/v1/payments/attempts/${encodeURIComponent(id)}`,
      );
    },

    async processPayment(req: ProcessPaymentRequest): Promise<PaymentDto> {
      return transport.call(
        sdk_processPayment({ client: transport.client, body: req }),
      );
    },

    async createPaymentCheckoutLink(
      req: import("../types").CreateCheckoutLinkRequest,
    ): Promise<import("../types").CheckoutLinkResultDto> {
      return (await transport.call(
        transport.client.post({
          url: "/api/v1/payments/checkout-link",
          body: req,
        }),
      )) as import("../types").CheckoutLinkResultDto;
    },

    async listPayments(filter?: PaymentFilterParams): Promise<PaymentDto[]> {
      const firstPage = await api.listPaymentsPaginated({
        ...filter,
        page: 1,
        page_size: 100,
      });
      if (firstPage.total_pages <= 1) return firstPage.items;
      const remainingPages = await Promise.all(
        Array.from({ length: firstPage.total_pages - 1 }, (_, index) =>
          api.listPaymentsPaginated({
            ...filter,
            page: index + 2,
            page_size: 100,
          }),
        ),
      );
      return firstPage.items.concat(
        ...remainingPages.map((page) => page.items),
      );
    },

    async listPaymentsPaginated(
      filter?: PaymentFilterParams,
    ): Promise<PaginatedList<PaymentDto>> {
      const query = new URLSearchParams();
      for (const [key, value] of Object.entries({
        ...filter,
        page_size: Math.min(Math.max(filter?.page_size ?? 50, 1), 100),
      })) {
        if (value !== undefined && value !== null)
          query.set(key, String(value));
      }
      return transport.fetchApi(`/api/v1/payments?${query.toString()}`);
    },

    async listBulkFeeSections(): Promise<import("../types").BulkFeeSection[]> {
      return transport.fetchApi("/api/v1/student-fees/bulk");
    },

    async bulkStudentFee(
      request: import("../types").BulkStudentFeeRequest,
    ): Promise<import("../types").BulkStudentFeeResult> {
      return transport.fetchApi("/api/v1/student-fees/bulk", {
        method: "POST",
        body: JSON.stringify(request),
      });
    },

    async updatePayment(
      id: string,
      request:
        | { operation: "reference"; reference: string; reason: string }
        | { operation: "reverse"; reason: string },
    ): Promise<boolean> {
      return transport.fetchApi<boolean>(
        `/api/v1/payments/${encodeURIComponent(id)}`,
        { method: "PATCH", body: JSON.stringify(request) },
      );
    },

    async deletePayment(id: string): Promise<boolean> {
      await transport.call(
        sdk_deletePayment({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async listCurrencies(): Promise<CurrencyDto[]> {
      return transport.fetchApi("/api/v1/currencies");
    },

    async createCurrency(request: CurrencyInput): Promise<void> {
      await transport.fetchApi("/api/v1/currencies", {
        method: "POST",
        body: JSON.stringify(request),
      });
    },

    async updateCurrency(code: string, request: CurrencyInput): Promise<void> {
      await transport.fetchApi(
        `/api/v1/currencies/${encodeURIComponent(code)}`,
        {
          method: "PATCH",
          body: JSON.stringify(request),
        },
      );
    },

    async listJournalEntries(): Promise<JournalEntryDto[]> {
      return (
        transport.call(sdk_listJournalEntries({ client: transport.client })) ??
        []
      );
    },

    async getJournalEntry(id: string): Promise<JournalEntryDto> {
      return transport.call(
        sdk_getJournalEntry({ client: transport.client, path: { id } }),
      );
    },

    async createJournalEntry(
      req: CreateJournalEntryRequest,
    ): Promise<JournalEntryDto> {
      return transport.call(
        sdk_createJournalEntry({ client: transport.client, body: req }),
      );
    },

    async reverseJournalEntry(
      id: string,
      req: ReverseJournalRequest,
    ): Promise<JournalEntryDto> {
      return transport.call(
        sdk_reverseJournalEntry({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteJournalEntry(id: string): Promise<boolean> {
      await transport.call(
        sdk_deleteJournalEntry({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async splitStudentFee(
      id: string,
      req: SplitFeeRequest,
    ): Promise<StudentFeeDto[]> {
      return (
        transport.call(
          sdk_splitFee({ client: transport.client, path: { id }, body: req }),
        ) ?? []
      );
    },

    async refundStudentFee(
      id: string,
      req: RefundStudentFeeRequest,
    ): Promise<StudentFeeDto> {
      return transport.call(
        sdk_refundFee({ client: transport.client, path: { id }, body: req }),
      );
    },

    async listDiscountTemplates(): Promise<DiscountTemplateDto[]> {
      return (
        transport.call(
          sdk_listDiscountTemplates({ client: transport.client }),
        ) ?? []
      );
    },

    async createDiscountTemplate(
      req: CreateDiscountTemplateRequest,
    ): Promise<DiscountTemplateDto> {
      return transport.call(
        sdk_createDiscountTemplate({ client: transport.client, body: req }),
      );
    },

    async deleteDiscountTemplate(id: string): Promise<boolean> {
      await transport.call(
        sdk_deleteDiscountTemplate({ client: transport.client, path: { id } }),
      );
      return true;
    },

    async getAccountStatement(
      filter: StatementFilterParams,
    ): Promise<StatementResponseDto> {
      const query = new URLSearchParams();
      if (filter.account_id) query.set("account_id", filter.account_id);
      if (filter.entity_type) query.set("entity_type", filter.entity_type);
      if (filter.entity_id) query.set("entity_id", filter.entity_id);
      if (filter.start_date) query.set("start_date", filter.start_date);
      if (filter.end_date) query.set("end_date", filter.end_date);
      if (filter.currency_code || filter.currency)
        query.set("currency_code", (filter.currency_code || filter.currency)!);

      if (filter.all_currencies) query.set("all_currencies", "true");

      const qs = query.toString();
      return transport.fetchApi<StatementResponseDto>(
        `/api/v1/finance/statement${qs ? `?${qs}` : ""}`,
      );
    },

    async processDisbursement(
      req: ProcessDisbursementRequest,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        "/api/v1/finance/disbursements",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async createSubAccount(req: CreateSubAccountRequest): Promise<AccountDto> {
      return transport.fetchApi<AccountDto>("/api/v1/finance/sub-accounts", {
        method: "POST",
        body: JSON.stringify(req),
      });
    },

    async settleGatewayPayout(
      req: SettleGatewayPayoutRequest,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        "/api/v1/finance/gateway/settlement",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    previewPayroll(period: string) {
      return transport.fetchApi<import("../types").PayrollItemInputDto[]>(
        `/api/v1/finance/payroll/preview?${new URLSearchParams({ period })}`,
      );
    },

    async postPayrollAccrual(
      req: PostPayrollRequest,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        "/api/v1/finance/payroll/accrual",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async disbursePayroll(
      req: DisbursePayrollRequest,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        "/api/v1/finance/payroll/disbursement",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async listCostCenters(): Promise<CostCenterDto[]> {
      return transport.fetchApi<CostCenterDto[]>("/api/v1/cost-centers");
    },

    async createCostCenter(
      req: CreateCostCenterRequest,
    ): Promise<CostCenterDto> {
      return transport.fetchApi<CostCenterDto>("/api/v1/cost-centers", {
        method: "POST",
        body: JSON.stringify(req),
      });
    },

    async updateCostCenter(
      id: string,
      req: UpdateCostCenterRequest,
    ): Promise<CostCenterDto> {
      return transport.fetchApi<CostCenterDto>(`/api/v1/cost-centers/${id}`, {
        method: "PATCH",
        body: JSON.stringify(req),
      });
    },

    async deleteCostCenter(id: string): Promise<boolean> {
      return transport.fetchApi<boolean>(`/api/v1/cost-centers/${id}`, {
        method: "DELETE",
      });
    },

    async closeCalendarAccounting(
      calendarId: string,
      retainedEarningsAccountId: string,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        `/api/v1/finance/calendars/${calendarId}/close`,
        {
          method: "POST",
          body: JSON.stringify({
            retained_earnings_account_id: retainedEarningsAccountId,
          }),
        },
      );
    },

    async listAccountBalances(
      query?: AccountBalancesQuery,
    ): Promise<AccountBalanceDto[]> {
      const qs = new URLSearchParams();
      if (query?.calendar_id) qs.set("calendar_id", query.calendar_id);
      if (query?.org_unit_id) qs.set("org_unit_id", query.org_unit_id);
      if (query?.cost_center_id) qs.set("cost_center_id", query.cost_center_id);
      if (query?.currency_code) qs.set("currency_code", query.currency_code);
      const suffix = qs.toString() ? `?${qs.toString()}` : "";
      return transport.fetchApi<AccountBalanceDto[]>(
        `/api/v1/account-balances${suffix}`,
      );
    },

    async setOpeningBalance(
      req: SetOpeningBalanceRequest,
    ): Promise<AccountBalanceDto> {
      return transport.fetchApi<AccountBalanceDto>(
        "/api/v1/account-balances/opening",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async createDualCurrencyEntry(
      req: DualCurrencyEntryRequest,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        "/api/v1/journal-entries/dual-currency",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async createInterBranchEntry(
      req: InterBranchEntryRequest,
    ): Promise<JournalEntryDto> {
      return transport.fetchApi<JournalEntryDto>(
        "/api/v1/journal-entries/inter-branch",
        {
          method: "POST",
          body: JSON.stringify(req),
        },
      );
    },

    async ensureBranchClearingAccount(orgUnitId: string): Promise<AccountDto> {
      return transport.fetchApi<AccountDto>(
        `/api/v1/finance/branches/${orgUnitId}/clearing-account`,
        {
          method: "POST",
        },
      );
    },
  };
  return api;
}
