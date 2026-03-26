import { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { ExpressionBuilderEditor } from "@/features/analysis/components/expression-dialog/expression-builder-editor";
import {
  createSampleExpression,
  sampleParsedCapture,
} from "@/features/analysis/components/story-data";

const baseExpression = createSampleExpression();

const meta = {
  title: "Analysis/Expression/BuilderEditor",
  component: ExpressionBuilderEditor,
  args: {
    builder: baseExpression.builder,
    signals: [
      { path: "udp.dst_port", count: 3, sample: "30490", format: "decimal", protocol: "udp" },
      { path: "udp.src_port", count: 3, sample: "68", format: "decimal", protocol: "udp" },
      { path: "ipv4.src", count: 3, sample: "192.168.0.1", format: "ipv4_address", protocol: "ipv4" },
      { path: "ipv4.dst", count: 3, sample: "192.168.0.10", format: "ipv4_address", protocol: "ipv4" },
      { path: "someip.service_id", count: 2, sample: "0x1234", format: "hex", protocol: "someip" },
      { path: "eth.source", count: 3, sample: "00:0b:82:01:fc:42", format: "mac_address", protocol: "eth" },
    ],
    signalFormats: sampleParsedCapture.signalFormats,
    onChange: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof ExpressionBuilderEditor>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulBuilderEditor(
  args: React.ComponentProps<typeof ExpressionBuilderEditor>,
) {
  const [builder, setBuilder] = useState(args.builder);

  return (
    <div className="w-[820px] rounded-xl border border-border bg-card/30 p-4">
      <ExpressionBuilderEditor {...args} builder={builder} onChange={setBuilder} />
    </div>
  );
}

export const Default: Story = {
  render: (args) => <StatefulBuilderEditor {...args} />,
};