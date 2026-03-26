import type { Meta, StoryObj } from "@storybook/react-vite";
import { Shield, Sparkles } from "lucide-react";
import { Badge } from "@/components/ui/badge";

const meta = {
  title: "Foundations/Badge",
  component: Badge,
  args: {
    children: "Owner",
    variant: "default",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof Badge>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Variants: Story = {
  render: (args) => (
    <div className="flex flex-wrap gap-3">
      <Badge {...args}>Default</Badge>
      <Badge variant="secondary">Secondary</Badge>
      <Badge variant="outline">Outline</Badge>
      <Badge variant="destructive">Destructive</Badge>
      <Badge variant="ghost">Ghost</Badge>
      <Badge variant="link">Link</Badge>
    </div>
  ),
};

export const WithIcons: Story = {
  render: () => (
    <div className="flex gap-3">
      <Badge><Shield /> Protected</Badge>
      <Badge variant="secondary"><Sparkles /> Preview</Badge>
    </div>
  ),
};