import { Shield, ShieldCheck, Users } from "lucide-react";
import { NavLink } from "react-router-dom";
import { SettingsLayout } from "@/features/analysis/components/settings-layout";
import { cn } from "@/lib/utils";

const settingsLinks = [
  {
    to: "/settings/users",
    title: "Users",
    description: "Directory of known users collected from team membership and direct access grants.",
    icon: Users,
  },
  {
    to: "/settings/teams",
    title: "Teams",
    description: "Create teams, manage members, and use them across fleets and vehicles.",
    icon: Shield,
  },
  {
    to: "/settings/access",
    title: "Access",
    description: "Grant user and team permissions on fleets and vehicles.",
    icon: ShieldCheck,
  },
];

export default function SettingsPage() {
  return (
    <SettingsLayout
      selectionSummary="Workspace settings"
      sectionLabel="Settings Overview"
      title="Administrative pages belong here, not inside fleet and vehicle workspaces."
      description="Use this area for cross-cutting administration surfaces such as users, teams, and future workspace settings. Resource-specific permissions still live with fleets and vehicles."
    >
      <div className="pb-5">
        <div className="grid gap-4 lg:grid-cols-2">
          {settingsLinks.map((link) => {
            const Icon = link.icon;
            return (
              <NavLink
                key={link.to}
                to={link.to}
                className={({ isActive }) =>
                  cn(
                    "rounded-[24px] border bg-background/30 px-5 py-5 transition-colors",
                    isActive
                      ? "border-primary/30 bg-primary/8"
                      : "border-border hover:border-primary/20 hover:bg-card/30",
                  )
                }
              >
                <div className="flex items-start gap-3">
                  <div className="rounded-2xl bg-primary/12 p-3 text-primary">
                    <Icon className="h-5 w-5" />
                  </div>
                  <div>
                    <div className="text-sm font-medium text-foreground">{link.title}</div>
                    <div className="mt-1 text-[12px] leading-5 text-muted-foreground">{link.description}</div>
                  </div>
                </div>
              </NavLink>
            );
          })}
        </div>
      </div>
    </SettingsLayout>
  );
}