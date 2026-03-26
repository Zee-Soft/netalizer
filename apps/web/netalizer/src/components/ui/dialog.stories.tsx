import type { Meta, StoryObj } from "@storybook/react-vite";
import {
  Dialog,
  DialogBody,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogPopup,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";

const meta = {
  title: "Foundations/Dialog",
  component: Dialog,
  parameters: {
    layout: "fullscreen",
  },
  tags: ["autodocs"],
} satisfies Meta<typeof Dialog>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => (
    <Dialog>
      <DialogTrigger render={<Button>Open Dialog</Button>} />
      <DialogPopup>
        <DialogHeader>
          <DialogTitle>Upload New Data</DialogTitle>
          <DialogDescription>
            Add a capture without leaving the current analysis view.
          </DialogDescription>
        </DialogHeader>
        <DialogBody>
          <div className="rounded-xl border border-border bg-background/60 p-4 text-sm text-muted-foreground">
            Modal body content goes here.
          </div>
        </DialogBody>
        <DialogFooter>
          <Button variant="outline">Cancel</Button>
          <Button>Continue</Button>
        </DialogFooter>
      </DialogPopup>
    </Dialog>
  ),
};