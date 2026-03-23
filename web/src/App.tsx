import { Suspense, lazy } from "react";
import { BrowserRouter, Navigate, Route, Routes } from "react-router-dom";

const UploadPage = lazy(() => import("@/pages/upload-page"));
const AnalysisPage = lazy(() => import("@/pages/analysis-page"));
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
            <Route path="/" element={<Navigate to="/upload" replace />} />
            <Route path="/upload" element={<UploadPage />} />
            <Route path="/analysis" element={<AnalysisPage />} />
            <Route path="*" element={<NotFoundPage />} />
          </Routes>
        </Suspense>
      </BrowserRouter>
    </div>
  );
}

