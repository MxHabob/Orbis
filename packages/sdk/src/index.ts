/**
 * @module @orbis/sdk
 *
 * Generated SDK client and canonical DTO types.
 */

export * from "./gen/index.js";
export {
  createOrbisClient,
  type AuthRecoveryContext,
  type OrbisClientOptions,
  type OrbisClient,
  type ClientOptions,
} from "./create-client.js";
export {
  type OrbisModuleId,
  isModuleEnabled,
  getEnabledModuleIds,
} from "./entitlements.js";
