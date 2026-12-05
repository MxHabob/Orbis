import type { ApiTransport } from "../transport";
import {
  uploadDocument as sdk_uploadDocument,
  uploadFile as sdk_uploadFile,
  listDocuments as sdk_listDocuments,
  getDocument as sdk_getDocument,
  updateDocument as sdk_updateDocument,
  deleteDocument as sdk_deleteDocument,
  archiveDocument as sdk_archiveDocument,
  restoreDocument as sdk_restoreDocument,
  trashDocument as sdk_trashDocument,
  purgeDocument as sdk_purgeDocument,
  listArchivedDocuments as sdk_listArchivedDocuments,
  listTrashDocuments as sdk_listTrashDocuments,
  getAccessUrl as sdk_getAccessUrl,
  createDocumentRequirement as sdk_createDocumentRequirement,
  getDocumentRequirement as sdk_getDocumentRequirement,
  updateDocumentRequirement as sdk_updateDocumentRequirement,
  listDocumentRequirements as sdk_listDocumentRequirements,
  deleteDocumentRequirement as sdk_deleteDocumentRequirement,
  evaluateStudentRequirements as sdk_evaluateStudentRequirements,
  createFolder as sdk_createFolder,
  listFolders as sdk_listFolders,
  getFolder as sdk_getFolder,
  getFolderContents as sdk_getFolderContents,
  getOrCreateStudentFolder as sdk_getOrCreateStudentFolder,
  listCurriculumFolders as sdk_listCurriculumFolders,
  getOrCreateCurriculumFolder as sdk_getOrCreateCurriculumFolder,
  updateFolder as sdk_updateFolder,
  deleteFolder as sdk_deleteFolder,
} from "@orbis/sdk";
import type {
  DocumentDto,
  FolderDto,
  FolderContentsDto,
  CreateFolderRequest,
  UpdateFolderRequest,
  CreateCurriculumFolderRequest,
  UploadDocumentRequest,
  StorageUploadRequest,
  UpdateDocumentRequest,
  DocumentRequirementDto,
  CreateDocumentRequirementRequest,
  UpdateDocumentRequirementRequest,
  StudentDocumentFulfillmentDto,
} from "../types";

export function createDocumentsApi(transport: ApiTransport) {
  const api = {
    // ── Document & Storage Management ───────────────────────────
    async uploadDocument(req: UploadDocumentRequest): Promise<DocumentDto> {
      return (await transport.call(
        sdk_uploadDocument({ client: transport.client, body: req as any }),
      )) as any;
    },

    async uploadFile(req: StorageUploadRequest): Promise<DocumentDto> {
      const formData = new FormData();
      formData.append(
        "file",
        req.file,
        req.name || (req.file instanceof File ? req.file.name : "upload.bin"),
      );
      if (req.category) formData.append("category", req.category);
      if (req.entity_type) formData.append("entity_type", req.entity_type);
      if (req.entity_id) formData.append("entity_id", req.entity_id);
      if (req.org_unit_id) formData.append("org_unit_id", req.org_unit_id);
      if (req.folder_id) formData.append("folder_id", req.folder_id);
      if (req.asset_type) formData.append("asset_type", req.asset_type);
      if (req.description) formData.append("description", req.description);
      if (req.calendar_id) formData.append("calendar_id", req.calendar_id);
      if (req.term_id) formData.append("term_id", req.term_id);
      if (req.tags) formData.append("tags", req.tags);
      if (req.visibility) formData.append("visibility", req.visibility);

      return (await transport.call(
        sdk_uploadFile({
          client: transport.client,
          body: formData as any,
          bodySerializer: null,
          headers: { "Content-Type": null },
        }),
      )) as any;
    },

    async listDocuments(params?: {
      entity_type?: string;
      entity_id?: string;
      folder_id?: string;
    }): Promise<DocumentDto[]> {
      return (
        ((await transport.call(
          sdk_listDocuments({ client: transport.client, query: params as any }),
        )) as any) ?? []
      );
    },

    async listDocumentsByEntity(
      entityType: string,
      entityId: string,
    ): Promise<DocumentDto[]> {
      return api.listDocuments({
        entity_type: entityType,
        entity_id: entityId,
      });
    },

    async getDocument(id: string): Promise<DocumentDto> {
      return (await transport.call(
        sdk_getDocument({ client: transport.client, path: { id } }),
      )) as any;
    },

    async updateDocument(
      id: string,
      req: UpdateDocumentRequest,
    ): Promise<DocumentDto> {
      return (await transport.call(
        sdk_updateDocument({
          client: transport.client,
          path: { id },
          body: req as any,
        }),
      )) as any;
    },

    async deleteDocument(id: string): Promise<void> {
      await transport.call(
        sdk_deleteDocument({ client: transport.client, path: { id } }),
      );
    },

    async archiveDocument(id: string, reason?: string): Promise<DocumentDto> {
      return (await transport.call(
        sdk_archiveDocument({
          client: transport.client,
          path: { id },
          body: { reason: reason ?? null } as any,
        }),
      )) as any;
    },

    async restoreDocument(id: string): Promise<DocumentDto> {
      return (await transport.call(
        sdk_restoreDocument({ client: transport.client, path: { id } }),
      )) as any;
    },

    async trashDocument(id: string): Promise<void> {
      await transport.call(
        sdk_trashDocument({ client: transport.client, path: { id } }),
      );
    },

    async purgeDocument(id: string): Promise<void> {
      await transport.call(
        sdk_purgeDocument({ client: transport.client, path: { id } }),
      );
    },

    async listArchivedDocuments(): Promise<DocumentDto[]> {
      return (
        ((await transport.call(
          sdk_listArchivedDocuments({ client: transport.client }),
        )) as any) ?? []
      );
    },

    async listTrashDocuments(): Promise<DocumentDto[]> {
      return (
        ((await transport.call(
          sdk_listTrashDocuments({ client: transport.client }),
        )) as any) ?? []
      );
    },

    async getDocumentAccessUrl(
      id: string,
      expiresInSeconds?: number,
    ): Promise<string> {
      const res = (await transport.call(
        sdk_getAccessUrl({
          client: transport.client,
          path: { id },
          body: { expires_in_seconds: expiresInSeconds ?? 3600 } as any,
        }),
      )) as any;
      return res?.url ?? "";
    },

    async downloadDocumentFile(id: string): Promise<Blob | Uint8Array> {
      const url = `${transport.baseUrl}/api/v1/storage/${id}/file`;
      const token = transport.token;
      const res = await transport.transportFetch(url, {
        headers: token ? { Authorization: `Bearer ${token}` } : {},
      });
      if (!res.ok)
        throw new Error(`Failed to download file: ${res.statusText}`);
      return await res.blob();
    },

    async createDocumentRequirement(
      req: CreateDocumentRequirementRequest,
    ): Promise<DocumentRequirementDto> {
      return (await transport.call(
        sdk_createDocumentRequirement({
          client: transport.client,
          body: req as any,
        }),
      )) as any;
    },

    async getDocumentRequirement(id: string): Promise<DocumentRequirementDto> {
      return (await transport.call(
        sdk_getDocumentRequirement({ client: transport.client, path: { id } }),
      )) as any;
    },

    async updateDocumentRequirement(
      id: string,
      req: UpdateDocumentRequirementRequest,
    ): Promise<DocumentRequirementDto> {
      return (await transport.call(
        sdk_updateDocumentRequirement({
          client: transport.client,
          path: { id },
          body: req as any,
        }),
      )) as any;
    },

    async listDocumentRequirements(): Promise<DocumentRequirementDto[]> {
      return (
        ((await transport.call(
          sdk_listDocumentRequirements({ client: transport.client }),
        )) as any) ?? []
      );
    },

    async deleteDocumentRequirement(id: string): Promise<void> {
      await transport.call(
        sdk_deleteDocumentRequirement({
          client: transport.client,
          path: { id },
        }),
      );
    },

    async evaluateStudentDocumentRequirements(
      studentId: string,
      params?: {
        grade_level_id?: string;
        is_national?: boolean;
        is_special_needs?: boolean;
        is_transfer?: boolean;
      },
    ): Promise<StudentDocumentFulfillmentDto[]> {
      return (
        ((await transport.call(
          sdk_evaluateStudentRequirements({
            client: transport.client,
            path: { id: studentId },
            query: params as any,
          }),
        )) as any) ?? []
      );
    },

    // ── Folders & Curriculum Knowledge Base ─────────────────────
    async createFolder(req: CreateFolderRequest): Promise<FolderDto> {
      return (await transport.call(
        sdk_createFolder({ client: transport.client, body: req as any }),
      )) as any;
    },

    async listFolders(parentId?: string): Promise<FolderDto[]> {
      return (
        ((await transport.call(
          sdk_listFolders({
            client: transport.client,
            query: { parent_id: parentId } as any,
          }),
        )) as any) ?? []
      );
    },

    async getFolder(id: string): Promise<FolderDto> {
      return (await transport.call(
        sdk_getFolder({ client: transport.client, path: { id } }),
      )) as any;
    },

    async getFolderContents(id: string): Promise<FolderContentsDto> {
      return (await transport.call(
        sdk_getFolderContents({ client: transport.client, path: { id } }),
      )) as any;
    },

    async getOrCreateStudentFolder(
      studentId: string,
      studentName?: string,
    ): Promise<FolderDto> {
      return (await transport.call(
        sdk_getOrCreateStudentFolder({
          client: transport.client,
          path: { student_id: studentId },
          query: { student_name: studentName } as any,
        }),
      )) as any;
    },

    async listCurriculumFolders(): Promise<FolderDto[]> {
      return (
        ((await transport.call(
          sdk_listCurriculumFolders({ client: transport.client }),
        )) as any) ?? []
      );
    },

    async getOrCreateCurriculumFolder(
      req: CreateCurriculumFolderRequest,
    ): Promise<FolderDto> {
      return (await transport.call(
        sdk_getOrCreateCurriculumFolder({
          client: transport.client,
          body: req as any,
        }),
      )) as any;
    },

    async updateFolder(
      id: string,
      req: UpdateFolderRequest,
    ): Promise<FolderDto> {
      return (await transport.call(
        sdk_updateFolder({
          client: transport.client,
          path: { id },
          body: req as any,
        }),
      )) as any;
    },

    async deleteFolder(id: string): Promise<void> {
      await transport.call(
        sdk_deleteFolder({ client: transport.client, path: { id } }),
      );
    },
  };
  return api;
}
