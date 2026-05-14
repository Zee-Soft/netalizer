import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";
import { RequireAuth } from "@/features/auth/components/require-auth";

const MessagesPage = lazy(() => import("@/features/analysis/pages/messages-page"));
const SignalsPage = lazy(() => import("@/features/analysis/pages/signals-page"));
const PlatformsLayout = lazy(() => import("@/pages/platforms-layout"));
const PlatformsPage = lazy(() => import("@/pages/platforms-page"));
const ProtocolEditorPage = lazy(() => import("@/pages/protocol-editor-page"));
const SettingsPage = lazy(() => import("@/pages/settings-page"));
const SettingsUsersPage = lazy(() => import("@/pages/settings-users-page"));
const SettingsTeamsPage = lazy(() => import("@/pages/settings-teams-page"));
const SettingsTeamDetailPage = lazy(() => import("@/pages/settings-team-detail-page"));
const SettingsAccessPage = lazy(() => import("@/pages/settings-access-page"));
const FleetsPage = lazy(() => import("@/pages/fleets-page"));
const DevicesPage = lazy(() => import("@/pages/devices-page"));
const MessagesDataSelectPage = lazy(
  () => import("@/features/analysis/pages/messages-data-select-page"),
);
const SignalsDataSelectPage = lazy(
  () => import("@/features/analysis/pages/signals-data-select-page"),
);
const NotFoundPage = lazy(() => import("@/pages/not-found-page"));

function AppFallback() {
  return (
    <div className="flex h-screen w-screen items-center justify-center bg-background text-xs text-muted-foreground">
      Loading...
    </div>
  );
}

export default function App() {
  return (
    <div className="dark h-screen w-screen overflow-hidden bg-background text-foreground text-[12px] leading-[1.45] antialiased">
      <BrowserRouter>
        <RequireAuth>
          <Suspense fallback={<AppFallback />}>
            <Routes>
              <Route path="/" element={<Navigate to="/fleets" replace />} />
              <Route path="/fleets" element={<FleetsPage />} />
              <Route path="/devices" element={<DevicesPage />} />
              <Route path="/captures" element={<Navigate to="/fleets" replace />} />
              <Route path="/platforms" element={<PlatformsLayout />}>
                <Route index element={<PlatformsPage />} />
                <Route path="editor" element={<ProtocolEditorPage />} />
              </Route>
              <Route path="/settings" element={<SettingsPage />} />
              <Route path="/settings/users" element={<SettingsUsersPage />} />
              <Route path="/settings/teams" element={<SettingsTeamsPage />} />
              <Route path="/settings/teams/:teamId" element={<SettingsTeamDetailPage />} />
              <Route path="/settings/access" element={<SettingsAccessPage />} />
              <Route path="/messages" element={<MessagesPage />} />
              <Route path="/messages/data-select" element={<MessagesDataSelectPage />} />
              <Route path="/signals" element={<SignalsPage />} />
              <Route path="/signals/data-select" element={<SignalsDataSelectPage />} />
              <Route path="*" element={<NotFoundPage />} />
            </Routes>
          </Suspense>
        </RequireAuth>
      </BrowserRouter>
    </div>
  );
}

