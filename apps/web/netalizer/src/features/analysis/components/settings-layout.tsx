import { type ReactNode } from "react";
import { Shield, ShieldCheck, SlidersHorizontal, Users } from "lucide-react";
import { NavLink } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import {
  Sidebar,
  SidebarContent,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarHeaderBlock,
  SidebarInset,
  SidebarMenu,
  SidebarMenuButton,
  SidebarMenuItem,
  SidebarPanel,
  SidebarProvider,
  SidebarTrigger,
} from "@/components/ui/sidebar";

const settingsLinks = [
  {
    to: "/settings",
    label: "Overview",
    description: "Workspace-level admin surfaces and navigation.",
    icon: SlidersHorizontal,
    end: true,
  },
  {
    to: "/settings/users",
    label: "Users",
    description: "Known users derived from memberships and direct grants.",
    icon: Users,
  },
  {
    to: "/settings/teams",
    label: "Teams",
    description: "Create teams and manage shared membership.",
    icon: Shield,
  },
  {
    to: "/settings/access",
    label: "Access",
    description: "Grant user and team permissions on fleets and vehicles.",
    icon: ShieldCheck,
  },
];

type SettingsLayoutProps = {
  selectionSummary: string;
  sectionLabel: string;
  title: string;
  description: string;
  actions?: ReactNode;
  children: ReactNode;
};

export function SettingsLayout({
  selectionSummary,
  sectionLabel,
  title,
  description,
  actions,
  children,
}: SettingsLayoutProps) {
  return (
    <AnalysisShell active="settings" selectionSummary={selectionSummary}>
      <SidebarProvider>
        <section className="flex h-full min-h-0 flex-col overflow-hidden lg:flex-row">
          <Sidebar mobileTitle="Settings" mobileDescription="Switch between admin pages without leaving the current workspace.">
            <SidebarPanel>
              <SidebarHeaderBlock>
                <div className="text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
                  Settings
                </div>
              </SidebarHeaderBlock>
              <SidebarContent>
                <SidebarGroup>
                  <SidebarGroupLabel>Admin</SidebarGroupLabel>
                  <SidebarMenu>
                    {settingsLinks.map((link) => {
                      const Icon = link.icon;
                      return (
                        <SidebarMenuItem key={link.to}>
                          <NavLink to={link.to} end={link.end}>
                            {({ isActive }) => (
                              <SidebarMenuButton active={isActive}>
                                <Icon className="h-3.5 w-3.5 shrink-0" />
                                <span className="truncate">{link.label}</span>
                              </SidebarMenuButton>
                            )}
                          </NavLink>
                        </SidebarMenuItem>
                      );
                    })}
                  </SidebarMenu>
                </SidebarGroup>
              </SidebarContent>
            </SidebarPanel>
          </Sidebar>

          <SidebarInset>
            <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
              <div className="flex min-w-0 items-center gap-3">
                <div className="lg:hidden">
                  <SidebarTrigger />
                </div>
                <div className="min-w-0">
                  <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                    {sectionLabel}
                  </div>
                  <div className="truncate text-[12px] font-medium text-foreground">{title}</div>
                </div>
              </div>
              {actions ? <div className="flex shrink-0 items-center gap-2">{actions}</div> : null}
            </div>

            {description ? (
              <div className="border-b border-border bg-background/30 px-4 py-2 text-[11px] leading-4.5 text-muted-foreground">
                {description}
              </div>
            ) : null}

            {children}
          </SidebarInset>
        </section>
      </SidebarProvider>
    </AnalysisShell>
  );
}