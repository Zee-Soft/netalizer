import type { Meta, StoryObj } from "@storybook/react-vite";
import { ScrollArea } from "@/components/ui/scroll-area";

const meta = {
  title: "Foundations/ScrollArea",
  component: ScrollArea,
  tags: ["autodocs"],
} satisfies Meta<typeof ScrollArea>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => (
    <div className="w-[320px] rounded-xl border border-border bg-card/30 p-3">
      <ScrollArea className="h-56 rounded-lg border border-border bg-background/40 p-3">
        <div className="space-y-2">
          {Array.from({ length: 24 }, (_, index) => (
            <div key={index} className="rounded border border-border bg-card/40 px-3 py-2 text-sm text-muted-foreground">
              Capture row {index + 1}
            </div>
          ))}
        </div>
      </ScrollArea>
    </div>
  ),
};