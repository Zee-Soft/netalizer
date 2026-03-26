import { useEffect, useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { AnalysisWorkspace } from "@/features/analysis/components/analysis-workspace";
import { createSampleSession } from "@/features/analysis/components/story-data";
import { clearCaptureSession, saveCaptureSession } from "@/features/analysis/lib/parser-client";

const meta = {
  title: "Analysis/AnalysisWorkspace",
  component: AnalysisWorkspace,
  args: {
    view: "messages",
    dataSelectOpen: false,
  },
  parameters: {
    layout: "fullscreen",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof AnalysisWorkspace>;

export default meta;

type Story = StoryObj<typeof meta>;

function SeededWorkspace(args: React.ComponentProps<typeof AnalysisWorkspace>) {
  const [ready, setReady] = useState(false);

  useEffect(() => {
    saveCaptureSession(createSampleSession());
    setReady(true);
    return () => clearCaptureSession();
  }, []);

  if (!ready) {
    return null;
  }

  return <AnalysisWorkspace {...args} />;
}

export const Messages: Story = {
  args: {
    view: "messages",
  },
  render: (args) => <SeededWorkspace {...args} />,
};

export const Signals: Story = {
  args: {
    view: "signals",
  },
  render: (args) => <SeededWorkspace {...args} />,
};