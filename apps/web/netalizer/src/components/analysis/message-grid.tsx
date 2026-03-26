import { useMemo } from "react";
import { AgGridReact } from "ag-grid-react";
import type { ColDef } from "ag-grid-community";
import { getMessageSummary } from "@/lib/message-summary";
import { formatSignalValue, getSignalFormat } from "@/lib/signal-format";
import type { ParsedMessage } from "@/types/analysis";

import "ag-grid-community/styles/ag-grid.css";
import "ag-grid-community/styles/ag-theme-quartz.css";

interface MessageGridProps {
  messages: ParsedMessage[];
  signalFormats: Record<string, string>;
  selectedMessageId: string | null;
  onSelectMessage: (message: ParsedMessage) => void;
  quickFilter?: string;
  signalColumns?: string[];
  hasMore?: boolean;
  loadingMore?: boolean;
  onReachEnd?: () => void;
}

function signalGetter(key: string, signalFormats: Record<string, string>) {
  return (params: { data?: ParsedMessage }) => {
    const signals = params.data?.flattenedSignals;
    const value = signals?.[key];
    return formatSignalValue(
      value,
      getSignalFormat(signalFormats, key, value, signals),
      key,
      signals,
    );
  };
}

export function MessageGrid({
  messages,
  signalFormats,
  selectedMessageId,
  onSelectMessage,
  quickFilter,
  signalColumns = [],
  hasMore = false,
  loadingMore = false,
  onReachEnd,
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
        valueGetter: signalGetter(signalKey, signalFormats),
        minWidth: 120,
        cellClass: "font-mono",
      }),
    );

    return [...baseColumns, ...dynamicColumns];
  }, [signalColumns, signalFormats]);

  return (
    <div className="ag-theme-quartz-dark netalizer-grid h-full w-full">
      <AgGridReact
        rowData={messages}
        columnDefs={columnDefs}
        defaultColDef={{ sortable: true, filter: true, resizable: true }}
        quickFilterText={quickFilter}
        rowHeight={28}
        headerHeight={30}
        suppressCellFocus
        animateRows={false}
        getRowId={(params) => params.data.id}
        rowSelection="single"
        onBodyScrollEnd={(event) => {
          if (!hasMore || loadingMore || !onReachEnd) {
            return;
          }
          const verticalRange = event.api.getVerticalPixelRange();
          if (verticalRange.bottom >= verticalRange.top) {
            onReachEnd();
          }
        }}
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

