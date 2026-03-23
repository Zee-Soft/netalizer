import { useMemo } from "react";
import { AgGridReact } from "ag-grid-react";
import type { ColDef } from "ag-grid-community";
import { formatSignalValue } from "@/lib/signal-format";
import type { ParsedMessage } from "@/types/analysis";

import "ag-grid-community/styles/ag-grid.css";
import "ag-grid-community/styles/ag-theme-quartz.css";

interface MessageGridProps {
  messages: ParsedMessage[];
  selectedMessageId: string | null;
  onSelectMessage: (message: ParsedMessage) => void;
  quickFilter?: string;
  signalColumns?: string[];
}

function signalGetter(key: string) {
  return (params: { data?: ParsedMessage }) =>
    formatSignalValue(key, params.data?.flattenedSignals[key]);
}

export function MessageGrid({
  messages,
  selectedMessageId,
  onSelectMessage,
  quickFilter,
  signalColumns = [],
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
          return formatSignalValue(
            sourceKey,
            s["ipv4.src"] ?? s["eth.source"] ?? "",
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
          const destinationKey = s["ipv4.dst"] == null ? "eth.destination" : "ipv4.dst";
          return formatSignalValue(
            destinationKey,
            s["ipv4.dst"] ?? s["eth.destination"] ?? "",
          );
        },
      },
      { headerName: "Summary", field: "summary", minWidth: 200, flex: 1 },
      { headerName: "Size", field: "sizeBytes", width: 72 },
    ];

    const dynamicColumns = signalColumns.map<ColDef<ParsedMessage>>(
      (signalKey) => ({
        headerName: signalKey,
        colId: signalKey,
        valueGetter: signalGetter(signalKey),
        minWidth: 120,
        cellClass: "font-mono",
      }),
    );

    return [...baseColumns, ...dynamicColumns];
  }, [signalColumns]);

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

