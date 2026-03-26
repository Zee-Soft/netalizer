import { ChevronRight, Minus, Plus } from "lucide-react";
import { useState } from "react";
import { ScrollArea } from "@/components/ui/scroll-area";
import { getSignalFormat } from "@/features/analysis/lib/signal-format";
import { formatSignalValue } from "@/features/analysis/lib/signal-format";
import type { SignalNode } from "@/features/analysis/types/analysis";

function getNodeFormat(
  node: SignalNode,
  signalFormats: Record<string, string>,
): string | undefined {
  const directFormat = getSignalFormat(
    signalFormats,
    node.path,
    node.value,
    collectNodeSignals(node),
  );
  if (directFormat) return directFormat;

  const hasSeconds = (node.children ?? []).some((child) => child.name === "seconds");
  const hasNanoseconds = (node.children ?? []).some(
    (child) => child.name === "nanoseconds",
  );
  if (hasSeconds && hasNanoseconds) return "unix_timespec";

  return undefined;
}

function collectNodeSignals(node: SignalNode, signals: Record<string, unknown> = {}) {
  if (node.value !== undefined) {
    signals[node.path] = node.value;
  }

  for (const child of node.children ?? []) {
    collectNodeSignals(child, signals);
  }

  return signals;
}

interface SignalTreeProps {
  nodes: SignalNode[];
  signalFormats?: Record<string, string>;
  activeColumnPaths?: Set<string>;
  onToggleColumn?: (path: string) => void;
}

function getExpandLabel(name: string, hasChildren: boolean, open: boolean) {
  if (!hasChildren) return `${name} has no children`;
  return `${open ? "Collapse" : "Expand"} ${name}`;
}

function renderColumnToggle(
  path: string,
  isActiveColumn: boolean,
  onToggleColumn?: (path: string) => void,
) {
  if (!onToggleColumn) return null;

  return (
    <button
      type="button"
      onClick={(event) => {
        event.stopPropagation();
        onToggleColumn(path);
      }}
      className={`mr-1 inline-flex h-4 w-4 items-center justify-center rounded border transition-colors ${
        isActiveColumn
          ? "border-primary/30 bg-primary/12 text-primary opacity-100"
          : "border-border text-muted-foreground opacity-0 hover:border-primary/30 hover:text-primary group-hover:opacity-100 focus-visible:opacity-100"
      }`}
      aria-label={
        isActiveColumn ? `Remove ${path} column` : `Add ${path} column`
      }
    >
      {isActiveColumn ? (
        <Minus className="h-2.5 w-2.5" />
      ) : (
        <Plus className="h-2.5 w-2.5" />
      )}
    </button>
  );
}

function TreeRow({
  node,
  depth,
  signalFormats,
  activeColumnPaths,
  onToggleColumn,
}: Readonly<{
  node: SignalNode;
  depth: number;
  signalFormats: Record<string, string>;
  activeColumnPaths: Set<string>;
  onToggleColumn?: (path: string) => void;
}>) {
  const [open, setOpen] = useState(depth < 1);
  const hasChildren = Boolean(node.children?.length);
  const canToggleColumn = node.value !== undefined;
  const isActiveColumn = activeColumnPaths.has(node.path);
  const expandLabel = getExpandLabel(node.name, hasChildren, open);
  const columnToggle = canToggleColumn
    ? renderColumnToggle(node.path, isActiveColumn, onToggleColumn)
    : null;

  return (
    <div>
      <div
        className="group flex w-full items-center gap-1.5 rounded px-1.5 py-0.5 text-left text-[11px] hover:bg-accent"
        style={{ paddingLeft: `${depth * 10 + 6}px` }}
      >
        <button
          type="button"
          onClick={() => hasChildren && setOpen((current) => !current)}
          className="inline-flex h-4 w-4 shrink-0 items-center justify-center"
          aria-label={expandLabel}
        >
          <ChevronRight
            className={`h-3 w-3 text-muted-foreground transition-transform ${open ? "rotate-90" : ""} ${hasChildren ? "" : "opacity-0"}`}
          />
        </button>
        <span className="min-w-0 flex-1 truncate text-foreground">
          {node.name}
        </span>
        {columnToggle}
        {node.value === undefined ? null : (
          <span className="font-mono text-[10px] text-muted-foreground">
            {formatSignalValue(
              node.value,
              getNodeFormat(node, signalFormats),
              node.path,
              collectNodeSignals(node),
            )}
          </span>
        )}
      </div>
      {open && hasChildren
        ? node.children?.map((child) => (
            <TreeRow
              key={child.path}
              node={child}
              depth={depth + 1}
              signalFormats={signalFormats}
              activeColumnPaths={activeColumnPaths}
              onToggleColumn={onToggleColumn}
            />
          ))
        : null}
    </div>
  );
}

export function SignalTree({
  nodes,
  signalFormats = {},
  activeColumnPaths = new Set<string>(),
  onToggleColumn,
}: Readonly<SignalTreeProps>) {
  return (
    <ScrollArea className="min-h-0 flex-1">
      <div className="py-1">
        {nodes.map((node) => (
          <TreeRow
            key={node.path}
            node={node}
            depth={0}
            signalFormats={signalFormats}
            activeColumnPaths={activeColumnPaths}
            onToggleColumn={onToggleColumn}
          />
        ))}
      </div>
    </ScrollArea>
  );
}

