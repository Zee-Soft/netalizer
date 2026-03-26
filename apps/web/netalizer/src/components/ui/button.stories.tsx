import type { Meta, StoryObj } from "@storybook/react-vite";
import { Database, UploadCloud } from "lucide-react";
import { Button } from "@/components/ui/button";

const meta = {
  title: "Foundations/Button",
  component: Button,
  args: {
    children: "Action",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof Button>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {};

export const Variants: Story = {
  render: () => (
    <div className="flex flex-wrap gap-3">
      <Button>Default</Button>
      <Button variant="outline">Outline</Button>
      <Button variant="secondary">Secondary</Button>
      <Button variant="ghost">Ghost</Button>
      <Button variant="destructive">Destructive</Button>
      <Button variant="link">Link</Button>
    </div>
  ),
};

export const WithIcons: Story = {
  render: () => (
    <div className="flex flex-wrap gap-3">
      <Button>
        <UploadCloud />
        Upload Capture
      </Button>
      <Button variant="outline">
        <Database />
        Add DBC
      </Button>
      <Button size="icon-sm" aria-label="Upload">
        <UploadCloud />
      </Button>
    </div>
  ),
};