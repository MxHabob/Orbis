/**
 * @module @orbis/mobile-api/auth-context
 *
 * React Context and Hook for authentication, session lifecycle,
 * and user state management in the Orbis Mobile Application.
 */

import {
  effectiveContextSchema,
  mfaChallengeFieldsSchema,
} from "@orbis/schemas";
import type {
  EffectiveContextDto,
  SessionResponse,
  LoginResponse,
  MfaChallengeRequest,
  MfaVerifyEnrollmentRequest,
  SessionMetadataDto,
  UserDto,
} from "@orbis/sdk";
import { AppState, type AppStateStatus } from "react-native";
import type React from "react";
import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import {
  api,
  configureApiBaseUrl,
  refreshMobileAccessToken,
  suspendInstitutionRequests,
  validateInstitutionEndpoint,
} from "./client";
import {
  authStorage,
  deleteSecureItem,
  deleteInstitutionSession,
  getSecureItem,
  getInstitutionSession,
  STORAGE_KEYS,
  setSecureItem,
  setInstitutionSession,
} from "./storage";
import { OrbisError } from "./types";
import {
  notifySessionEnded,
  subscribeToSessionInvalidation,
  subscribeToTokensUpdated,
} from "./session-events";
import { onlineManager } from "@/lib/network/online-manager";
import {
  getSavedInstitutions,
  saveSelectedInstitution,
  type DirectoryInstitution,
} from "./institution-discovery";

export interface AuthState {
  user: UserDto | null;
  effectiveContext: EffectiveContextDto | null;
  token: string | null;
  sessionMeta: SessionMetadataDto | null;
  isInitializing: boolean;
  isLoading: boolean;
  error: string | null;
  isSetupComplete: boolean | null;
  isAuthenticated: boolean;
  orgId: string;
  userId: string;
  needsOnboarding: boolean;
  institutions: DirectoryInstitution[];
  selectedInstitution: DirectoryInstitution | null;
}

export interface AuthContextType extends AuthState {
  login: (email: string, password: string) => Promise<LoginResponse>;
  loginWithGoogle: (idToken: string) => Promise<LoginResponse>;
  pendingMfaToken: string | null;
  requiresMfaEnrollment: boolean;
  mfaChallenge: (req: MfaChallengeRequest) => Promise<LoginResponse>;
  mfaVerifyEnrollment: (req: MfaVerifyEnrollmentRequest) => Promise<string[]>;
  setSession: (session: {
    token: string;
    refresh_token?: string | null;
    user: UserDto;
    effective_context?: EffectiveContextDto | null;
    session?: SessionMetadataDto | null;
    mfa_enrollment_required?: boolean;
  }) => Promise<void>;
  logout: () => Promise<void>;
  restoreSession: () => Promise<void>;
  refreshSessionData: (signal?: AbortSignal) => Promise<void>;
  checkSetupStatus: () => Promise<boolean | null>;
  clearError: () => void;
  selectInstitution: (institution: DirectoryInstitution) => Promise<void>;
}

const AuthContext = createContext<AuthContextType | undefined>(undefined);

function hasData(value: unknown): value is { data: unknown } {
  return typeof value === "object" && value !== null && "data" in value;
}

function unwrapApiData<T>(response: unknown): T {
  const sdkData = hasData(response) ? response.data : response;
  const apiData = hasData(sdkData) ? sdkData.data : sdkData;
  return apiData as T;
}

function parseStoredJson(value?: string | null): unknown {
  if (!value) return null;
  try {
    return JSON.parse(value);
  } catch {
    return null;
  }
}

function isUserDto(value: unknown): value is UserDto {
  if (typeof value !== "object" || value === null) return false;

  const user = value as Record<string, unknown>;
  return (
    typeof user.id === "string" &&
    typeof user.org_id === "string" &&
    typeof user.person_id === "string" &&
    typeof user.full_name === "string" &&
    typeof user.status === "string" &&
    typeof user.created_at === "string" &&
    typeof user.updated_at === "string" &&
    typeof user.is_active === "boolean" &&
    typeof user.is_email_verified === "boolean" &&
    typeof user.is_mfa_enabled === "boolean" &&
    typeof user.is_phone_verified === "boolean"
  );
}

function isEffectiveContextDto(value: unknown): value is EffectiveContextDto {
  return effectiveContextSchema.safeParse(value).success;
}

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const [mfaEnrollmentRequired, setMfaEnrollmentRequired] = useState(false);
  const [pendingMfaToken, setPendingMfaToken] = useState<string | null>(null);
  const [user, setUser] = useState<UserDto | null>(null);
  const userRef = useRef(user);
  useEffect(() => {
    userRef.current = user;
  }, [user]);
  const [effectiveContext, setEffectiveContext] =
    useState<EffectiveContextDto | null>(null);
  const [token, setToken] = useState<string | null>(null);
  const [sessionMeta, setSessionMeta] = useState<SessionMetadataDto | null>(
    null,
  );
  const sessionMetaRef = useRef(sessionMeta);
  useEffect(() => {
    sessionMetaRef.current = sessionMeta;
  }, [sessionMeta]);
  const [isInitializing, setIsInitializing] = useState(true);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [isSetupComplete, setIsSetupComplete] = useState<boolean | null>(null);
  const [institutions, setInstitutions] = useState<DirectoryInstitution[]>([]);
  const [selectedInstitution, setSelectedInstitution] =
    useState<DirectoryInstitution | null>(null);
  const selectedInstitutionRef = useRef(selectedInstitution);
  const switchingInstitution = useRef(false);
  useEffect(() => {
    selectedInstitutionRef.current = selectedInstitution;
  }, [selectedInstitution]);

  const isAuthenticated = useMemo(() => !!token && !!user, [token, user]);
  const orgId = useMemo(() => user?.org_id ?? "", [user]);
  const userId = useMemo(() => user?.id ?? "", [user]);
  const needsOnboarding = useMemo(
    () => isAuthenticated && isSetupComplete === false,
    [isAuthenticated, isSetupComplete],
  );

  const clearError = useCallback(() => setError(null), []);

  const checkSetupStatus = useCallback(async (): Promise<boolean | null> => {
    try {
      const res = await api.getCurrentOrg({ throwOnError: true });
      const org = unwrapApiData<{ id?: string } | null>(res);
      const complete = !!org && !!org.id;
      setIsSetupComplete(complete);
      await setSecureItem(
        STORAGE_KEYS.SETUP_COMPLETE,
        complete ? "true" : "false",
      );
      return complete;
    } catch (error) {
      console.warn(
        "[Auth] Unable to determine organization setup status.",
        error,
      );
      return null;
    }
  }, []);

  const setSession = useCallback(
    async (res: {
      token: string;
      refresh_token?: string | null;
      user: UserDto;
      effective_context?: EffectiveContextDto | null;
      session?: SessionMetadataDto | null;
      mfa_enrollment_required?: boolean;
    }) => {
      if (
        res.effective_context &&
        !isEffectiveContextDto(res.effective_context)
      ) {
        throw new Error(
          "The login response included an invalid effective context.",
        );
      }

      if (
        user &&
        (user.id !== res.user.id || user.org_id !== res.user.org_id)
      ) {
        notifySessionEnded({ orgId: user.org_id, userId: user.id });
      }

      setMfaEnrollmentRequired(Boolean(res.mfa_enrollment_required));
      setToken(res.token);
      setUser(res.user);
      setEffectiveContext(res.effective_context ?? null);
      if (res.session !== undefined) {
        setSessionMeta(res.session ?? null);
      }
      setIsSetupComplete(null);
      setError(null);

      const writes: Promise<void>[] = [
        setSecureItem(STORAGE_KEYS.TOKEN, res.token),
        setSecureItem(STORAGE_KEYS.USER, JSON.stringify(res.user)),
      ];
      writes.push(
        res.refresh_token
          ? setSecureItem(STORAGE_KEYS.REFRESH_TOKEN, res.refresh_token)
          : deleteSecureItem(STORAGE_KEYS.REFRESH_TOKEN),
      );
      if (res.session) {
        writes.push(
          setSecureItem(STORAGE_KEYS.SESSION_META, JSON.stringify(res.session)),
        );
      }

      if (res.effective_context) {
        writes.push(
          setSecureItem(
            STORAGE_KEYS.EFFECTIVE_CONTEXT,
            JSON.stringify(res.effective_context),
          ),
        );
      } else {
        writes.push(deleteSecureItem(STORAGE_KEYS.EFFECTIVE_CONTEXT));
      }

      await Promise.all(writes);
      const setupComplete = await checkSetupStatus();
      if (selectedInstitution) {
        const currentRefresh =
          res.refresh_token ?? (await authStorage.getRefreshToken());
        await setInstitutionSession(selectedInstitution.deployment_id, {
          token: res.token,
          endpoint: selectedInstitution.endpoint_url,
          loginIdentifier: await authStorage.getLoginIdentifier(),
          refreshToken: currentRefresh,
          sessionMeta: res.session ? JSON.stringify(res.session) : null,
          mfaEnrollmentRequired: Boolean(res.mfa_enrollment_required),
          user: JSON.stringify(res.user),
          effectiveContext: res.effective_context
            ? JSON.stringify(res.effective_context)
            : null,
          setupComplete:
            setupComplete === null ? null : setupComplete ? "true" : "false",
        });
      }
    },
    [checkSetupStatus, selectedInstitution, user],
  );

  const login = useCallback(
    async (email: string, password: string): Promise<LoginResponse> => {
      if (!selectedInstitutionRef.current || switchingInstitution.current) {
        throw new Error("Choose an institution before signing in.");
      }
      setIsLoading(true);
      setError(null);
      setPendingMfaToken(null);
      try {
        const deviceId = await authStorage.getOrCreateDeviceId();
        await authStorage.setLoginIdentifier(email.trim());
        const res = await api.login({
          body: {
            email,
            password,
            stay_signed_in: true,
            client_platform: "mobile",
            device_id: deviceId,
          },
          throwOnError: true,
        });
        const data = unwrapApiData<LoginResponse>(res);
        if (data?.mfa_required) setPendingMfaToken(data.mfa_token ?? null);
        if (data?.token && data?.user) {
          await setSession({
            token: data.token,
            refresh_token: data.refresh_token,
            user: data.user,
            effective_context: data.effective_context,
            session: data.session,
            mfa_enrollment_required: data.mfa_enrollment_required,
          });
        }
        return data;
      } catch (err) {
        const orbisErr = OrbisError.fromUnknown(err);
        setError(orbisErr.message);
        throw orbisErr;
      } finally {
        setIsLoading(false);
      }
    },
    [setSession],
  );

  const loginWithGoogle = useCallback(
    async (idToken: string): Promise<LoginResponse> => {
      setIsLoading(true);
      setError(null);
      try {
        const deviceId = await authStorage.getOrCreateDeviceId();
        const res = await api.googleLogin({
          body: {
            id_token: idToken,
            client_platform: "mobile",
            device_id: deviceId,
          },
          throwOnError: true,
        });
        const data = unwrapApiData<LoginResponse>(res);
        if (data?.token && data?.user) {
          await setSession({
            token: data.token,
            refresh_token: data.refresh_token,
            user: data.user,
            effective_context: data.effective_context,
            session: data.session,
            mfa_enrollment_required: data.mfa_enrollment_required,
          });
        }
        return data;
      } catch (err) {
        const orbisErr = OrbisError.fromUnknown(err);
        setError(orbisErr.message);
        throw orbisErr;
      } finally {
        setIsLoading(false);
      }
    },
    [setSession],
  );

  const mfaChallenge = useCallback(
    async (req: MfaChallengeRequest): Promise<LoginResponse> => {
      setIsLoading(true);
      setError(null);
      try {
        const deviceId = await authStorage.getOrCreateDeviceId();
        const res = await api.mfaChallenge({
          body: {
            ...req,
            ...mfaChallengeFieldsSchema.parse(req),
            client_platform: "mobile",
            device_id: req.device_id ?? deviceId,
          },
          throwOnError: true,
        });
        const data = unwrapApiData<LoginResponse>(res);
        if (data?.token && data?.user) {
          setPendingMfaToken(null);
          await setSession({
            token: data.token,
            refresh_token: data.refresh_token,
            user: data.user,
            effective_context: data.effective_context,
            session: data.session,
            mfa_enrollment_required: data.mfa_enrollment_required,
          });
        }
        return data;
      } catch (err) {
        const orbisErr = OrbisError.fromUnknown(err);
        setError(orbisErr.message);
        throw orbisErr;
      } finally {
        setIsLoading(false);
      }
    },
    [setSession],
  );

  const mfaVerifyEnrollment = useCallback(
    async (req: MfaVerifyEnrollmentRequest): Promise<string[]> => {
      const res = await api.mfaVerifyEnrollment({
        body: req,
        throwOnError: true,
      });
      return unwrapApiData<string[]>(res);
    },
    [],
  );

  const logoutPending = useRef(false);
  const logout = useCallback(async () => {
    if (logoutPending.current) return;
    logoutPending.current = true;
    const institution = selectedInstitutionRef.current;
    const currentUser = userRef.current;
    try {
      if (await authStorage.getAccessToken()) {
        await api.logoutSession({ body: { all_sessions: false } });
      }
    } catch {
      // Local credentials must still be cleared when the institution is offline.
    } finally {
      try {
        await suspendInstitutionRequests();
        setPendingMfaToken(null);
        setMfaEnrollmentRequired(false);
        if (currentUser)
          notifySessionEnded({
            orgId: currentUser.org_id,
            userId: currentUser.id,
          });
        userRef.current = null;
        setUser(null);
        setEffectiveContext(null);
        setToken(null);
        setSessionMeta(null);
        setIsSetupComplete(null);
        await Promise.all([
          authStorage.clear(),
          deleteSecureItem(STORAGE_KEYS.SETUP_COMPLETE),
          ...(institution
            ? [deleteInstitutionSession(institution.deployment_id)]
            : []),
        ]);
      } finally {
        if (institution)
          configureApiBaseUrl(
            institution.endpoint_url,
            institution.deployment_id,
          );
        logoutPending.current = false;
      }
    }
  }, []);

  const activateInstitution = useCallback(
    async (institution: DirectoryInstitution | null, allowRestore = true) => {
      const endpoint = institution
        ? validateInstitutionEndpoint(institution.endpoint_url)
        : null;
      const snapshot =
        institution && allowRestore
          ? await getInstitutionSession(institution.deployment_id)
          : null;
      const matchesEndpoint =
        snapshot &&
        (!snapshot.endpoint || snapshot.endpoint === institution?.endpoint_url);
      const cachedUser = parseStoredJson(
        matchesEndpoint ? snapshot.user : null,
      );
      const context = parseStoredJson(
        matchesEndpoint ? snapshot.effectiveContext : null,
      );
      const cachedUserMatches =
        isUserDto(cachedUser) &&
        cachedUser.org_id === institution?.organization_id;
      const session = cachedUserMatches ? snapshot : null;
      const restoredUser = cachedUserMatches ? cachedUser : null;

      await Promise.all([
        session?.loginIdentifier
          ? authStorage.setLoginIdentifier(session.loginIdentifier)
          : deleteSecureItem(STORAGE_KEYS.LOGIN_IDENTIFIER),
        session
          ? setSecureItem(STORAGE_KEYS.TOKEN, session.token)
          : deleteSecureItem(STORAGE_KEYS.TOKEN),
        session?.refreshToken
          ? setSecureItem(STORAGE_KEYS.REFRESH_TOKEN, session.refreshToken)
          : deleteSecureItem(STORAGE_KEYS.REFRESH_TOKEN),
        session?.sessionMeta
          ? setSecureItem(STORAGE_KEYS.SESSION_META, session.sessionMeta)
          : deleteSecureItem(STORAGE_KEYS.SESSION_META),
        session
          ? setSecureItem(STORAGE_KEYS.USER, session.user)
          : deleteSecureItem(STORAGE_KEYS.USER),
        session?.effectiveContext
          ? setSecureItem(
              STORAGE_KEYS.EFFECTIVE_CONTEXT,
              session.effectiveContext,
            )
          : deleteSecureItem(STORAGE_KEYS.EFFECTIVE_CONTEXT),
        session?.setupComplete
          ? setSecureItem(STORAGE_KEYS.SETUP_COMPLETE, session.setupComplete)
          : deleteSecureItem(STORAGE_KEYS.SETUP_COMPLETE),
      ]);
      selectedInstitutionRef.current = institution;
      userRef.current = restoredUser;
      if (endpoint) configureApiBaseUrl(endpoint, institution?.deployment_id);
      setSelectedInstitution(institution);
      setPendingMfaToken(null);
      setMfaEnrollmentRequired(Boolean(session?.mfaEnrollmentRequired));
      setUser(restoredUser);
      setToken(session?.token ?? null);
      setEffectiveContext(
        session && isEffectiveContextDto(context) ? context : null,
      );
      setSessionMeta(
        parseStoredJson(session?.sessionMeta) as SessionMetadataDto | null,
      );
      setIsSetupComplete(
        session?.setupComplete == null
          ? null
          : session.setupComplete === "true",
      );
      setError(null);
    },
    [],
  );

  const restoreSession = useCallback(async () => {
    if (switchingInstitution.current) return;
    switchingInstitution.current = true;
    setIsInitializing(true);
    try {
      await suspendInstitutionRequests();
      const [savedInstitutions, selectedId] = await Promise.all([
        getSavedInstitutions(),
        getSecureItem(STORAGE_KEYS.ACTIVE_INSTITUTION_ID),
      ]);
      setInstitutions(savedInstitutions);
      await activateInstitution(
        savedInstitutions.find(
          ({ deployment_id }) => deployment_id === selectedId,
        ) ?? null,
      );
    } catch (error) {
      console.error("[Auth] Could not restore the institution session.", error);
    } finally {
      switchingInstitution.current = false;
      setIsInitializing(false);
    }
  }, [activateInstitution]);

  const selectInstitution = useCallback(
    async (institution: DirectoryInstitution) => {
      if (switchingInstitution.current || logoutPending.current) return;
      validateInstitutionEndpoint(institution.endpoint_url);
      const previous = selectedInstitutionRef.current;
      switchingInstitution.current = true;
      setIsInitializing(true);
      try {
        await suspendInstitutionRequests();
        const known = (await getSavedInstitutions()).find(
          ({ deployment_id }) => deployment_id === institution.deployment_id,
        );
        const sameConnection =
          known?.endpoint_url === institution.endpoint_url &&
          known.organization_id === institution.organization_id;
        if (!sameConnection)
          await deleteInstitutionSession(institution.deployment_id);
        await activateInstitution(institution, sameConnection);
        setInstitutions(await saveSelectedInstitution(institution));
      } catch (error) {
        await suspendInstitutionRequests();
        await activateInstitution(previous);
        throw error;
      } finally {
        switchingInstitution.current = false;
        setIsInitializing(false);
      }
    },
    [activateInstitution],
  );

  const refreshSessionData = useCallback(
    async (signal?: AbortSignal) => {
      const currentUser = userRef.current;
      const deployment = selectedInstitutionRef.current?.deployment_id;
      if (!currentUser || !token) return;
      const response = await api.getSession({
        throwOnError: true,
        signal,
        headers: { "X-Orbis-Passive": "1" },
      });
      const session = unwrapApiData<SessionResponse>(response);
      if (
        signal?.aborted ||
        userRef.current?.id !== currentUser.id ||
        userRef.current.org_id !== currentUser.org_id ||
        selectedInstitutionRef.current?.deployment_id !== deployment
      )
        return;
      if (
        !isUserDto(session?.user) ||
        session.user.id !== currentUser.id ||
        session.org_id !== currentUser.org_id ||
        !isEffectiveContextDto(session.effective_context)
      ) {
        throw new Error(
          "The session response did not match the active account.",
        );
      }

      const userJson = JSON.stringify(session.user);
      const contextJson = JSON.stringify(session.effective_context);
      const enrollmentRequired =
        session.mfa_enrollment_required ??
        (mfaEnrollmentRequired && !session.user.is_mfa_enabled);
      if (
        userJson === JSON.stringify(currentUser) &&
        contextJson === JSON.stringify(effectiveContext) &&
        enrollmentRequired === mfaEnrollmentRequired
      )
        return;

      setMfaEnrollmentRequired(enrollmentRequired);

      setUser(session.user);
      setEffectiveContext(session.effective_context);
      const writes = [
        setSecureItem(STORAGE_KEYS.USER, userJson),
        setSecureItem(STORAGE_KEYS.EFFECTIVE_CONTEXT, contextJson),
      ];
      if (deployment) {
        writes.push(
          setInstitutionSession(deployment, {
            token: (await authStorage.getAccessToken()) ?? token,
            endpoint: selectedInstitutionRef.current?.endpoint_url,
            loginIdentifier: await authStorage.getLoginIdentifier(),
            user: userJson,
            effectiveContext: contextJson,
            refreshToken: await authStorage.getRefreshToken(),
            sessionMeta: session.session
              ? JSON.stringify(session.session)
              : null,
            mfaEnrollmentRequired: enrollmentRequired,
            setupComplete:
              isSetupComplete === null ? null : String(isSetupComplete),
          }),
        );
      }
      await Promise.all(writes);
    },
    [effectiveContext, isSetupComplete, mfaEnrollmentRequired, token],
  );

  useEffect(() => {
    return subscribeToSessionInvalidation(() => {
      void logout().catch((error: unknown) => {
        console.error("[Auth] Failed to clear an invalidated session.", error);
      });
    });
  }, [logout]);

  useEffect(() => {
    return subscribeToTokensUpdated(({ token: nextToken, session }) => {
      setToken(nextToken);
      if (session) {
        setSessionMeta(session);
        void setSecureItem(STORAGE_KEYS.SESSION_META, JSON.stringify(session));
      }
    });
  }, []);

  useEffect(() => {
    const sub = AppState.addEventListener(
      "change",
      (nextState: AppStateStatus) => {
        if (nextState !== "active" || !token || !onlineManager.isOnline())
          return;
        const meta = sessionMetaRef.current;
        if (!meta?.expires_at) return;
        const msUntilExpiry = Date.parse(meta.expires_at) - Date.now();
        if (msUntilExpiry <= 180_000) {
          void refreshMobileAccessToken();
        }
      },
    );
    return () => sub.remove();
  }, [token]);

  useEffect(() => {
    void Promise.resolve().then(restoreSession);
  }, [restoreSession]);

  const value = useMemo<AuthContextType>(
    () => ({
      user,
      effectiveContext,
      token,
      sessionMeta,
      isInitializing,
      isLoading,
      error,
      isSetupComplete,
      isAuthenticated,
      orgId,
      userId,
      needsOnboarding,
      institutions,
      selectedInstitution,
      login,
      loginWithGoogle,
      pendingMfaToken,
      requiresMfaEnrollment: mfaEnrollmentRequired && !user?.is_mfa_enabled,
      mfaChallenge,
      mfaVerifyEnrollment,
      setSession,
      logout,
      restoreSession,
      refreshSessionData,
      checkSetupStatus,
      clearError,
      selectInstitution,
    }),
    [
      user,
      effectiveContext,
      token,
      sessionMeta,
      isInitializing,
      isLoading,
      error,
      isSetupComplete,
      isAuthenticated,
      orgId,
      userId,
      needsOnboarding,
      institutions,
      selectedInstitution,
      login,
      loginWithGoogle,
      pendingMfaToken,
      mfaEnrollmentRequired,
      mfaChallenge,
      mfaVerifyEnrollment,
      setSession,
      logout,
      restoreSession,
      refreshSessionData,
      checkSetupStatus,
      clearError,
      selectInstitution,
    ],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextType {
  const context = useContext(AuthContext);
  if (!context) {
    throw new Error("useAuth must be used within an AuthProvider");
  }
  return context;
}
