import React from 'react';

import { ModuleRegistry } from '@ag-grid-community/core';
import { AgGridReact } from '@ag-grid-community/react';

import { ClientSideRowModelModule } from '@ag-grid-community/client-side-row-model';

import { useSession } from '@zsoft/session-context';
import { RawDataManager } from '@zsoft/raw-data-manager';
import { useSubscriber } from '@zsoft/hooks';

import '@ag-grid-community/styles/ag-grid.css'; // Mandatory CSS required by the Data Grid
import '@ag-grid-community/styles/ag-theme-quartz.css'; // Optional Theme applied to the Data Grid

ModuleRegistry.registerModules([ClientSideRowModelModule]);

export const Dashboard: React.FC = () => {
  const session = useSession();

  const gridRef = React.useRef<AgGridReact>(null);
  const row = React.useRef(0);

  const rawNet = session.getManager(RawDataManager);
  useSubscriber(rawNet, event => {
    if (gridRef.current) {
      gridRef.current.api.hideOverlay();
      gridRef.current.api.applyTransaction({ add: [{ id: row.current++, data: event.msg, time: new Date() }] });
    }
  });

  const getRowId = React.useCallback((row: any) => row.id, []);

  // Column Definitions: Defines the columns to be displayed.
  const colDefs = React.useMemo(() => [{ field: 'data' }, { field: 'time' }], []);

  return (
    <div className="ag-theme-quartz-dark h-screen w-screen">
      <AgGridReact
        ref={gridRef}
        columnDefs={colDefs as any}
        deltaSort={true}
        modules={[ClientSideRowModelModule]}
        getRowId={getRowId}
      />
    </div>
  );
};
