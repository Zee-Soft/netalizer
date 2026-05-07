import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";

const MessagesPage = lazy(() => import("@/features/analysis/pages/messages-page"));
const SignalsPage = lazy(() => import("@/features/analysis/pages/signals-page"));
const ProtocolsPage = lazy(() => import("@/pages/protocols-page"));
const ProtocolEditorPage = lazy(() => import("@/pages/protocol-editor-page"));
const SettingsPage = lazy(() => import("@/pages/settings-page"));
const SettingsUsersPage = lazy(() => import("@/pages/settings-users-page"));
const SettingsTeamsPage = lazy(() => import("@/pages/settings-teams-page"));
const SettingsTeamDetailPage = lazy(() => import("@/pages/settings-team-detail-page"));
const VehiclesPage = lazy(() => import("@/pages/databases-page"));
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
        <Suspense fallback={<AppFallback />}>
          <Routes>
            <Route path="/" element={<Navigate to="/vehicles" replace />} />
            <Route path="/upload" element={<Navigate to="/vehicles" replace />} />
            <Route path="/analysis" element={<Navigate to="/vehicles" replace />} />
            <Route path="/fleets" element={<Navigate to="/vehicles" replace />} />
            <Route path="/protocols" element={<ProtocolsPage />} />
            <Route path="/protocols/editor" element={<ProtocolEditorPage />} />
            <Route path="/settings" element={<SettingsPage />} />
            <Route path="/settings/users" element={<SettingsUsersPage />} />
            <Route path="/settings/teams" element={<SettingsTeamsPage />} />
            <Route path="/settings/teams/:teamId" element={<SettingsTeamDetailPage />} />
            <Route path="/messages" element={<MessagesPage />} />
            <Route path="/messages/data-select" element={<Navigate to="/vehicles" replace />} />
            <Route path="/signals" element={<SignalsPage />} />
            <Route path="/signals/data-select" element={<Navigate to="/vehicles" replace />} />
            <Route path="/vehicles" element={<VehiclesPage />} />
            <Route path="/databases" element={<Navigate to="/vehicles" replace />} />
            <Route path="*" element={<NotFoundPage />} />
          </Routes>
        </Suspense>
      </BrowserRouter>
    </div>
  );
}

