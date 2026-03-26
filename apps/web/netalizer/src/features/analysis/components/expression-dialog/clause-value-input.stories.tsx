import { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { ClauseValueInput } from "@/features/analysis/components/expression-dialog/clause-value-input";

const meta = {
  title: "Analysis/Expression/ClauseValueInput",
  component: ClauseValueInput,
  args: {
    format: "decimal",
    value: "",
    onChange: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof ClauseValueInput>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulValueInput(args: React.ComponentProps<typeof ClauseValueInput>) {
  const [value, setValue] = useState(args.value);
  return (
    <div className="w-[320px] space-y-3">
      <ClauseValueInput {...args} value={value} onChange={setValue} />
      <div className="rounded border border-border bg-card/40 px-3 py-2 font-mono text-xs text-muted-foreground">
        {value || "<empty>"}
      </div>
    </div>
  );
}

export const Decimal: Story = {
  args: {
    format: "decimal",
    value: "",
  },
  render: (args) => <StatefulValueInput {...args} format="decimal" />,
};

export const IPv4: Story = {
  args: {
    format: "ipv4_address",
    value: "192.168.0.1",
  },
  render: (args) => <StatefulValueInput {...args} format="ipv4_address" value="192.168.0.1" />,
};

export const MacAddress: Story = {
  args: {
    format: "mac_address",
    value: "00:0b:82:01:fc:42",
  },
  render: (args) => <StatefulValueInput {...args} format="mac_address" value="00:0b:82:01:fc:42" />,
};

export const Timestamp: Story = {
  args: {
    format: "unix_timespec",
    value: "2026-03-25T12:34:56.789",
  },
  render: (args) => <StatefulValueInput {...args} format="unix_timespec" value="2026-03-25T12:34:56.789" />,
};

export const Boolean: Story = {
  args: {
    format: "boolean",
    value: "true",
  },
  render: (args) => <StatefulValueInput {...args} format="boolean" value="true" />,
};