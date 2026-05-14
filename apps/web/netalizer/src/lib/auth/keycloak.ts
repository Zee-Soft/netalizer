import Keycloak from "keycloak-js";

/**
 * Keycloak SPA client. Mirrors the dealership-cms server-side wiring but
 * adapted for a Vite-driven single-page app: PKCE auth-code flow against the
 * `netalizer` realm with the public `netalizer-web` client.
 *
 * Configuration is sourced from Vite env vars at build time:
 *   VITE_KEYCLOAK_URL      e.g. http://localhost:8080
 *   VITE_KEYCLOAK_REALM    e.g. netalizer
 *   VITE_KEYCLOAK_CLIENT   e.g. netalizer-web
 */

type RealmConfig = {
	url: string;
	realm: string;
	clientId: string;
};

// Defaults match the existing Keycloak realm in `.env`
// (AUTH_KEYCLOAK_ISSUER=https://euc1.auth.ac/auth/realms/znackasha) but use a
// dedicated *public* SPA client (`netalizer-web`) with PKCE — no secret needed.
const DEFAULT_CONFIG: RealmConfig = {
	url: "https://euc1.auth.ac/auth",
	realm: "znackasha",
	clientId: "netalizer-web",
};

function readEnv(): RealmConfig {
	const env = import.meta.env;
	return {
		url: (env.VITE_KEYCLOAK_URL as string | undefined) ?? DEFAULT_CONFIG.url,
		realm:
			(env.VITE_KEYCLOAK_REALM as string | undefined) ?? DEFAULT_CONFIG.realm,
		clientId:
			(env.VITE_KEYCLOAK_CLIENT as string | undefined) ??
			DEFAULT_CONFIG.clientId,
	};
}

let instance: Keycloak | null = null;

export function getKeycloak(): Keycloak {
	if (!instance) {
		instance = new Keycloak(readEnv());
	}
	return instance;
}

export function getKeycloakIssuer(): string {
	const cfg = readEnv();
	return `${cfg.url.replace(/\/$/, "")}/realms/${cfg.realm}`;
}
