/**
 * @module api/unified-client
 *
 * Composed OrbisApiClient facade delegating to domain-specific API modules
 * over the shared HTTP / Tauri IPC ApiTransport.
 */

import type { OrbisApiClient } from "./types";
import {
  ApiTransport,
  ApiRequestError,
  normalizeIpcBinaryFrame,
} from "./transport";
import { mapStudentDtoToDetail } from "./student-mapper";
import { createAuthApi } from "./domains/auth";
import { createOrgApi } from "./domains/org";
import { createAcademicsApi } from "./domains/academics";
import { createPeopleApi } from "./domains/people";
import { createFinanceApi } from "./domains/finance";
import { createTemplatesApi } from "./domains/templates";
import { createSystemApi } from "./domains/system";
import { createAiApi } from "./domains/ai";
import { createDocumentsApi } from "./domains/documents";
import { createLearningApi } from "./domains/learning";
import { createLiveApi } from "./domains/live";

export { ApiRequestError, normalizeIpcBinaryFrame, mapStudentDtoToDetail };

export class UnifiedClient extends ApiTransport {
  constructor(
    modeOrBaseUrl: "ipc" | "http" | string = "http",
    baseUrl?: string,
  ) {
    super(modeOrBaseUrl, baseUrl);
    Object.assign(
      this,
      createAuthApi(this),
      createOrgApi(this),
      createAcademicsApi(this),
      createPeopleApi(this),
      createFinanceApi(this),
      createTemplatesApi(this),
      createSystemApi(this),
      createAiApi(this),
      createDocumentsApi(this),
      createLearningApi(this),
      createLiveApi(this),
    );
  }
}

export interface UnifiedClient extends OrbisApiClient {}
