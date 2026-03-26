import {
	createExpressionModel,
	type ExpressionModel,
} from "@/features/analysis/lib/expression-builder";

export interface Filters {
	protocol: string | null;
	sources: Set<string>;
	destinations: Set<string>;
	quickFilter: string;
	expression: ExpressionModel;
}

export const EMPTY_FILTERS: Filters = {
	protocol: null,
	sources: new Set(),
	destinations: new Set(),
	quickFilter: "",
	expression: createExpressionModel(),
};