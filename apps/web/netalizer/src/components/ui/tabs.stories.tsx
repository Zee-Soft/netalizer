import type { Meta, StoryObj } from "@storybook/react-vite";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";

const meta = {
  title: "Foundations/Tabs",
  component: Tabs,
  tags: ["autodocs"],
} satisfies Meta<typeof Tabs>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => (
    <Tabs defaultValue="messages" className="w-[420px]">
      <TabsList>
        <TabsTrigger value="messages">Messages</TabsTrigger>
        <TabsTrigger value="signals">Signals</TabsTrigger>
        <TabsTrigger value="databases">Databases</TabsTrigger>
      </TabsList>
      <TabsContent value="messages" className="rounded-lg border border-border bg-card/50 p-4">
        Message browsing workspace.
      </TabsContent>
      <TabsContent value="signals" className="rounded-lg border border-border bg-card/50 p-4">
        Signal exploration workspace.
      </TabsContent>
      <TabsContent value="databases" className="rounded-lg border border-border bg-card/50 p-4">
        Database management workspace.
      </TabsContent>
    </Tabs>
  ),
};

export const LineVariant: Story = {
  render: () => (
    <Tabs defaultValue="messages" className="w-[420px]">
      <TabsList variant="line">
        <TabsTrigger value="messages">Messages</TabsTrigger>
        <TabsTrigger value="signals">Signals</TabsTrigger>
        <TabsTrigger value="databases">Databases</TabsTrigger>
      </TabsList>
      <TabsContent value="messages" className="pt-3">Messages</TabsContent>
      <TabsContent value="signals" className="pt-3">Signals</TabsContent>
      <TabsContent value="databases" className="pt-3">Databases</TabsContent>
    </Tabs>
  ),
};