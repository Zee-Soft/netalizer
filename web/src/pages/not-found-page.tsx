import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";

export default function NotFoundPage() {
  return (
    <main className="flex h-full w-full items-center justify-center bg-background px-6">
      <div className="space-y-3 text-center">
        <p className="text-[10px] uppercase tracking-[0.24em] text-muted-foreground">
          404
        </p>
        <h1 className="text-lg font-semibold tracking-tight">Page not found</h1>
        <Link to="/upload">
          <Button size="sm" className="mt-1">
            Upload
          </Button>
        </Link>
      </div>
    </main>
  );
}

