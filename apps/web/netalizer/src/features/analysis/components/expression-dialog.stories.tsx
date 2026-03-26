import { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { ExpressionDialog } from "@/features/analysis/components/expression-dialog";
import { Button } from "@/components/ui/button";
import type { ExpressionModel } from "@/features/analysis/lib/expression-builder";
import {
  createSampleExpression,
  sampleParsedCapture,
} from "@/features/analysis/components/story-data";

const meta = {
  title: "Analysis/Expression/Dialog",
  component: ExpressionDialog,
  parameters: {
    layout: "centered",
  },
  args: {
    open: true,
    capture: sampleParsedCapture,
    expression: createSampleExpression(),
    expressionError: null,
    onValidateExpression: async () => {},
    onOpenChange: () => {},
    onApply: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof ExpressionDialog>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulExpressionDialog(
  args: React.ComponentProps<typeof ExpressionDialog>,
) {
  const [open, setOpen] = useState(args.open);
  const [expression, setExpression] = useState<ExpressionModel>(args.expression);

  return (
    <div className="p-4">
      <Button size="sm" variant="outline" onClick={() => setOpen(true)}>
        Open expression dialog
      </Button>
      <ExpressionDialog
        {...args}
        open={open}
        onOpenChange={setOpen}
        expression={expression}
        onApply={setExpression}
      />
    </div>
  );
}

export const BuilderMode: Story = {
  args: {
    expression: createSampleExpression(),
  },
  render: (args) => <StatefulExpressionDialog {...args} />,
};

export const ManualModeWithError: Story = {
  args: {
    expression: {
      ...createSampleExpression(),
      mode: "manual",
      manualExpression: "udp.dst_port == && someip.service_id == 0x1234",
    },
    expressionError: "Unexpected token '&&' after equality expression",
    onValidateExpression: async () => {
      throw new Error("Unexpected token '&&' after equality expression");
    },
  },
  render: (args) => <StatefulExpressionDialog {...args} />,
};