import type { Meta, StoryObj } from "@storybook/react-vite";
import { SavedFiltersPanel } from "@/features/analysis/components/expression-dialog/saved-filters-panel";
import { createSampleExpression } from "@/features/analysis/components/story-data";

const sampleExpression = createSampleExpression();

const meta = {
  title: "Analysis/Expression/SavedFiltersPanel",
  component: SavedFiltersPanel,
  args: {
    saveName: "UDP Requests",
    saveError: null,
    savedFilters: [
      {
        id: "filter-1",
        name: "UDP Requests",
        expression: sampleExpression,
        createdAt: "2026-03-25T12:34:56.000Z",
        updatedAt: "2026-03-25T12:34:56.000Z",
      },
      {
        id: "filter-2",
        name: "SOME/IP 0x1234",
        expression: {
          ...createSampleExpression(),
          mode: "manual",
          manualExpression: "someip.service_id == 0x1234",
        },
        createdAt: "2026-03-25T12:40:00.000Z",
        updatedAt: "2026-03-25T12:45:00.000Z",
      },
    ],
    onSaveNameChange: () => {},
    onSave: () => {},
    onLoad: () => {},
    onDelete: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof SavedFiltersPanel>;

export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: (args) => (
    <div className="w-[520px] rounded-xl border border-border bg-card/30 p-4">
      <SavedFiltersPanel {...args} />
    </div>
  ),
};

export const Empty: Story = {
  args: {
    savedFilters: [],
    saveName: "",
  },
  render: (args) => (
    <div className="w-[520px] rounded-xl border border-border bg-card/30 p-4">
      <SavedFiltersPanel {...args} />
    </div>
  ),
};