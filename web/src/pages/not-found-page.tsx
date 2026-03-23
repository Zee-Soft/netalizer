import { Link } from "react-router-dom";
import { Button } from "@/components/ui/button";

export default function NotFoundPage() {
  return (
    <main className="flex h-full w-full items-center justify-center bg-background px-6">
      <div className="space-y-4 text-center">
        <p className="text-[11px] uppercase tracking-[0.24em] text-muted-foreground">
          404
        </p>
        <h1 className="text-2xl font-semibold tracking-tight">
          This route does not exist
        </h1>
        <p className="text-sm text-muted-foreground">
          Go back to capture upload and start a new analysis session.
        </p>
        <Link to="/upload">
          <Button>Back to upload</Button>
        </Link>
      </div>
    </main>
  );
}

