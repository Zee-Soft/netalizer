import { ChevronRight } from "lucide-react";
import { useMemo, useState } from "react";
import { ScrollArea } from "@/components/ui/scroll-area";
import type { SignalNode } from "@/types/analysis";

interface SignalTreeProps {
  nodes: SignalNode[];
}

function TreeRow({ node, depth }: { node: SignalNode; depth: number }) {
  const [open, setOpen] = useState(depth < 1);
  const hasChildren = Boolean(node.children?.length);

  return (
    <div>
      <button
        type="button"
        onClick={() => hasChildren && setOpen((current) => !current)}
        className="flex w-full items-center gap-2 rounded px-2 py-1 text-left text-[11px] hover:bg-accent"
        style={{ paddingLeft: `${depth * 12 + 8}px` }}
      >
        <ChevronRight
          className={`h-3.5 w-3.5 text-muted-foreground transition-transform ${open ? "rotate-90" : ""} ${hasChildren ? "" : "opacity-0"}`}
        />
        <span className="min-w-0 flex-1 truncate text-foreground">
          {node.name}
        </span>
        {node.value !== undefined ? (
          <span className="font-mono text-muted-foreground">
            {String(node.value)}
          </span>
        ) : null}
      </button>
      {open && hasChildren
        ? node.children?.map((child) => (
            <TreeRow key={child.id} node={child} depth={depth + 1} />
          ))
        : null}
    </div>
  );
}

export function SignalTree({ nodes }: SignalTreeProps) {
  const totalNodes = useMemo(() => {
    const walk = (items: SignalNode[]): number =>
      items.reduce((count, item) => count + 1 + walk(item.children ?? []), 0);
    return walk(nodes);
  }, [nodes]);

  return (
    <div className="flex h-full min-h-0 flex-col">
      <div className="border-b px-3 py-2 text-[11px] text-muted-foreground">
        Signal tree · {totalNodes} nodes
      </div>
      <ScrollArea className="min-h-0 flex-1">
        <div className="p-2">
          {nodes.map((node) => (
            <TreeRow key={node.id} node={node} depth={0} />
          ))}
        </div>
      </ScrollArea>
    </div>
  );
}

