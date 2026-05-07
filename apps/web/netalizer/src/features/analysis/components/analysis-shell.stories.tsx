import type { Meta, StoryObj } from "@storybook/react-vite";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";

const meta = {
  title: "Analysis/AnalysisShell",
  component: AnalysisShell,
  parameters: {
    layout: "fullscreen",
  },
  args: {
    active: "messages",
    hasVehicleDataSelection: true,
    capture: {
      fileName: "dhcp.pcap",
      fileSize: 1400,
      totalMessages: 4,
    },
    selectionSummary: "DHCP Discover from 00:0b:82:01:fc:42",
    onOpenDataSelect: () => {},
    children: "Messages workspace content",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof AnalysisShell>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Messages: Story = {
  args: {},
  render: (args) => (
    <AnalysisShell {...args}>
      <div className="flex min-h-0 flex-1 items-center justify-center bg-card/20 text-sm text-muted-foreground">
        Messages workspace content
      </div>
    </AnalysisShell>
  ),
};

export const NoCapture: Story = {
  args: {
    active: "vehicles",
    hasVehicleDataSelection: false,
    capture: null,
    selectionSummary: null,
    children: "Vehicles workspace content",
  },
  render: (args) => (
    <AnalysisShell {...args}>
      <div className="flex min-h-0 flex-1 items-center justify-center bg-card/20 text-sm text-muted-foreground">
        Vehicles workspace content
      </div>
    </AnalysisShell>
  ),
};