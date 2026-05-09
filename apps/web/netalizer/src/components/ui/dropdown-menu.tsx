import { Menu as MenuPrimitive } from "@base-ui/react/menu";

import { cn } from "@/lib/utils";

function DropdownMenu(props: Readonly<MenuPrimitive.Root.Props>) {
  return <MenuPrimitive.Root {...props} />;
}

function DropdownMenuTrigger(props: Readonly<MenuPrimitive.Trigger.Props>) {
  return <MenuPrimitive.Trigger {...props} />;
}

function DropdownMenuPortal(props: Readonly<MenuPrimitive.Portal.Props>) {
  return <MenuPrimitive.Portal {...props} />;
}

function DropdownMenuPositioner({
  className,
  sideOffset = 6,
  align = "end",
  ...props
}: Readonly<MenuPrimitive.Positioner.Props>) {
  return (
    <MenuPrimitive.Positioner
      sideOffset={sideOffset}
      align={align}
      className={cn("z-50 outline-none", className)}
      {...props}
    />
  );
}

function DropdownMenuPopup({
  className,
  children,
  ...props
}: Readonly<MenuPrimitive.Popup.Props>) {
  return (
    <DropdownMenuPortal>
      <DropdownMenuPositioner>
        <MenuPrimitive.Popup
          data-slot="dropdown-menu-popup"
          className={cn(
            "min-w-[10rem] overflow-hidden rounded-lg border border-border bg-card/95 p-1 text-foreground shadow-xl backdrop-blur-md outline-none transition-all data-ending-style:scale-95 data-ending-style:opacity-0 data-starting-style:scale-95 data-starting-style:opacity-0",
            className,
          )}
          {...props}
        >
          {children}
        </MenuPrimitive.Popup>
      </DropdownMenuPositioner>
    </DropdownMenuPortal>
  );
}

function DropdownMenuItem({
  className,
  ...props
}: Readonly<MenuPrimitive.Item.Props>) {
  return (
    <MenuPrimitive.Item
      data-slot="dropdown-menu-item"
      className={cn(
        "relative flex cursor-default select-none items-center gap-2 rounded-md px-2 py-1.5 text-[12px] outline-none transition-colors data-highlighted:bg-accent/40 data-highlighted:text-foreground data-disabled:pointer-events-none data-disabled:opacity-50 [&_svg]:size-3.5 [&_svg]:shrink-0",
        className,
      )}
      {...props}
    />
  );
}

function DropdownMenuLabel({
  className,
  ...props
}: Readonly<React.HTMLAttributes<HTMLDivElement>>) {
  return (
    <div
      data-slot="dropdown-menu-label"
      className={cn(
        "px-2 py-1.5 text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground",
        className,
      )}
      {...props}
    />
  );
}

function DropdownMenuSeparator({
  className,
  ...props
}: Readonly<React.HTMLAttributes<HTMLDivElement>>) {
  return (
    <div
      data-slot="dropdown-menu-separator"
      role="separator"
      className={cn("-mx-1 my-1 h-px bg-border", className)}
      {...props}
    />
  );
}

export {
  DropdownMenu,
  DropdownMenuTrigger,
  DropdownMenuPopup,
  DropdownMenuItem,
  DropdownMenuLabel,
  DropdownMenuSeparator,
};
