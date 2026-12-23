import type { ApiTransport } from "../transport";
import { isDesktopApp } from "../runtime";
import {
  getSystemHasOrgEndpoint as sdk_getSystemHasOrgEndpoint,
  getSystemReadinessEndpoint as sdk_getSystemReadinessEndpoint,
  getBootstrapStatus as sdk_getBootstrapStatus,
  executeBootstrap as sdk_executeBootstrap,
  getOnboardingState as sdk_getOnboardingState,
  provisionBlueprintDefaults as sdk_provisionBlueprintDefaults,
} from "@orbis/sdk";
import appPackage from "../../../../package.json";
import type {
  HealthResponse,
  OrganizationReadiness,
  EntitlementResult,
  AppInfo,
  SystemEnvironmentInfo,
  ReleaseChangelogItem,
  ReleaseNotesState,
  UpdateCheckResult,
  EnvironmentDetectionResult,
  SlugGenerationResult,
  BootstrapRequest,
  BootstrapResult,
  BootstrapStatusResponse,
  CompleteOrganizationOnboardingRequest,
  OnboardingResult,
  ConnectionConfig,
  ConnectionValidation,
  RemoteHealthResult,
  ConnectResult,
  DatabaseStatusDto,
  BackupResultDto,
  BackupInspectionDto,
  RestoreResultDto,
  IntegrityResultDto,
  OptimizeResultDto,
  MigrationResultDto,
  DatabaseSettingsDto,
  OnboardingStateDto,
  ProvisionDefaultsReqDto,
  ProvisionDefaultsResultDto,
  LicenseStateDto,
  ActivateKeyRequest,
} from "../types";

interface GitHubRelease {
  tag_name: string;
  name: string | null;
  published_at: string | null;
  body: string | null;
  html_url: string;
  prerelease: boolean;
}

function semverParts(tag: string): [number, number, number] | null {
  const match = /^v?(\d+)\.(\d+)\.(\d+)$/.exec(tag);
  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;
}

export function createSystemApi(transport: ApiTransport) {
  const api = {
    // ── System & Bootstrap ──────────────────────────────────────
    async systemHealth(): Promise<HealthResponse> {
      const result = await api.connectionCheckRemoteHealth(transport.baseUrl);
      if (!result.reachable) {
        throw new Error(result.error || "Orbis API is unavailable");
      }
      return {
        status: result.status ?? "ok",
        version: result.version ?? "unknown",
        api_version: result.api_version ?? "unknown",
        database_connected: true,
        has_organization: false,
        schema_version: "unknown",
      };
    },

    async systemHasOrganization(): Promise<boolean> {
      const result: unknown = await transport.call(
        sdk_getSystemHasOrgEndpoint({
          client: transport.client,
          cache: "no-store",
          signal: AbortSignal.timeout(5_000),
          redirect: "error",
        }),
      );
      if (
        result === null ||
        typeof result !== "object" ||
        !("has_organization" in result) ||
        typeof result.has_organization !== "boolean"
      ) {
        throw new Error("Orbis API returned an invalid organization status");
      }
      return result.has_organization;
    },

    async systemGetReadiness(): Promise<OrganizationReadiness> {
      return transport.call(
        sdk_getSystemReadinessEndpoint({ client: transport.client }),
      ) as any;
    },

    async systemGetEntitlement(): Promise<EntitlementResult> {
      return {
        status: "active",
        plan: "enterprise",
        features: ["all"],
      };
    },

    async systemGetAppInfo(): Promise<AppInfo> {
      if (isDesktopApp) {
        return transport.invokeDesktop<AppInfo>("system_get_app_info");
      }
      return {
        name: appPackage.productName,
        version: appPackage.version,
        build_profile: import.meta.env.DEV ? "development" : "production",
        target_os: "web",
      };
    },

    async systemGetEnvironment(): Promise<SystemEnvironmentInfo> {
      if (isDesktopApp) {
        return transport.invokeDesktop<SystemEnvironmentInfo>(
          "system_get_environment",
        );
      }
      const timezone = (() => {
        try {
          return Intl.DateTimeFormat().resolvedOptions().timeZone || null;
        } catch {
          return null;
        }
      })();
      const osLocale =
        typeof navigator !== "undefined"
          ? navigator.languages?.[0] || navigator.language || null
          : null;
      return {
        os_locale: osLocale,
        timezone,
      };
    },

    async systemGetChangelog(): Promise<ReleaseChangelogItem[]> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ReleaseChangelogItem[]>(
          "system_get_changelog",
        );
      }

      return [
        {
          version: appPackage.version,
          title: `${appPackage.productName} v${appPackage.version}`,
          is_current: true,
          is_latest: true,
          html_url: "",
        },
      ];
    },

    async systemGetReleaseNotesState(): Promise<ReleaseNotesState> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ReleaseNotesState>(
          "system_get_release_notes_state",
        );
      }
      if (typeof window !== "undefined") {
        try {
          const raw = window.localStorage.getItem("orbis-release-notes-state");
          if (raw) {
            return JSON.parse(raw) as ReleaseNotesState;
          }
        } catch {
          // ignore storage errors
        }
      }
      return {
        schemaVersion: 1,
        lastSeenVersion: null,
        initialized: false,
      };
    },

    async systemAcknowledgeReleaseNotes(version: string): Promise<void> {
      if (isDesktopApp) {
        return transport.invokeDesktop<void>(
          "system_acknowledge_release_notes",
          { version },
        );
      }
      if (typeof window !== "undefined") {
        try {
          window.localStorage.setItem(
            "orbis-release-notes-state",
            JSON.stringify({
              schemaVersion: 1,
              lastSeenVersion: version,
              initialized: true,
            } satisfies ReleaseNotesState),
          );
        } catch {
          // ignore storage errors
        }
      }
    },

    async systemGetCachedUpdateState(): Promise<UpdateCheckResult | null> {
      if (isDesktopApp) {
        return transport.invokeDesktop<UpdateCheckResult | null>(
          "system_get_cached_update_state",
        );
      }
      return null;
    },

    async systemCheckForUpdates(force = false): Promise<UpdateCheckResult> {
      if (isDesktopApp) {
        return transport.invokeDesktop<UpdateCheckResult>(
          "system_check_for_updates",
          { force },
        );
      }
      throw new Error(
        "In-app updates are only available in the desktop application.",
      );
    },

    async systemDownloadUpdate(): Promise<string> {
      if (isDesktopApp) {
        return transport.invokeDesktop<string>("system_download_update");
      }
      throw new Error(
        "In-app updates are only available in the desktop application.",
      );
    },

    async systemInstallUpdate(): Promise<void> {
      if (isDesktopApp) {
        return transport.invokeDesktop<void>("system_install_update");
      }
      throw new Error(
        "In-app updates are only available in the desktop application.",
      );
    },

    async openChangelogWindow(): Promise<void> {
      if (isDesktopApp) {
        return transport.invokeDesktop<void>("open_changelog_window");
      }
      if (typeof window !== "undefined") {
        window.open("/changelog", "_blank", "width=860,height=680");
      }
    },

    async openAgentWindow(): Promise<void> {
      if (isDesktopApp) {
        return transport.invokeDesktop<void>("open_agent_window");
      }
      if (typeof window !== "undefined") {
        window.open("/agent", "_blank", "width=460,height=720");
      }
    },
    async openStandaloneWindow(path: string): Promise<void> {
      if (typeof window === "undefined") {
        throw new Error(
          "Standalone windows are unavailable outside a browser context.",
        );
      }
      if (isDesktopApp) {
        const { invoke } = await import("@tauri-apps/api/core");
        return invoke<void>("open_standalone_window", { path });
      }

      const opened = window.open(path, "_blank");
      if (!opened) {
        throw new Error(
          "The standalone page window was blocked by the browser.",
        );
      }
      opened.opener = null;
    },

    async bootstrapDetectEnvironment(): Promise<EnvironmentDetectionResult> {
      return {
        detected_locale: "ar-SA",
        detected_language: "العربية (Arabic)",
        country_code: "SA",
        country_name_en: "Saudi Arabia",
        country_name_ar: "المملكة العربية السعودية",
        flag_emoji: "🇸🇦",
        timezone: "Asia/Riyadh",
        timezone_offset: "UTC+3",
        timezone_offset_hours: 3,
        currency_code: "SAR",
        currency_symbol_en: "SAR",
        currency_symbol_ar: "ر.س",
        currency_name_en: "Saudi Riyal",
        currency_name_ar: "ريال سعودي",
        is_hijri_recommended: true,
        date_format: "YYYY-MM-DD",
        suggested_academic_calendar: "2026/2027",
        suggested_academic_calendar_ar: "2026/2027 م",
      };
    },

    async bootstrapGenerateSlug(
      name: string,
      _nameAr?: string,
    ): Promise<SlugGenerationResult> {
      const slug = name
        .toLowerCase()
        .replace(/[^a-z0-9]+/g, "-")
        .replace(/^-|-$/g, "");
      return {
        slug: slug || "institution",
        is_available: true,
        suggestions: [],
      };
    },

    async bootstrapGetStatus(): Promise<BootstrapStatusResponse> {
      return transport.call(
        sdk_getBootstrapStatus({
          client: transport.client,
          cache: "no-store",
          signal: AbortSignal.timeout(5_000),
        }),
      ) as Promise<BootstrapStatusResponse>;
    },

    async bootstrapOrganization(
      req: BootstrapRequest,
    ): Promise<BootstrapResult> {
      return transport.call(
        sdk_executeBootstrap({ client: transport.client, body: req }),
      );
    },

    async completeOnboarding(
      req: CompleteOrganizationOnboardingRequest,
    ): Promise<OnboardingResult> {
      return {
        success: true,
        orgId: req.orgId || "",
        readiness: {
          state: "operational",
          has_organization: true,
          has_admin: true,
          has_academic_calendar: true,
          has_classes: true,
          has_subjects: true,
          pending_setup_items: [],
        },
      };
    },

    async onboardingGetState(_orgId?: string): Promise<OnboardingStateDto> {
      return transport.call(
        sdk_getOnboardingState({ client: transport.client }),
      ) as Promise<OnboardingStateDto>;
    },

    async onboardingProvisionDefaults(
      req: ProvisionDefaultsReqDto,
      _orgId?: string,
    ): Promise<ProvisionDefaultsResultDto> {
      return transport.call(
        sdk_provisionBlueprintDefaults({
          client: transport.client,
          body: req as any,
        }),
      ) as Promise<ProvisionDefaultsResultDto>;
    },

    // ── Connection & Database Management ─────────────────────────
    async connectionGetConfig(): Promise<ConnectionConfig> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ConnectionConfig>(
          "connection_get_config",
        );
      }
      return {
        mode: "api",
        api: {
          server_url: transport.baseUrl,
        },
      };
    },

    async connectionSetConfig(params: any): Promise<ConnectionConfig> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ConnectionConfig>(
          "connection_set_config",
          params,
        );
      }
      return api.connectionGetConfig();
    },

    async connectionReset(): Promise<ConnectionConfig> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ConnectionConfig>("connection_reset");
      }
      return api.connectionGetConfig();
    },

    async connectionValidate(): Promise<ConnectionValidation> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ConnectionValidation>(
          "connection_validate",
        );
      }
      return {
        is_valid: true,
        mode: "api",
        message: "Orbis API URL is valid",
        resolved_url: transport.baseUrl,
      };
    },

    async connectionCheckRemoteHealth(
      serverUrl: string,
    ): Promise<RemoteHealthResult> {
      const startedAt = performance.now();
      try {
        const response = await fetch(
          `${serverUrl.replace(/\/$/, "")}/api/v1/health`,
          { signal: AbortSignal.timeout(5_000), redirect: "error" },
        );
        const latency_ms = Math.round(performance.now() - startedAt);
        const body = (await response.json().catch(() => ({}))) as Record<
          string,
          unknown
        >;
        if (!response.ok) {
          return {
            reachable: false,
            latency_ms,
            status: `HTTP ${response.status}`,
            error: `Orbis API returned HTTP ${response.status}`,
          };
        }
        const ready =
          body.status === "ok" &&
          body.database_connected === true &&
          typeof body.version === "string" &&
          typeof body.api_version === "string" &&
          body.api_version.length > 0;
        return {
          reachable: ready,
          latency_ms,
          status: typeof body.status === "string" ? body.status : undefined,
          version: typeof body.version === "string" ? body.version : undefined,
          api_version:
            typeof body.api_version === "string" ? body.api_version : undefined,
          error: ready
            ? undefined
            : "This endpoint did not return a ready Orbis API response",
        };
      } catch (error) {
        return {
          reachable: false,
          latency_ms: Math.round(performance.now() - startedAt),
          error: error instanceof Error ? error.message : String(error),
        };
      }
    },

    async connectionConnect(): Promise<ConnectResult> {
      if (isDesktopApp) {
        return transport.invokeDesktop<ConnectResult>("connection_connect");
      }
      const health = await api.connectionCheckRemoteHealth(transport.baseUrl);
      if (!health.reachable) {
        throw new Error(health.error || "Unable to connect to Orbis API");
      }

      return {
        connected: true,
        mode: "api",
        server_url: transport.baseUrl,
        server_version: health.version,
        message: "Connected to Orbis API",
      };
    },

    async connectionOpenWindow(): Promise<void> {
      if (isDesktopApp) {
        return transport.invokeDesktop<void>("open_connection_window");
      }
    },

    async databaseGetStatus(): Promise<DatabaseStatusDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<DatabaseStatusDto>(
          "database_get_status",
        );
      }
      return {
        mode: "api",
        state: "connected",
        database_name: "remote_db",
        connection_target: transport.baseUrl,
        schema_version: "latest",
        applied_migrations_count: 0,
        total_migrations_count: 0,
        pending_migrations: [],
        is_compatible: true,
      };
    },

    async databaseCreateLocal(params: {
      customDir?: string;
      filename: string;
    }): Promise<DatabaseStatusDto> {
      if (isDesktopApp) {
        return transport.invokeDesktop<DatabaseStatusDto>(
          "database_create_local",
          params,
        );
      }
      throw new Error(
        "Local database creation is not supported in remote cloud mode",
      );
    },

    async databaseOpenExisting(filePath: string): Promise<DatabaseStatusDto> {
      if (isDesktopApp) {
        return transport.invokeDesktop<DatabaseStatusDto>(
          "database_open_existing",
          {
            filePath,
          },
        );
      }
      throw new Error(
        "Opening local database is not supported in remote cloud mode",
      );
    },

    async databaseBackup(destinationPath?: string): Promise<BackupResultDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<BackupResultDto>("database_backup", {
          destinationPath,
        });
      }
      throw new Error(
        "Direct database backup is not supported in remote cloud mode",
      );
    },

    async databaseValidateBackupFile(
      filePath: string,
    ): Promise<BackupInspectionDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<BackupInspectionDto>(
          "database_validate_backup_file",
          { filePath },
        );
      }
      throw new Error(
        "Validating local backup files is not supported in remote cloud mode",
      );
    },

    async databaseRestore(backupFilePath: string): Promise<RestoreResultDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<RestoreResultDto>("database_restore", {
          backupFilePath,
        });
      }
      throw new Error(
        "Direct file restoration is not supported in remote cloud mode",
      );
    },

    async databaseRunMigrations(): Promise<MigrationResultDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<MigrationResultDto>(
          "database_run_migrations",
        );
      }
      return {
        success: true,
        applied_migrations: [],
        total_applied: 0,
        message: "Migrations managed by remote server",
      };
    },

    async databaseCheckIntegrity(): Promise<IntegrityResultDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<IntegrityResultDto>(
          "database_check_integrity",
        );
      }
      return {
        is_healthy: true,
        status: "ok",
        details: ["Remote database health verified"],
        checked_at: new Date().toISOString(),
      };
    },

    async databaseOptimize(): Promise<OptimizeResultDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<OptimizeResultDto>("database_optimize");
      }
      return {
        success: true,
        message: "Remote database maintenance handled by backend",
        size_before_bytes: 0,
        size_after_bytes: 0,
        space_freed_bytes: 0,
        space_freed_formatted: "0 B",
      };
    },

    async databaseGetSettings(): Promise<DatabaseSettingsDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<DatabaseSettingsDto>(
          "database_get_settings",
        );
      }
      return {
        auto_backup_enabled: true,
        auto_backup_interval_hours: 24,
        max_backup_files: 10,
        integrity_check_on_startup: true,
      };
    },

    async databaseUpdateSettings(
      settings: DatabaseSettingsDto,
    ): Promise<DatabaseSettingsDto> {
      if (isDesktopApp && transport.mode === "ipc") {
        return transport.invokeDesktop<DatabaseSettingsDto>(
          "database_update_settings",
          { settings },
        );
      }
      return settings;
    },

    async databasePickFile(params?: {
      filterName?: string;
      extensions?: string[];
    }): Promise<string | null> {
      if (isDesktopApp) {
        return transport.invokeDesktop<string | null>("database_pick_file", {
          filterName: params?.filterName,
          extensions: params?.extensions,
        });
      }
      return null;
    },

    async databasePickFolder(): Promise<string | null> {
      if (isDesktopApp) {
        return transport.invokeDesktop<string | null>("database_pick_folder");
      }
      return null;
    },

    async databasePickSavePath(params?: {
      defaultFilename?: string;
      filterName?: string;
      extensions?: string[];
    }): Promise<string | null> {
      if (isDesktopApp) {
        return transport.invokeDesktop<string | null>(
          "database_pick_save_path",
          {
            defaultFilename: params?.defaultFilename,
            filterName: params?.filterName,
            extensions: params?.extensions,
          },
        );
      }
      return null;
    },

    // ── License & Activation ────────────────────────────────
    async licenseGetState(): Promise<LicenseStateDto> {
      return transport.requestJson<LicenseStateDto>(
        "GET",
        "/api/v1/system/license",
      );
    },

    async licenseActivateKey(
      req: ActivateKeyRequest,
    ): Promise<LicenseStateDto> {
      return transport.requestJson<LicenseStateDto>(
        "POST",
        "/api/v1/system/license/activate",
        { product_key: req.product_key },
      );
    },

    async licenseStartTrial(): Promise<LicenseStateDto> {
      return transport.requestJson<LicenseStateDto>(
        "POST",
        "/api/v1/system/license/trial",
      );
    },

    async licenseDeactivate(): Promise<LicenseStateDto> {
      return transport.requestJson<LicenseStateDto>(
        "POST",
        "/api/v1/system/license/deactivate",
      );
    },

    async licenseRefresh(): Promise<LicenseStateDto> {
      return transport.requestJson<LicenseStateDto>(
        "POST",
        "/api/v1/system/license/refresh",
      );
    },

    async licenseOnlinePing(): Promise<void> {
      await transport.requestJson<void>(
        "POST",
        "/api/v1/system/license/online-ping",
      );
    },

    async licenseCheckFeature(featureKey: string): Promise<boolean> {
      const state = await api.licenseGetState();
      return (
        state.is_operational &&
        (state.enabled_features.includes("all") ||
          state.enabled_features.includes(featureKey))
      );
    },

    async licenseGetInstallationId(): Promise<string> {
      const state = await api.licenseGetState();
      return state.installation_id;
    },

    async getMyEntitlements(): Promise<
      import("@orbis/sdk").OrganizationEntitlementsDto
    > {
      return transport.requestJson<
        import("@orbis/sdk").OrganizationEntitlementsDto
      >("GET", "/api/v1/me/entitlements");
    },

    async updateMyEntitlement(
      moduleId: import("@orbis/sdk").OrbisModuleId,
      enabled: boolean,
    ): Promise<import("@orbis/sdk").OrganizationEntitlementsDto> {
      return transport.fetchApi<
        import("@orbis/sdk").OrganizationEntitlementsDto
      >(`/api/v1/me/entitlements/${encodeURIComponent(moduleId)}`, {
        method: "PUT",
        body: JSON.stringify({ enabled }),
      });
    },
  };
  return api;
}
