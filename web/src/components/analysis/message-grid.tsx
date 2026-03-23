import { useMemo } from "react";
import { AgGridReact } from "ag-grid-react";
import type { ColDef } from "ag-grid-community";
import type { ParsedMessage } from "@/types/analysis";

import "ag-grid-community/styles/ag-grid.css";
import "ag-grid-community/styles/ag-theme-quartz.css";

interface MessageGridProps {
  messages: ParsedMessage[];
  selectedMessageId: string | null;
  onSelectMessage: (message: ParsedMessage) => void;
}

export function MessageGrid({
  messages,
  selectedMessageId,
  onSelectMessage,
}: Readonly<MessageGridProps>) {
  const signalColumns = useMemo(() => {
    const columns = new Set<string>();
    for (const message of messages.slice(0, 50)) {
      Object.keys(message.flattenedSignals).forEach((key) => columns.add(key));
    }
    return Array.from(columns).slice(0, 8);
  }, [messages]);

  const columnDefs = useMemo<ColDef<ParsedMessage>[]>(() => {
    const baseColumns: ColDef<ParsedMessage>[] = [
      { headerName: "#", field: "index", width: 90, pinned: "left" },
      { headerName: "Time", field: "timestamp", width: 180, pinned: "left" },
      { headerName: "Protocol", field: "protocol", width: 110, pinned: "left" },
      { headerName: "Summary", field: "summary", minWidth: 220, flex: 1 },
      { headerName: "Bytes", field: "sizeBytes", width: 90 },
    ];

    const dynamicColumns = signalColumns.map<ColDef<ParsedMessage>>(
      (signalKey) => ({
        headerName: signalKey,
        colId: signalKey,
        valueGetter: (params) => params.data?.flattenedSignals[signalKey] ?? "",
        minWidth: 140,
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

