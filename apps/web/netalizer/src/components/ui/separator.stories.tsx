import type { Meta, StoryObj } from "@storybook/react-vite";
import { Separator } from "@/components/ui/separator";

const meta = {
  title: "Foundations/Separator",
  component: Separator,
  tags: ["autodocs"],
} satisfies Meta<typeof Separator>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Horizontal: Story = {
  render: () => (
    <div className="w-[360px] space-y-3 rounded-xl border border-border bg-card/30 p-4">
      <div className="text-sm">Top content</div>
      <Separator />
      <div className="text-sm text-muted-foreground">Bottom content</div>
    </div>
  ),
};

export const Vertical: Story = {
  render: () => (
    <div className="flex h-16 items-center gap-4 rounded-xl border border-border bg-card/30 p-4">
      <span>Messages</span>
      <Separator orientation="vertical" />
      <span className="text-muted-foreground">Signals</span>
    </div>
  ),
};