/**
 * @module startup
 *
 * Startup orchestrator — determines the correct startup phase by checking:
 * 1. Connection config validity
 * 2. Database connectivity
 * 3. Organization existence (bootstrap status)
 *
 * Uses the unified `api` client (OrbisApiClient) — same interface for
 * both LocalClient (Tauri IPC) and RemoteClient (HTTP).
 */

import { api, configureApiClient, isDesktopApp } from "#lib/api";
import { invokeDesktopCommand } from "#lib/api/desktop-command-performance";
import type {
  StartupPhase,
  ConnectionConfig,
  ConnectionValidation,
  ConnectResult,
} from "#lib/api/types";

export interface StartupState {
  phase: StartupPhase;
  config?: ConnectionConfig;
  error?: string;
  connected: boolean;
}

/**
 * Run the startup sequence and determine the current phase.
 *
 * This is the single entry point called by the root page on mount.
 */
export async function resolveStartupPhase(): Promise<StartupState> {
  try {
    // Step 1: Load & validate connection config without mutating the active API transport
    const config = isDesktopApp
      ? await invokeDesktopCommand<ConnectionConfig>("connection_get_config")
      : await api.connectionGetConfig();
    const validation = isDesktopApp
      ? await invokeDesktopCommand<ConnectionValidation>("connection_validate")
      : await api.connectionValidate();

    if (!validation.is_valid) {
      return {
        phase: "connection_setup",
        config,
        connected: false,
        error: validation.message,
      };
    }

    try {
      const connected = isDesktopApp
        ? await invokeDesktopCommand<ConnectResult>("connection_connect")
        : await api.connectionConnect();
      if (connected.mode === "api" && connected.server_url) {
        configureApiClient("api", connected.server_url);
      } else if (isDesktopApp) {
        configureApiClient("local");
      }
    } catch (e) {
      return {
        phase: "connection_setup",
        config,
        connected: false,
        error: e instanceof Error ? e.message : String(e),
      };
    }

    // Step 3: Check organization bootstrap completion (not just org row existence)
    let isBootstrapped: boolean;
    try {
      const status = await api.bootstrapGetStatus();
      isBootstrapped = status.status === "completed";
    } catch {
      try {
        isBootstrapped = await api.systemHasOrganization();
      } catch (error) {
        return {
          phase: "connection_setup",
          config,
          connected: false,
          error: error instanceof Error ? error.message : String(error),
        };
      }
    }

    if (!isBootstrapped) {
      return {
        phase: "bootstrap",
        config,
        connected: true,
      };
    }

    return {
      phase: "login", // Organization exists — proceed to auth
      config,
      connected: true,
    };
  } catch (e) {
    return {
      phase: "error",
      connected: false,
      error: e instanceof Error ? e.message : String(e),
    };
  }
}
