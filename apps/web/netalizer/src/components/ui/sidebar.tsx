import {
  createContext,
  useContext,
  useState,
  type HTMLAttributes,
  type ReactNode,
} from "react";
import { Menu } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetTitle,
} from "@/components/ui/sheet";
import { Separator } from "@/components/ui/separator";
import { cn } from "@/lib/utils";

type SidebarContextValue = {
  mobileOpen: boolean;
  setMobileOpen: (open: boolean) => void;
};

const SidebarContext = createContext<SidebarContextValue | null>(null);

function useSidebarContext() {
  const context = useContext(SidebarContext);
  if (!context) {
    throw new Error("Sidebar components must be used inside SidebarProvider.");
  }
  return context;
}

function SidebarProvider({ children }: Readonly<{ children: ReactNode }>) {
  const [mobileOpen, setMobileOpen] = useState(false);
  return (
    <SidebarContext.Provider value={{ mobileOpen, setMobileOpen }}>
      {children}
    </SidebarContext.Provider>
  );
}

function SidebarTrigger({ className }: Readonly<{ className?: string }>) {
  const { setMobileOpen } = useSidebarContext();
  return (
    <Button
      type="button"
      variant="outline"
      size="sm"
      className={cn("gap-2 lg:hidden", className)}
      onClick={() => setMobileOpen(true)}
    >
      <Menu className="h-4 w-4" />
      Menu
    </Button>
  );
}

function Sidebar({
  className,
  children,
  mobileTitle = "Navigation",
  mobileDescription = "Open a focused navigation menu.",
}: Readonly<{
  className?: string;
  children: ReactNode;
  mobileTitle?: string;
  mobileDescription?: string;
}>) {
  const { mobileOpen, setMobileOpen } = useSidebarContext();

  return (
    <>
      <aside className={cn("hidden lg:flex lg:w-[224px] lg:flex-none lg:flex-col lg:border-r lg:border-border", className)}>
        {children}
      </aside>

      <Sheet open={mobileOpen} onOpenChange={setMobileOpen}>
        <SheetContent side="left" className="w-[min(calc(100vw-1rem),22rem)] border-r p-0">
          <SheetHeader className="border-b border-border px-4 py-4">
            <SheetTitle>{mobileTitle}</SheetTitle>
            <SheetDescription>{mobileDescription}</SheetDescription>
          </SheetHeader>
          <div className="flex min-h-0 flex-1 flex-col overflow-y-auto p-3">{children}</div>
        </SheetContent>
      </Sheet>
    </>
  );
}

function SidebarInset({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return <div className={cn("flex min-h-0 flex-1 flex-col overflow-y-auto overscroll-contain", className)} {...props} />;
}

function SidebarPanel({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return (
    <div
      className={cn("flex h-full min-h-0 flex-col bg-card/20", className)}
      {...props}
    />
  );
}

function SidebarHeaderBlock({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return <div className={cn("flex h-14 shrink-0 flex-col justify-center border-b border-border px-3", className)} {...props} />;
}

function SidebarContent({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return <div className={cn("flex min-h-0 flex-1 flex-col", className)} {...props} />;
}

function SidebarGroup({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return <div className={cn("border-b border-border last:border-b-0", className)} {...props} />;
}

function SidebarGroupLabel({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return (
    <div
      className={cn("flex h-8 items-center px-3 text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground", className)}
      {...props}
    />
  );
}

function SidebarMenu({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return <div className={cn("flex flex-col", className)} {...props} />;
}

function SidebarMenuItem({ className, ...props }: Readonly<HTMLAttributes<HTMLDivElement>>) {
  return <div className={cn(className)} {...props} />;
}

function SidebarMenuButton({
  className,
  active = false,
  children,
}: Readonly<{
  className?: string;
  active?: boolean;
  children: ReactNode;
}>) {
  return (
    <div
      data-active={active ? "true" : "false"}
      className={cn(
        "flex h-10 items-center gap-2 border-l-2 px-3 text-[12px] transition-colors",
        active
          ? "border-primary bg-primary/8 text-foreground"
          : "border-transparent text-muted-foreground hover:bg-accent/30 hover:text-foreground",
        className,
      )}
    >
      {children}
    </div>
  );
}

function SidebarDivider({ className }: Readonly<{ className?: string }>) {
  return <Separator className={cn(className)} />;
}

export {
  SidebarProvider,
  SidebarTrigger,
  Sidebar,
  SidebarInset,
  SidebarPanel,
  SidebarHeaderBlock,
  SidebarContent,
  SidebarGroup,
  SidebarGroupLabel,
  SidebarMenu,
  SidebarMenuItem,
  SidebarMenuButton,
  SidebarDivider,
};