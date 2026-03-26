import { useEffect } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { SignalView } from "@/features/analysis/components/overview-charts";
import { sampleParsedCapture } from "@/features/analysis/components/story-data";

const meta = {
  title: "Analysis/OverviewCharts",
  component: SignalView,
  args: {
    messages: sampleParsedCapture.messages,
    selectedMessageId: sampleParsedCapture.messages[1]?.id ?? null,
    signalFormats: sampleParsedCapture.signalFormats,
  },
  parameters: {
    layout: "fullscreen",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof SignalView>;

export default meta;

type Story = StoryObj<typeof meta>;

function MockedSignalView(args: React.ComponentProps<typeof SignalView>) {
  useEffect(() => {
    const originalFetch = globalThis.fetch;
    localStorage.setItem(
      "netalizer.savedSignals",
      JSON.stringify([
        {
          id: "signal-1",
          name: "Destination Port",
          valueExpression: "udp.dst_port",
          includeExpression: "",
          createdAt: "2026-03-25T12:00:00.000Z",
          updatedAt: "2026-03-25T12:00:00.000Z",
        },
      ]),
    );
    globalThis.fetch = async (input, init) => {
      const url = typeof input === "string" ? input : input instanceof URL ? input.toString() : input.url;
      if (url.endsWith("/evaluate-signal") && init?.method === "POST") {
        return new Response(
          JSON.stringify({
            matchedCount: 3,
            points: args.messages.map((message) => ({
              messageId: message.id,
              value: typeof message.flattenedSignals["udp.dst_port"] === "number" ? message.flattenedSignals["udp.dst_port"] : null,
            })),
          }),
          { status: 200, headers: { "Content-Type": "application/json" } },
        );
      }
      return originalFetch(input, init);
    };

    return () => {
      globalThis.fetch = originalFetch;
      localStorage.removeItem("netalizer.savedSignals");
    };
  }, [args.messages]);

  return <div className="h-[720px] w-full overflow-hidden"><SignalView {...args} /></div>;
}

export const Default: Story = {
  render: (args) => <MockedSignalView {...args} />,
};