import type { Meta, StoryObj } from "@storybook/react-vite";
import {
  Table,
  TableBody,
  TableCaption,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "@/components/ui/table";

const meta = {
  title: "Foundations/Table",
  component: Table,
  tags: ["autodocs"],
} satisfies Meta<typeof Table>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => (
    <div className="w-[640px] rounded-xl border border-border bg-card/30 p-4">
      <Table>
        <TableCaption>Recent captures in the current workspace.</TableCaption>
        <TableHeader>
          <TableRow>
            <TableHead>Name</TableHead>
            <TableHead>Protocol</TableHead>
            <TableHead>Messages</TableHead>
            <TableHead className="text-right">Size</TableHead>
          </TableRow>
        </TableHeader>
        <TableBody>
          <TableRow>
            <TableCell>dhcp.pcap</TableCell>
            <TableCell>UDP</TableCell>
            <TableCell>421</TableCell>
            <TableCell className="text-right">1.4 MB</TableCell>
          </TableRow>
          <TableRow>
            <TableCell>engine.mf4</TableCell>
            <TableCell>CAN</TableCell>
            <TableCell>2,104</TableCell>
            <TableCell className="text-right">32.8 MB</TableCell>
          </TableRow>
        </TableBody>
      </Table>
    </div>
  ),
};