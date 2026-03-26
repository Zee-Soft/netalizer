import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";

const MessagesPage = lazy(() => import("@/features/analysis/pages/messages-page"));
const MessagesDataSelectPage = lazy(() => import("@/features/analysis/pages/messages-data-select-page"));
const SignalsPage = lazy(() => import("@/features/analysis/pages/signals-page"));
const SignalsDataSelectPage = lazy(() => import("@/features/analysis/pages/signals-data-select-page"));
const DatabasesPage = lazy(() => import("@/pages/databases-page"));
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
            <Route path="/" element={<Navigate to="/messages" replace />} />
            <Route path="/upload" element={<Navigate to="/messages/data-select" replace />} />
            <Route path="/analysis" element={<Navigate to="/messages" replace />} />
            <Route path="/messages" element={<MessagesPage />} />
            <Route path="/messages/data-select" element={<MessagesDataSelectPage />} />
            <Route path="/signals" element={<SignalsPage />} />
            <Route path="/signals/data-select" element={<SignalsDataSelectPage />} />
            <Route path="/databases" element={<DatabasesPage />} />
            <Route path="*" element={<NotFoundPage />} />
          </Routes>
        </Suspense>
      </BrowserRouter>
    </div>
  );
}

