import { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { MessageGrid } from "@/features/analysis/components/message-grid";
import { sampleParsedCapture } from "@/features/analysis/components/story-data";

const meta = {
  title: "Analysis/MessageGrid",
  component: MessageGrid,
  args: {
    messages: sampleParsedCapture.messages,
    signalFormats: sampleParsedCapture.signalFormats,
    selectedMessageId: sampleParsedCapture.messages[0]?.id ?? null,
    onSelectMessage: () => {},
    quickFilter: "",
    signalColumns: ["ipv4.src", "udp.dst_port", "frame.timestamp"],
    hasMore: false,
    loadingMore: false,
  },
  parameters: {
    layout: "fullscreen",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof MessageGrid>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulMessageGrid(args: React.ComponentProps<typeof MessageGrid>) {
  const [selectedMessageId, setSelectedMessageId] = useState(args.selectedMessageId);
  return (
    <div className="h-[420px] w-full">
      <MessageGrid
        {...args}
        selectedMessageId={selectedMessageId}
        onSelectMessage={(message) => setSelectedMessageId(message.id)}
      />
    </div>
  );
}

export const Default: Story = {
  render: (args) => <StatefulMessageGrid {...args} />,
};