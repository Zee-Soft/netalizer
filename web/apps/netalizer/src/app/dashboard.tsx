import React from "react";

import { ModuleRegistry } from '@ag-grid-community/core';
import { AgGridReact } from "@ag-grid-community/react";

import { ClientSideRowModelModule } from "@ag-grid-community/client-side-row-model";

import { useSession } from "@zsoft/session-context";

import "@ag-grid-community/styles/ag-grid.css"; // Mandatory CSS required by the Data Grid
import "@ag-grid-community/styles/ag-theme-quartz.css"; // Optional Theme applied to the Data Grid

ModuleRegistry.registerModules([
  ClientSideRowModelModule
])

export const Dashboard : React.FC = () => {
  const session = useSession();
  const [rowData, setRowData] = React.useState([
    { make: "Tesla", model: "Model Y", price: 64950, electric: true },
    { make: "Ford", model: "F-Series", price: 33850, electric: false },
    { make: "Toyota", model: "Corolla", price: 29600, electric: false },
  ]);

  // Column Definitions: Defines the columns to be displayed.
  const [colDefs, setColDefs] = React.useState([
    { field: "make" },
    { field: "model" },
    { field: "price" },
    { field: "electric" }
  ]);

  return <div><AgGridReact
    columnDefs={colDefs as any}
    rowData={rowData}
  /></div>


}
