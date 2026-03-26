import type { Meta, StoryObj } from "@storybook/react-vite";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Button } from "@/components/ui/button";

const meta = {
  title: "Foundations/Card",
  component: Card,
  tags: ["autodocs"],
} satisfies Meta<typeof Card>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => (
    <Card className="w-[360px] border border-border bg-card/80">
      <CardHeader>
        <CardTitle>Decode Setup</CardTitle>
        <CardDescription>
          Review the active data source and decoding databases.
        </CardDescription>
        <CardAction>
          <Button size="sm" variant="outline">Refresh</Button>
        </CardAction>
      </CardHeader>
      <CardContent>
        <div className="space-y-2 text-sm text-muted-foreground">
          <div>Capture: dhcp.pcap</div>
          <div>Databases: 3 loaded</div>
        </div>
      </CardContent>
      <CardFooter>
        <div className="text-xs text-muted-foreground">Last updated 2m ago</div>
      </CardFooter>
    </Card>
  ),
};