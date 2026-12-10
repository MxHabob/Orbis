import { realtimeSync } from "../realtime-sync";
import type { ApiTransport } from "../transport";
import {
  createTemplate as sdk_createTemplate,
  getTemplate as sdk_getTemplate,
  listTemplates as sdk_listTemplates,
  updateTemplate as sdk_updateTemplate,
  deleteTemplate as sdk_deleteTemplate,
  publishTemplate as sdk_publishTemplate,
  archiveTemplate as sdk_archiveTemplate,
  getTemplateVersions as sdk_getTemplateVersions,
  revertTemplateVersion as sdk_revertTemplateVersion,
  previewTemplate as sdk_previewTemplate,
  validateTemplate as sdk_validateTemplate,
  listTemplateBindings as sdk_listTemplateBindings,
  createTemplateBinding as sdk_createTemplateBinding,
  listReportDefinitions as sdk_listReportDefinitions,
  getReportDefinition as sdk_getReportDefinition,
  generateReport as sdk_generateReport,
  getReportJobStatus as sdk_getReportJobStatus,
  downloadReportFile as sdk_downloadReportFile,
  batchPrint as sdk_batchPrint,
  listAuditEvents as sdk_listAuditEvents,
} from "@orbis/sdk";
import type {
  AcademicResultSnapshotDto,
  TemplateDto,
  CreateTemplateRequest,
  UpdateTemplateRequest,
  TemplateVersionDto,
  TemplateBindingDto,
  ValidationResultDto,
  ReportDefinitionDto,
  ReportJobStatusDto,
  BatchPrintParams,
  AuditLogDto,
} from "../types";

export function createTemplatesApi(transport: ApiTransport) {
  const api = {
    // ── Templates ───────────────────────────────────────────────
    async createTemplate(req: CreateTemplateRequest): Promise<TemplateDto> {
      return transport.call(
        sdk_createTemplate({ client: transport.client, body: req }),
      );
    },

    async getTemplate(id: string): Promise<TemplateDto> {
      return transport.call(
        sdk_getTemplate({ client: transport.client, path: { id } }),
      );
    },

    async listTemplates(filter?: {
      documentType?: string;
      entityType?: string;
      status?: string;
    }): Promise<TemplateDto[]> {
      const templates = await transport.call(
        sdk_listTemplates({
          client: transport.client,
          query: {
            document_type: filter?.documentType,
            entity_type: filter?.entityType,
            status: filter?.status,
          },
        }),
      );
      if (!Array.isArray(templates)) {
        throw new Error("Invalid template list response");
      }
      return templates;
    },

    async updateTemplate(
      id: string,
      req: UpdateTemplateRequest,
    ): Promise<TemplateDto> {
      return transport.call(
        sdk_updateTemplate({
          client: transport.client,
          path: { id },
          body: req,
        }),
      );
    },

    async deleteTemplate(id: string): Promise<void> {
      await transport.call(
        sdk_deleteTemplate({ client: transport.client, path: { id } }),
      );
    },

    async publishTemplate(id: string): Promise<TemplateDto> {
      return transport.call(
        sdk_publishTemplate({ client: transport.client, path: { id } }),
      );
    },

    async archiveTemplate(id: string): Promise<void> {
      await transport.call(
        sdk_archiveTemplate({ client: transport.client, path: { id } }),
      );
    },

    async getTemplateVersions(id: string): Promise<TemplateVersionDto[]> {
      return (
        (await transport.call(
          sdk_getTemplateVersions({ client: transport.client, path: { id } }),
        )) ?? []
      );
    },

    async revertTemplateVersion(
      id: string,
      targetVersion: number,
    ): Promise<TemplateDto> {
      return transport.call(
        sdk_revertTemplateVersion({
          client: transport.client,
          path: { id },
          body: { version: targetVersion },
        }),
      );
    },

    async previewTemplate(
      documentJson: string,
      contextData: any,
      locale?: string,
    ): Promise<Uint8Array> {
      const res = await transport.call(
        sdk_previewTemplate({
          client: transport.client,
          body: {
            document_json: documentJson,
            context_data: contextData,
            locale,
          },
        }),
      );
      if (res instanceof Uint8Array) return res;
      if (res instanceof ArrayBuffer) return new Uint8Array(res);
      if (typeof Blob !== "undefined" && res instanceof Blob) {
        return new Uint8Array(await res.arrayBuffer());
      }
      return new Uint8Array(res as any);
    },

    async validateTemplate(documentJson: string): Promise<ValidationResultDto> {
      return transport.call(
        sdk_validateTemplate({
          client: transport.client,
          body: { document_json: documentJson },
        }),
      );
    },

    async syncDefaultTemplates(options?: { reset?: boolean }) {
      return transport.call(
        transport.client.post<{
          200: {
            templates_inserted: number;
            templates_updated: number;
            templates_skipped_customized: number;
            reports_synced: number;
          };
        }>({
          url: "/api/v1/templates/sync-defaults",
          body: { reset: options?.reset ?? false },
        }),
      );
    },

    async listResultSnapshots(query: {
      period_id?: string;
      calendar_id?: string;
      result_type?: string;
    }) {
      const params = new URLSearchParams();
      if (query.period_id) params.set("period_id", query.period_id);
      if (query.calendar_id) params.set("calendar_id", query.calendar_id);
      if (query.result_type) params.set("result_type", query.result_type);
      const qs = params.toString();
      return (
        (await transport.call(
          transport.client.get<{ 200: AcademicResultSnapshotDto[] }>({
            url: `/api/v1/academic-results/snapshots${qs ? `?${qs}` : ""}`,
          }),
        )) ?? []
      );
    },

    async listResultSnapshotHistory(query: {
      period_id?: string;
      calendar_id?: string;
      result_type?: string;
    }): Promise<AcademicResultSnapshotDto[]> {
      const params = new URLSearchParams();
      if (query.period_id) params.set("period_id", query.period_id);
      if (query.calendar_id) params.set("calendar_id", query.calendar_id);
      if (query.result_type) params.set("result_type", query.result_type);
      const qs = params.toString();
      return (
        (await transport.call(
          transport.client.get<{ 200: AcademicResultSnapshotDto[] }>({
            url: `/api/v1/academic-results/snapshots/history${qs ? `?${qs}` : ""}`,
          }),
        )) ?? []
      );
    },

    async approveResultSnapshots(req: {
      section_id: string;
      period_id?: string;
      calendar_id?: string;
    }) {
      const result =
        (await transport.call(
          transport.client.post<{ 200: AcademicResultSnapshotDto[] }>({
            url: "/api/v1/academic-results/approve",
            body: req,
          }),
        )) ?? [];
      realtimeSync.emitLocal("assessment", "/api/v1/academic-results/approve");
      return result;
    },

    async publishResultSnapshots(req: {
      period_id?: string;
      calendar_id?: string;
      section_id?: string;
      result_type: string;
    }) {
      const result = await transport.call(
        transport.client.post<{ 200: { count: number } }>({
          url: "/api/v1/academic-results/publish",
          body: req,
        }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/academic-results/publish");
      return result;
    },

    async reviseResultSnapshots(req: {
      period_id?: string;
      calendar_id?: string;
      section_id?: string;
      result_type: string;
      reason: string;
    }) {
      const result = await transport.call(
        transport.client.post<{ 200: { count: number } }>({
          url: "/api/v1/academic-results/revise",
          body: req,
        }),
      );
      realtimeSync.emitLocal("assessment", "/api/v1/academic-results/revise");
      return result;
    },

    // ── Template Bindings ───────────────────────────────────────
    async listTemplateBindings(
      definitionId: string,
    ): Promise<TemplateBindingDto[]> {
      return (
        (await transport.call(
          sdk_listTemplateBindings({
            client: transport.client,
            path: { definition_id: definitionId },
          }),
        )) ?? []
      );
    },

    async createTemplateBinding(
      definitionId: string,
      templateId: string,
      locale: string,
      format: string,
    ): Promise<TemplateBindingDto> {
      return transport.call(
        sdk_createTemplateBinding({
          client: transport.client,
          path: { definition_id: definitionId },
          body: { template_id: templateId, locale, format },
        }),
      );
    },

    // ── Report Definitions ──────────────────────────────────────
    async listReportDefinitions(
      domain?: string,
      category?: string,
    ): Promise<ReportDefinitionDto[]> {
      return (
        (await transport.call(
          sdk_listReportDefinitions({
            client: transport.client,
            query: { domain, category },
          }),
        )) ?? []
      );
    },

    async getReportDefinition(code: string): Promise<ReportDefinitionDto> {
      return transport.call(
        sdk_getReportDefinition({ client: transport.client, path: { code } }),
      );
    },

    // ── Report Execution & Printing & Audit Logs ───────────────
    async generateReport(
      templateId: string,
      format: string,
      parameters: Record<string, unknown>,
    ): Promise<string> {
      const res = await transport.call(
        sdk_generateReport({
          client: transport.client,
          body: { report_code: templateId, format, parameters },
        }),
      );
      return res.job_id;
    },

    async getReportJobStatus(jobId: string): Promise<ReportJobStatusDto> {
      return transport.call(
        sdk_getReportJobStatus({
          client: transport.client,
          path: { id: jobId },
        }),
      );
    },

    async downloadReportFile(jobId: string): Promise<Uint8Array> {
      const res = await transport.call(
        sdk_downloadReportFile({
          client: transport.client,
          path: { id: jobId },
        }),
      );
      if (res instanceof Uint8Array) return res;
      if (res instanceof ArrayBuffer) return new Uint8Array(res);
      if (res && typeof (res as Blob).arrayBuffer === "function") {
        return new Uint8Array(await (res as Blob).arrayBuffer());
      }
      return new Uint8Array(res as unknown as ArrayBufferLike);
    },

    async batchPrint(req: BatchPrintParams): Promise<Uint8Array> {
      const response = await transport.call(
        sdk_batchPrint({ client: transport.client, body: req as any }),
      );
      return new Uint8Array(await response.arrayBuffer());
    },

    async executeReport(req: {
      reportCode: string;
      scope?:
        | { kind: "student"; student_id: string }
        | { kind: "student_group"; student_ids: string[] }
        | { kind: "section"; section_id: string }
        | { kind: "grade"; grade_id?: string; level?: string }
        | { kind: "organization" }
        | { kind: "org_unit"; org_unit_path: string };
      parameters?: Record<
        string,
        | { type: "id" | "text" | "enum" | "date"; value: string }
        | { type: "id_list"; value: string[] }
      >;
      format: "pdf" | "xlsx" | "csv" | "html" | "json" | "data_only";
      delivery?: "auto" | "sync" | "async";
      bundle?: "auto" | "zip" | "merged_pdf";
      templateId?: string;
      locale?: "ar" | "en";
    }): Promise<Uint8Array> {
      return transport.requestBlob("POST", "/api/v1/reports/execute", req);
    },

    async listAuditLogs(
      limit?: number,
      offset?: number,
    ): Promise<AuditLogDto[]> {
      return (
        (await transport.call(
          sdk_listAuditEvents({
            client: transport.client,
            query: { limit, offset },
          }),
        )) ?? []
      );
    },

    async getEntityAudit(
      entityType: string,
      entityId: string,
      limit?: number,
      offset?: number,
    ): Promise<AuditLogDto[]> {
      return (
        (await transport.call(
          sdk_listAuditEvents({
            client: transport.client,
            query: {
              entity_type: entityType,
              entity_id: entityId,
              limit,
              offset,
            },
          }),
        )) ?? []
      );
    },
  };
  return api;
}
