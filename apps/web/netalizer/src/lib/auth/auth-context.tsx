import {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import type Keycloak from "keycloak-js";

import { saveAuthToken } from "@/features/analysis/lib/parser-client";
import { getKeycloak } from "./keycloak";

export type AuthUser = {
  id: string;
  email?: string;
  name?: string;
  preferredUsername?: string;
  roles: string[];
};

export type AuthStatus = "idle" | "loading" | "authenticated" | "unauthenticated";

type AuthContextValue = {
  status: AuthStatus;
  user: AuthUser | null;
  token: string | null;
  login: (redirectUri?: string) => Promise<void>;
  logout: (redirectUri?: string) => Promise<void>;
  keycloak: Keycloak;
};

const AuthContext = createContext<AuthContextValue | null>(null);

const TOKEN_STORAGE_KEY = "netalizer:auth:tokens:v1";

type StoredTokens = {
  token?: string;
  refreshToken?: string;
  idToken?: string;
};

function readStoredTokens(): StoredTokens | null {
  try {
    const raw = window.localStorage.getItem(TOKEN_STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as StoredTokens;
    if (!parsed.refreshToken) return null;
    return parsed;
  } catch {
    return null;
  }
}

function writeStoredTokens(keycloak: Keycloak): void {
  try {
    window.localStorage.setItem(
      TOKEN_STORAGE_KEY,
      JSON.stringify({
        token: keycloak.token,
        refreshToken: keycloak.refreshToken,
        idToken: keycloak.idToken,
      }),
    );
  } catch {
    /* ignore quota errors */
  }
}

function clearStoredTokens(): void {
  try {
    window.localStorage.removeItem(TOKEN_STORAGE_KEY);
  } catch {
    /* ignore */
  }
}

type IdTokenClaims = {
  sub?: string;
  email?: string;
  name?: string;
  preferred_username?: string;
  realm_access?: { roles?: string[] };
  resource_access?: Record<string, { roles?: string[] }>;
};

function buildUser(keycloak: Keycloak): AuthUser | null {
  const claims = keycloak.tokenParsed as IdTokenClaims | undefined;
  if (!claims?.sub) return null;
  const realmRoles = claims.realm_access?.roles ?? [];
  const clientRoles = Object.values(claims.resource_access ?? {})
    .flatMap((entry) => entry.roles ?? []);
  return {
    id: claims.sub,
    email: claims.email,
    name: claims.name,
    preferredUsername: claims.preferred_username,
    roles: Array.from(new Set([...realmRoles, ...clientRoles])),
  };
}

export function AuthProvider({ children }: Readonly<{ children: ReactNode }>) {
  const keycloak = useMemo(() => getKeycloak(), []);
  const initStarted = useRef(false);
  const [status, setStatus] = useState<AuthStatus>("idle");
  const [user, setUser] = useState<AuthUser | null>(null);
  const [token, setToken] = useState<string | null>(null);

  useEffect(() => {
    // React strict-mode mounts effects twice in dev — keycloak-js explodes if
    // `init()` is invoked more than once on the same instance. Guard with a
    // ref. NOTE: we deliberately do NOT use a `cancelled` flag tied to the
    // effect cleanup, because strict-mode's first-mount cleanup would flip
    // it to true and the second mount (which short-circuits on the ref) would
    // never reset it — leaving the UI stuck on "loading" forever.
    if (initStarted.current) return;
    initStarted.current = true;

    setStatus("loading");

    // Hard timeout: if `init()` never settles (Keycloak unreachable, etc.)
    // fall back to "unauthenticated" so the UI doesn't sit on the splash
    // forever.
    const timeoutId = window.setTimeout(() => {
      console.warn("[auth] keycloak init timed out after 8s; treating as unauthenticated");
      setStatus((prev) => (prev === "loading" ? "unauthenticated" : prev));
      saveAuthToken(null);
    }, 8000);

    keycloak
      .init({
        // Skip the implicit silent-check-sso iframe — it requires third-party
        // cookies and a separately-hosted asset that often gets blocked. We
        // simply ask Keycloak whether there's an existing session via a
        // top-level redirect when the user clicks "Sign in".
        pkceMethod: "S256",
        checkLoginIframe: false,
        // Re-hydrate any tokens we cached on the previous page load. Keycloak
        // will validate / refresh them on `init()` so we don't have to do a
        // full redirect dance on every reload.
        ...readStoredTokens(),
      })
      .then((authenticated) => {
        window.clearTimeout(timeoutId);
        if (authenticated) {
          setUser(buildUser(keycloak));
          setToken(keycloak.token ?? null);
          saveAuthToken(keycloak.token ?? null);
          writeStoredTokens(keycloak);
          setStatus("authenticated");
        } else {
          clearStoredTokens();
          setStatus("unauthenticated");
          saveAuthToken(null);
        }
      })
      .catch((error: unknown) => {
        window.clearTimeout(timeoutId);
        console.error("[auth] keycloak init failed", error);
        clearStoredTokens();
        setStatus("unauthenticated");
        saveAuthToken(null);
      });

    keycloak.onAuthSuccess = () => {
      setUser(buildUser(keycloak));
      setToken(keycloak.token ?? null);
      saveAuthToken(keycloak.token ?? null);
      writeStoredTokens(keycloak);
      setStatus("authenticated");
    };

    keycloak.onAuthRefreshSuccess = () => {
      setToken(keycloak.token ?? null);
      saveAuthToken(keycloak.token ?? null);
      writeStoredTokens(keycloak);
    };

    keycloak.onAuthLogout = () => {
      setUser(null);
      setToken(null);
      saveAuthToken(null);
      clearStoredTokens();
      setStatus("unauthenticated");
    };

    keycloak.onTokenExpired = () => {
      keycloak
        .updateToken(30)
        .then(() => {
          setToken(keycloak.token ?? null);
          saveAuthToken(keycloak.token ?? null);
          writeStoredTokens(keycloak);
        })
        .catch((error: unknown) => {
          console.warn("[auth] token refresh failed, signing out", error);
          clearStoredTokens();
          void keycloak.logout();
        });
    };
  }, [keycloak]);

  const login = useCallback(
    async (redirectUri?: string) => {
      await keycloak.login({
        redirectUri: redirectUri ?? window.location.href,
      });
    },
    [keycloak],
  );

  const logout = useCallback(
    async (redirectUri?: string) => {
      await keycloak.logout({
        redirectUri: redirectUri ?? `${window.location.origin}/`,
      });
    },
    [keycloak],
  );

  const value = useMemo<AuthContextValue>(
    () => ({ status, user, token, login, logout, keycloak }),
    [status, user, token, login, logout, keycloak],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) {
    throw new Error("useAuth must be used inside <AuthProvider>");
  }
  return ctx;
}
