import { useEffect, useState, type ReactNode } from "react";
import { LogIn } from "lucide-react";

import { Button } from "@/components/ui/button";
import { useAuth } from "@/lib/auth/auth-context";

/**
 * Gates the application on a successful Keycloak session. While the SDK
 * initializes we show a neutral splash; if the user is unauthenticated we
 * automatically redirect them through Keycloak's hosted login page.
 */
export function RequireAuth({ children }: Readonly<{ children: ReactNode }>) {
  const { status, login } = useAuth();
  const [showManualSignIn, setShowManualSignIn] = useState(false);

  useEffect(() => {
    if (status === "unauthenticated") {
      // Kick off the redirect-based login. Keycloak will return us back to
      // the current URL on success.
      void login();
    }
  }, [status, login]);

  // If we're stuck loading for more than 3s, expose a manual escape hatch so
  // the user is never trapped on "Checking your session…".
  useEffect(() => {
    if (status === "authenticated") {
      setShowManualSignIn(false);
      return;
    }
    const id = window.setTimeout(() => setShowManualSignIn(true), 3000);
    return () => window.clearTimeout(id);
  }, [status]);

  if (status === "authenticated") {
    return <>{children}</>;
  }

  // While unauthenticated we are already kicking off a redirect to Keycloak
  // — keep the same neutral splash so the page doesn't visually jump from a
  // spinner to a "Sign in required" card and then to the IdP.
  return (
    <div className="flex h-screen w-screen items-center justify-center bg-background px-6 text-foreground">
      <div className="flex max-w-sm flex-col items-center gap-3 text-center">
        <div className="size-8 animate-spin rounded-full border-2 border-border border-t-primary" />
        <div className="text-[12px] text-muted-foreground">
          Checking your session…
        </div>
        {showManualSignIn ? (
          <>
            <div className="text-[11px] text-muted-foreground">
              Taking longer than expected. You can sign in directly:
            </div>
            <Button
              size="sm"
              variant="outline"
              className="gap-1"
              onClick={() => void login()}
            >
              <LogIn className="h-3 w-3" />
              Sign in
            </Button>
          </>
        ) : null}
      </div>
    </div>
  );
}
