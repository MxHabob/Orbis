import { useMutation, useQuery } from "@tanstack/react-query";
import { useRouter } from "expo-router";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useAuth } from "@/lib/api";
import {
  checkInstitutionConnection,
  type DirectoryInstitution,
  parseLocalInstitutionQr,
  searchInstitutionDirectory,
} from "@/lib/api/institution-discovery";
import { useI18n } from "@/lib/i18n";

export interface UseInstitutionSelectOptions {
  qrValue: string | null;
}

function classifyConnectionError(
  caught: unknown,
  t: (key: never) => string,
): string {
  const msg = caught instanceof Error ? caught.message : String(caught ?? "");
  const isTlsUntrusted =
    msg.includes("SSLHandshakeException") ||
    msg.includes("CertPathValidatorException") ||
    msg.includes("Trust anchor");
  return isTlsUntrusted
    ? t("auth_institution_tls_error" as never)
    : t("auth_institution_connection_error" as never);
}

/**
 * Separates institution directory fetching, search filtering, QR parsing,
 * local health verification, and connection state from the UI screen.
 */
export function useInstitutionSelect({ qrValue }: UseInstitutionSelectOptions) {
  const router = useRouter();
  const { t } = useI18n();
  const {
    isInitializing,
    institutions: savedInstitutions,
    selectedInstitution,
    selectInstitution,
  } = useAuth();

  const [search, setSearch] = useState("");
  const [screenError, setScreenError] = useState<string | null>(null);
  const processedQrRef = useRef<string | null>(null);

  const directoryQuery = useQuery({
    queryKey: ["institution-directory"],
    queryFn: ({ signal }) => searchInstitutionDirectory(undefined, signal),
    staleTime: 5 * 60 * 1000,
    gcTime: 15 * 60 * 1000,
  });

  const visibleInstitutions = useMemo(() => {
    const byDeploymentId = new Map<string, DirectoryInstitution>();
    for (const institution of directoryQuery.data ?? []) {
      if (!institution.is_local) {
        byDeploymentId.set(institution.deployment_id, institution);
      }
    }
    for (const institution of savedInstitutions) {
      if (!institution.is_local) {
        byDeploymentId.set(institution.deployment_id, institution);
      }
    }

    const query = search.trim().toLocaleLowerCase();
    if (!query) {
      return [...byDeploymentId.values()];
    }

    return [...byDeploymentId.values()].filter((institution) =>
      [
        institution.name,
        institution.name_ar ?? "",
        institution.slug,
        institution.deployment_name,
      ].some((value) => value.toLocaleLowerCase().includes(query)),
    );
  }, [directoryQuery.data, savedInstitutions, search]);

  const connectMutation = useMutation({
    mutationFn: async (institution: DirectoryInstitution) => {
      await checkInstitutionConnection(institution);
      await selectInstitution(institution);
      return institution;
    },
    onMutate: () => {
      setScreenError(null);
    },
    onSuccess: () => {
      router.replace("/");
    },
    onError: (caught) => {
      console.error("[Institution Select] Connection failed.", caught);
      setScreenError(classifyConnectionError(caught, t as never));
    },
  });

  const connectInstitution = useCallback(
    (institution: DirectoryInstitution) => {
      if (connectMutation.isPending) return;
      connectMutation.mutate(institution);
    },
    [connectMutation],
  );

  useEffect(() => {
    if (!qrValue || isInitializing || processedQrRef.current === qrValue) {
      return;
    }

    processedQrRef.current = qrValue;
    router.setParams({ institutionQr: undefined });
    void Promise.resolve()
      .then(() => connectInstitution(parseLocalInstitutionQr(qrValue)))
      .catch((caught: unknown) => {
        console.error("[Institution Select] QR code is invalid.", caught);
        setScreenError(t("auth_institution_local_qr_error"));
      });
  }, [connectInstitution, isInitializing, qrValue, router, t]);

  const selectedLocalInstitution = selectedInstitution?.is_local
    ? selectedInstitution.local_source === "qr" ||
      selectedInstitution.local_source === "discovery"
      ? selectedInstitution
      : null
    : null;

  const selectedLocalNeedsReconnect =
    selectedInstitution?.is_local === true && !selectedLocalInstitution;

  const selectedLocalHealthQuery = useQuery({
    queryKey: [
      "institution-local-health",
      selectedLocalInstitution?.deployment_id,
    ],
    queryFn: async () => {
      if (!selectedLocalInstitution) {
        throw new Error("No local institution is selected.");
      }
      await checkInstitutionConnection(selectedLocalInstitution);
      return true;
    },
    enabled: !isInitializing && selectedLocalInstitution !== null,
    retry: false,
    staleTime: 0,
  });

  return {
    isInitializing,
    search,
    setSearch,
    screenError,
    selectedInstitution,
    selectedLocalInstitution,
    selectedLocalNeedsReconnect,
    selectedLocalHealthQuery,
    directoryQuery,
    visibleInstitutions,
    connectingId: connectMutation.isPending
      ? (connectMutation.variables?.deployment_id ?? null)
      : null,
    connectInstitution,
  };
}
