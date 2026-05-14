import { LogIn, LogOut, Settings, Shield, User, Users, UsersRound } from "lucide-react";
import { useNavigate } from "react-router-dom";

import { Avatar, AvatarFallback, AvatarImage } from "@/components/ui/avatar";
import { Button } from "@/components/ui/button";
import {
  DropdownMenu,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuPopup,
  DropdownMenuSeparator,
  DropdownMenuTrigger,
} from "@/components/ui/dropdown-menu";
import { useAuth, type AuthUser } from "@/lib/auth/auth-context";
import { cn } from "@/lib/utils";

function getInitials(user: AuthUser): string {
  const source = user.name ?? user.preferredUsername ?? user.email ?? "";
  const cleaned = source.trim();
  if (!cleaned) return "U";
  const parts = cleaned.split(/[\s._-]+/).filter(Boolean);
  if (parts.length >= 2) {
    return `${parts[0]![0] ?? ""}${parts[1]![0] ?? ""}`;
  }
  return cleaned.slice(0, 2);
}

function getDisplayName(user: AuthUser): string {
  return user.name ?? user.preferredUsername ?? user.email ?? "Account";
}

export function UserMenu({ className }: Readonly<{ className?: string }>) {
  const { status, user, login, logout } = useAuth();
  const navigate = useNavigate();

  if (status === "loading" || status === "idle") {
    return (
      <div
        className={cn(
          "size-7 shrink-0 animate-pulse rounded-full border border-border/80 bg-muted",
          className,
        )}
        aria-label="Loading session"
      />
    );
  }

  if (status === "unauthenticated" || !user) {
    return (
      <Button
        variant="outline"
        size="sm"
        className={cn("h-7 gap-1 px-2.5 text-[11px]", className)}
        onClick={() => void login()}
      >
        <LogIn className="h-3 w-3" />
        Sign in
      </Button>
    );
  }

  const display = getDisplayName(user);
  const initials = getInitials(user);

  return (
    <DropdownMenu>
      <DropdownMenuTrigger
        render={
          <button
            type="button"
            aria-label={`Account menu for ${display}`}
            className={cn(
              "rounded-full outline-none transition-shadow focus-visible:ring-3 focus-visible:ring-ring/50",
              className,
            )}
          >
            <Avatar className="size-7">
              <AvatarImage alt={display} />
              <AvatarFallback>{initials}</AvatarFallback>
            </Avatar>
          </button>
        }
      />
      <DropdownMenuPopup className="min-w-[14rem]">
        <DropdownMenuLabel>Signed in</DropdownMenuLabel>
        <div className="px-2 pb-1.5 text-[12px] leading-tight">
          <div className="truncate font-medium text-foreground">{display}</div>
          {user.email && user.email !== display ? (
            <div className="truncate text-muted-foreground">{user.email}</div>
          ) : null}
        </div>

        <DropdownMenuSeparator />
        <DropdownMenuItem disabled>
          <User className="text-muted-foreground" />
          Profile
        </DropdownMenuItem>

        <DropdownMenuSeparator />
        <DropdownMenuLabel>Settings</DropdownMenuLabel>
        <DropdownMenuItem onClick={() => navigate("/settings")}>
          <Settings className="text-muted-foreground" />
          General
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => navigate("/settings/users")}>
          <Users className="text-muted-foreground" />
          Users
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => navigate("/settings/teams")}>
          <UsersRound className="text-muted-foreground" />
          Teams
        </DropdownMenuItem>
        <DropdownMenuItem onClick={() => navigate("/settings/access")}>
          <Shield className="text-muted-foreground" />
          Access
        </DropdownMenuItem>

        <DropdownMenuSeparator />
        <DropdownMenuItem onClick={() => void logout()}>
          <LogOut className="text-muted-foreground" />
          Sign out
        </DropdownMenuItem>
      </DropdownMenuPopup>
    </DropdownMenu>
  );
}
