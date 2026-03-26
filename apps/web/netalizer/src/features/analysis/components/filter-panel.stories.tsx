import { useState } from "react";
import type { Meta, StoryObj } from "@storybook/react-vite";
import { FilterPanel } from "@/features/analysis/components/filter-panel";
import type { Filters } from "@/features/analysis/lib/analysis-filters";
import {
  createSampleFilters,
  sampleParsedCapture,
} from "@/features/analysis/components/story-data";

const meta = {
  title: "Analysis/FilterPanel",
  component: FilterPanel,
  args: {
    capture: sampleParsedCapture,
    filters: createSampleFilters(),
    filteredCount: 2,
    totalCount: 3,
    onFiltersChange: () => {},
  },
  tags: ["autodocs"],
} satisfies Meta<typeof FilterPanel>;

export default meta;

type Story = StoryObj<typeof meta>;

function StatefulFilterPanel(args: React.ComponentProps<typeof FilterPanel>) {
  const [filters, setFilters] = useState<Filters>(args.filters);

  return (
    <div className="h-[560px] w-[280px] overflow-hidden rounded-xl border border-border bg-card/30">
      <FilterPanel {...args} filters={filters} onFiltersChange={setFilters} />
    </div>
  );
}

export const Default: Story = {
  render: (args) => <StatefulFilterPanel {...args} />,
};