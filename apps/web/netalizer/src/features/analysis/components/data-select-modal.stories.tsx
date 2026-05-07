import { useEffect, useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { DataSelectModal } from "@/features/analysis/components/data-select-modal";
import { createSamplePage, createSampleSession } from "@/features/analysis/components/story-data";
import type { CaptureRecord, ProtocolDatabaseRecord } from "@/features/analysis/types/analysis";

const sampleSession = createSampleSession();

const sampleCaptures: CaptureRecord[] = [
  sampleSession.capture,
  {
    ...sampleSession.capture,
    id: "capture-story-2",
    fileName: "engine-demo.mf4",
    uploadedAt: "2026-03-25T14:10:00.000Z",
    fileSize: 32000000,
    totalMessageCount: 2104,
    effectivePermission: "read",
  },
];

const sampleDatabases: ProtocolDatabaseRecord[] = [
  {
    id: "db-1",
    ownerSubject: "mock-user",
    ownerDisplayName: "Mock User",
    name: "powertrain.dbc",
    contentType: "text/plain",
    fileSize: 88213,
    checksumSha256: "mock-db-checksum",
    fileKind: "dbc",
    scopeKind: "vehicle_instance",
    fleetId: "fleet-1",
    fleetName: "Validation Fleet",
    vehicleId: "vehicle-1",
    vehicleName: "Prototype Platform",
    vehicleInstanceId: "instance-1",
    vehicleInstanceName: "Mule 07",
    uploadedAt: "2026-03-25T12:00:00.000Z",
  },
];

const sampleVehicleContext = [
  {
    id: "fleet-1",
    name: "Validation Fleet",
    slug: "validation-fleet",
    description: "OEM validation prototypes",
    createdAt: "2026-03-25T12:00:00.000Z",
    vehicles: [
      {
        id: "vehicle-1",
        fleetId: "fleet-1",
        name: "Prototype Platform",
        slug: "prototype-platform",
        description: "Primary development vehicle",
        createdAt: "2026-03-25T12:00:00.000Z",
        instances: [
          {
            id: "instance-1",
            vehicleId: "vehicle-1",
            name: "Mule 07",
            instanceKey: "mule-07",
            description: "One-off protocol override vehicle",
            createdAt: "2026-03-25T12:00:00.000Z",
          },
        ],
      },
    ],
  },
];

const meta = {
  title: "Analysis/DataSelectModal",
  component: DataSelectModal,
  args: {
    open: true,
    mode: "messages",
    currentCaptureId: sampleSession.capture.id,
    onOpenChange: () => {},
    onSelectSession: () => {},
    onCaptureDeleted: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof DataSelectModal>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulDataSelectModal(args: React.ComponentProps<typeof DataSelectModal>) {
  const [open, setOpen] = useState(args.open);

  useEffect(() => {
    const originalFetch = globalThis.fetch;
    globalThis.fetch = async (input, init) => {
      const url = typeof input === "string" ? input : input instanceof URL ? input.toString() : input.url;
      if (url.endsWith("/captures") && (!init?.method || init.method === "GET")) {
        return new Response(JSON.stringify(sampleCaptures), { status: 200, headers: { "Content-Type": "application/json" } });
      }
      if (url.endsWith("/databases") && (!init?.method || init.method === "GET")) {
        return new Response(JSON.stringify(sampleDatabases), { status: 200, headers: { "Content-Type": "application/json" } });
      }
      if (url.endsWith("/vehicle-context") && (!init?.method || init.method === "GET")) {
        return new Response(JSON.stringify(sampleVehicleContext), { status: 200, headers: { "Content-Type": "application/json" } });
      }
      if (url.includes("/captures/") && init?.method === "GET") {
        return new Response(JSON.stringify(createSamplePage()), { status: 200, headers: { "Content-Type": "application/json" } });
      }
      if (url.includes("/captures/") && init?.method === "DELETE") {
        return new Response(null, { status: 204 });
      }
      return originalFetch(input, init);
    };

    return () => {
      globalThis.fetch = originalFetch;
    };
  }, []);

  return <DataSelectModal {...args} open={open} onOpenChange={setOpen} />;
}

export const Default: Story = {
  render: (args) => <StatefulDataSelectModal {...args} />,
};