import {
	cloneExpressionModel,
	type ExpressionModel,
} from "@/features/analysis/lib/expression-builder";

const STORAGE_KEY = "netalizer.savedExpressionFilters";

export interface SavedExpressionFilter {
	id: string;
	name: string;
	expression: ExpressionModel;
	createdAt: string;
	updatedAt: string;
}

function canUseLocalStorage() {
	return typeof window !== "undefined" && typeof window.localStorage !== "undefined";
}

function nextSavedFilterId() {
	if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
		return crypto.randomUUID();
	}
	return `saved-filter-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

function normalizeSavedFilter(filter: SavedExpressionFilter): SavedExpressionFilter {
	return {
		...filter,
		expression: cloneExpressionModel(filter.expression),
	};
}

function readSavedFilters(): SavedExpressionFilter[] {
	if (!canUseLocalStorage()) {
		return [];
	}

	const raw = window.localStorage.getItem(STORAGE_KEY);
	if (!raw) {
		return [];
	}

	try {
		const parsed = JSON.parse(raw) as SavedExpressionFilter[];
		if (!Array.isArray(parsed)) {
			return [];
		}
		return parsed
			.filter((value) => value && typeof value.name === "string" && value.expression)
			.map(normalizeSavedFilter)
			.sort((left, right) => right.updatedAt.localeCompare(left.updatedAt));
	} catch {
		window.localStorage.removeItem(STORAGE_KEY);
		return [];
	}
}

function writeSavedFilters(filters: SavedExpressionFilter[]) {
	if (!canUseLocalStorage()) {
		return;
	}

	window.localStorage.setItem(STORAGE_KEY, JSON.stringify(filters));
}

export function listSavedExpressionFilters() {
	return readSavedFilters();
}

export function saveExpressionFilter(name: string, expression: ExpressionModel) {
	const trimmedName = name.trim();
	if (!trimmedName) {
		throw new Error("Filter name is required");
	}

	const now = new Date().toISOString();
	const current = readSavedFilters();
	const existing = current.find(
		(filter) => filter.name.toLowerCase() === trimmedName.toLowerCase(),
	);

	const saved: SavedExpressionFilter = existing
		? {
			...existing,
			name: trimmedName,
			expression: cloneExpressionModel(expression),
			updatedAt: now,
		}
		: {
			id: nextSavedFilterId(),
			name: trimmedName,
			expression: cloneExpressionModel(expression),
			createdAt: now,
			updatedAt: now,
		};

	const next = [
		saved,
		...current.filter((filter) => filter.id !== saved.id),
	].sort((left, right) => right.updatedAt.localeCompare(left.updatedAt));

	writeSavedFilters(next);
	return normalizeSavedFilter(saved);
}

export function deleteExpressionFilter(id: string) {
	const current = readSavedFilters();
	writeSavedFilters(current.filter((filter) => filter.id !== id));
}
