import type { Meta, StoryObj } from "@storybook/react-vite";
import { SignalTree } from "@/features/analysis/components/signal-tree";
import type { SignalNode } from "@/features/analysis/types/analysis";

const nodes: SignalNode[] = [
  {
    name: "frame",
    path: "frame",
    children: [
      { name: "version", path: "frame.version", value: 1, children: [] },
      {
        name: "timestamp",
        path: "frame.timestamp",
        children: [
          { name: "seconds", path: "frame.timestamp.seconds", value: 1102274184, children: [] },
          { name: "nanoseconds", path: "frame.timestamp.nanoseconds", value: 317453000, children: [] },
        ],
      },
      { name: "type", path: "frame.type", value: 3, children: [] },
    ],
  },
  {
    name: "ipv4",
    path: "ipv4",
    children: [
      { name: "src", path: "ipv4.src", value: 3232235521, children: [] },
      { name: "dst", path: "ipv4.dst", value: 3232235530, children: [] },
      { name: "proto", path: "ipv4.proto", value: 17, children: [] },
    ],
  },
];

const meta = {
  title: "Analysis/SignalTree",
  component: SignalTree,
  args: {
    nodes,
    signalFormats: {
      "frame.timestamp": "unix_timespec",
      "frame.timestamp.seconds": "unix_timestamp",
      "ipv4.src": "ipv4_address",
      "ipv4.dst": "ipv4_address",
    },
  },
  tags: ["autodocs"],
} satisfies Meta<typeof SignalTree>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: (args) => (
    <div className="h-[360px] w-[420px] rounded-xl border border-border bg-card/40">
      <SignalTree {...args} />
    </div>
  ),
};

export const WithColumnSelection: Story = {
  args: {
    activeColumnPaths: new Set(["ipv4.src"]),
  },
  render: (args) => (
    <div className="h-[360px] w-[420px] rounded-xl border border-border bg-card/40">
      <SignalTree {...args} onToggleColumn={() => undefined} />
    </div>
  ),
};