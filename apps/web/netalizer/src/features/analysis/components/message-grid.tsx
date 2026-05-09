import { useEffect, useMemo, useRef } from "react";
import { AgGridReact } from "ag-grid-react";
import type {
  ColDef,
  GridApi,
  GridReadyEvent,
  IDatasource,
} from "ag-grid-community";
import { getMessageSummary } from "@/features/analysis/lib/message-summary";
import {
  formatSignalValue,
  getSignalDisplayValue,
  getSignalFormat,
  getSignalSortValue,
} from "@/features/analysis/lib/signal-format";
import type { ParsedMessage } from "@/features/analysis/types/analysis";

import "ag-grid-community/styles/ag-grid.css";
import "ag-grid-community/styles/ag-theme-quartz.css";

interface MessageGridProps {
  /**
   * Static messages for ag-grid's Client-Side Row Model. Pass for in-memory
   * mock captures.
   */
  messages?: ParsedMessage[];
  /**
   * ag-grid `IDatasource` for the Infinite Row Model. Pass for socket-driven
   * persisted captures so the backend owns paging.
   */
  datasource?: IDatasource;
  signalFormats: Record<string, string>;
  selectedMessageId: string | null;
  onSelectMessage: (message: ParsedMessage) => void;
  quickFilter?: string;
  signalColumns?: string[];
  /**
   * Receives the ag-grid `GridApi` once the grid is ready. Workspace uses it
   * to purge the infinite cache on filter changes and apply live row updates.
   */
  onGridReady?: (api: GridApi<ParsedMessage>) => void;
}

function compareGridValues(left: unknown, right: unknown): number {
  if (left == null && right == null) return 0;
  if (left == null) return -1;
  if (right == null) return 1;
  if (typeof left === "bigint" && typeof right === "bigint") {
    return left < right ? -1 : left > right ? 1 : 0;
  }
  if (typeof left === "number" && typeof right === "number") {
    return left - right;
  }
  if (typeof left === "boolean" && typeof right === "boolean") {
    return Number(left) - Number(right);
  }
  return String(left).localeCompare(String(right), undefined, {
    numeric: true,
    sensitivity: "base",
  });
}

function signalGetter(key: string) {
  return (params: { data?: ParsedMessage }) => {
    return params.data?.flattenedSignals?.[key] ?? null;
  };
}

export function MessageGrid({
  messages,
  datasource,
  signalFormats,
  selectedMessageId,
  onSelectMessage,
  quickFilter,
  signalColumns = [],
  onGridReady,
}: Readonly<MessageGridProps>) {
  const columnDefs = useMemo<ColDef<ParsedMessage>[]>(() => {
    const baseColumns: ColDef<ParsedMessage>[] = [
      { headerName: "#", field: "index", width: 64, pinned: "left" },
      { headerName: "Time", field: "timestamp", width: 160, pinned: "left" },
      { headerName: "Proto", field: "protocol", width: 100, pinned: "left" },
      {
        headerName: "Src",
        colId: "source",
        width: 136,
        cellClass: "font-mono",
        valueGetter: (params) => {
          const s = params.data?.flattenedSignals;
          if (!s) return "";
          const sourceKey = s["ipv4.src"] == null ? "eth.source" : "ipv4.src";
          const value = s[sourceKey] ?? "";
          return formatSignalValue(
            value,
            getSignalFormat(signalFormats, sourceKey, value, s),
            sourceKey,
            s,
          );
        },
      },
      {
        headerName: "Dst",
        colId: "destination",
        width: 136,
        cellClass: "font-mono",
        valueGetter: (params) => {
          const s = params.data?.flattenedSignals;
          if (!s) return "";
          const destinationKey =
            s["ipv4.dst"] == null ? "eth.destination" : "ipv4.dst";
          const value = s[destinationKey] ?? "";
          return formatSignalValue(
            value,
            getSignalFormat(signalFormats, destinationKey, value, s),
            destinationKey,
            s,
          );
        },
      },
      {
        headerName: "Summary",
        colId: "summary",
        minWidth: 200,
        flex: 1,
        valueGetter: (params) => (params.data ? getMessageSummary(params.data) : ""),
      },
      { headerName: "Size", field: "sizeBytes", width: 72 },
    ];

    const dynamicColumns = signalColumns.map<ColDef<ParsedMessage>>(
      (signalKey) => ({
        headerName: signalKey,
        colId: signalKey,
        valueGetter: signalGetter(signalKey),
        valueFormatter: (params) =>
          getSignalDisplayValue(signalFormats, signalKey, params.data?.flattenedSignals),
        filterValueGetter: (params) =>
          getSignalDisplayValue(signalFormats, signalKey, params.data?.flattenedSignals),
        comparator: (_left, _right, nodeA, nodeB) =>
          compareGridValues(
            getSignalSortValue(signalFormats, signalKey, nodeA.data?.flattenedSignals),
            getSignalSortValue(signalFormats, signalKey, nodeB.data?.flattenedSignals),
          ),
        minWidth: 120,
        cellClass: "font-mono",
      }),
    );

    return [...baseColumns, ...dynamicColumns];
  }, [signalColumns, signalFormats]);

  const gridApiRef = useRef<GridApi<ParsedMessage> | null>(null);
  const datasourceRef = useRef<IDatasource | undefined>(datasource);

  useEffect(() => {
    datasourceRef.current = datasource;
    const api = gridApiRef.current;
    if (api && datasource) {
      api.setGridOption("datasource", datasource);
    }
  }, [datasource]);

  const handleGridReady = (event: GridReadyEvent<ParsedMessage>) => {
    gridApiRef.current = event.api;
    if (datasourceRef.current) {
      event.api.setGridOption("datasource", datasourceRef.current);
    }
    onGridReady?.(event.api);
  };

  const useInfinite = Boolean(datasource);

  return (
    <div className="ag-theme-quartz-dark netalizer-grid h-full w-full">
      <AgGridReact
        key={useInfinite ? "infinite" : "clientSide"}
        rowModelType={useInfinite ? "infinite" : "clientSide"}
        rowData={useInfinite ? undefined : messages}
        cacheBlockSize={useInfinite ? 100 : undefined}
        cacheOverflowSize={useInfinite ? 2 : undefined}
        maxBlocksInCache={useInfinite ? 20 : undefined}
        infiniteInitialRowCount={useInfinite ? 100 : undefined}
        columnDefs={columnDefs}
        defaultColDef={{ sortable: true, filter: true, resizable: true }}
        quickFilterText={useInfinite ? undefined : quickFilter}
        rowHeight={28}
        headerHeight={30}
        suppressCellFocus
        animateRows={false}
        getRowId={(params) => params.data.id}
        rowSelection="single"
        onGridReady={handleGridReady}
        onRowClicked={(event) => {
          if (event.data) {
            onSelectMessage(event.data);
          }
        }}
        rowClassRules={{
          "ag-row-selected": (params) => params.data?.id === selectedMessageId,
        }}
      />
    </div>
  );
}

