import { useMemo, useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { ManualExpressionEditor } from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import { collectSignals } from "@/features/analysis/components/expression-dialog/signal-catalog";
import { sampleParsedCapture } from "@/features/analysis/components/story-data";

const meta = {
  title: "Analysis/Expression/ManualExpressionEditor",
  component: ManualExpressionEditor,
  args: {
    value: "udp.dst_port == 30490 && someip.service_id == 0x1234",
    signals: collectSignals(sampleParsedCapture),
    onChange: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof ManualExpressionEditor>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulManualExpressionEditor(
  args: React.ComponentProps<typeof ManualExpressionEditor>,
) {
  const [value, setValue] = useState(args.value);
  const signals = useMemo(() => args.signals, [args.signals]);

  return (
    <div className="w-[820px] rounded-xl border border-border bg-card/30 p-4">
      <ManualExpressionEditor
        {...args}
        value={value}
        signals={signals}
        onChange={setValue}
      />
    </div>
  );
}

export const Default: Story = {
  render: (args) => <StatefulManualExpressionEditor {...args} />,
};

export const Empty: Story = {
  args: {
    value: "",
  },
  render: (args) => <StatefulManualExpressionEditor {...args} />,
};

export const AutocompleteSeed: Story = {
  args: {
    value: "udp.",
  },
  render: (args) => <StatefulManualExpressionEditor {...args} />,
};