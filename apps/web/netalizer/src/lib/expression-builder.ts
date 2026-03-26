export type ExpressionBuilderGroupMode = "all" | "any";

export type ExpressionBuilderOperator =
	| "=="
	| "!="
	| ">"
	| ">="
	| "<"
	| "<=";

export interface ExpressionBuilderClause {
	id: string;
	signalPath: string;
	operator: ExpressionBuilderOperator;
	value: string;
}

export interface ExpressionBuilderGroup {
	id: string;
	mode: ExpressionBuilderGroupMode;
	negated: boolean;
	clauses: ExpressionBuilderClause[];
}

export interface ExpressionBuilderTarget {
	groupId: string;
	clauseId: string;
}

export interface ExpressionBuilderState {
	groups: ExpressionBuilderGroup[];
	activeTarget: ExpressionBuilderTarget | null;
}

export type ExpressionEditorMode = "builder" | "manual";

export interface ExpressionModel {
	mode: ExpressionEditorMode;
	manualExpression: string;
	builder: ExpressionBuilderState;
}

let expressionBuilderIdCounter = 0;

function nextExpressionBuilderId(prefix: string): string {
	expressionBuilderIdCounter += 1;
	return `${prefix}-${expressionBuilderIdCounter}`;
}

export function createExpressionBuilderClause(): ExpressionBuilderClause {
	return {
		id: nextExpressionBuilderId("clause"),
		signalPath: "",
		operator: "==",
		value: "",
	};
}

export function createExpressionBuilderGroup(): ExpressionBuilderGroup {
	return {
		id: nextExpressionBuilderId("group"),
		mode: "all",
		negated: false,
		clauses: [createExpressionBuilderClause()],
	};
}

export function createExpressionBuilderState(): ExpressionBuilderState {
	return {
		groups: [createExpressionBuilderGroup()],
		activeTarget: null,
	};
}

export function createExpressionModel(): ExpressionModel {
	return {
		mode: "builder",
		manualExpression: "",
		builder: createExpressionBuilderState(),
	};
}

export function cloneExpressionModel(model: ExpressionModel): ExpressionModel {
	const groupIdMap = new Map<string, string>();
	const clauseIdMap = new Map<string, string>();

	const groups = model.builder.groups.map((group) => {
		const nextGroupId = nextExpressionBuilderId("group");
		groupIdMap.set(group.id, nextGroupId);

		const clauses = group.clauses.map((clause) => {
			const nextClauseId = nextExpressionBuilderId("clause");
			clauseIdMap.set(clause.id, nextClauseId);
			return {
				...clause,
				id: nextClauseId,
			};
		});

		return {
			...group,
			id: nextGroupId,
			clauses,
		};
	});

	const activeTarget = model.builder.activeTarget
		? {
			groupId:
				groupIdMap.get(model.builder.activeTarget.groupId)
				?? model.builder.activeTarget.groupId,
			clauseId:
				clauseIdMap.get(model.builder.activeTarget.clauseId)
				?? model.builder.activeTarget.clauseId,
		}
		: null;

	return {
		...model,
		builder: {
			groups,
			activeTarget,
		},
	};
}

export function buildClauseExpression(
	clause: ExpressionBuilderClause,
): string | null {
	if (!clause.signalPath.trim() || !clause.value.trim()) return null;
	return `${clause.signalPath.trim()} ${clause.operator} ${clause.value.trim()}`;
}

export function buildGroupExpression(
	group: ExpressionBuilderGroup,
): string | null {
	const parts = group.clauses
		.map(buildClauseExpression)
		.filter((value): value is string => value !== null);

	if (parts.length === 0) return null;

	const joiner = group.mode === "all" ? " && " : " || ";
	const body = parts.length === 1 ? parts[0] : `(${parts.join(joiner)})`;
	return group.negated ? `!(${body})` : body;
}

export function buildExpressionBuilderExpression(
	state: ExpressionBuilderState,
): string {
	return state.groups
		.map(buildGroupExpression)
		.filter((value): value is string => value !== null)
		.join(" && ");
}

export function getExpressionModelExpression(model: ExpressionModel): string {
	return model.mode === "builder"
		? buildExpressionBuilderExpression(model.builder)
		: model.manualExpression;
}

export function setExpressionModelMode(
	model: ExpressionModel,
	mode: ExpressionEditorMode,
): ExpressionModel {
	return {
		...model,
		mode,
	};
}

export function updateManualExpression(
	model: ExpressionModel,
	manualExpression: string,
): ExpressionModel {
	return {
		...model,
		mode: "manual",
		manualExpression,
	};
}

export function replaceExpressionBuilder(
	model: ExpressionModel,
	builder: ExpressionBuilderState,
): ExpressionModel {
	return {
		...model,
		builder,
	};
}

export function setExpressionBuilderActiveTarget(
	state: ExpressionBuilderState,
	target: ExpressionBuilderTarget | null,
): ExpressionBuilderState {
	return {
		...state,
		activeTarget: target,
	};
}

export function updateExpressionBuilderGroup(
	state: ExpressionBuilderState,
	groupId: string,
	updater: (group: ExpressionBuilderGroup) => ExpressionBuilderGroup,
): ExpressionBuilderState {
	return {
		...state,
		groups: state.groups.map((group) =>
			group.id === groupId ? updater(group) : group,
		),
	};
}

export function updateExpressionBuilderClause(
	state: ExpressionBuilderState,
	groupId: string,
	clauseId: string,
	patch: Partial<ExpressionBuilderClause>,
): ExpressionBuilderState {
	return updateExpressionBuilderGroup(state, groupId, (group) => ({
		...group,
		clauses: group.clauses.map((clause) =>
			clause.id === clauseId ? { ...clause, ...patch } : clause,
		),
	}));
}

export function addExpressionBuilderClause(
	state: ExpressionBuilderState,
	groupId: string,
): ExpressionBuilderState {
	return updateExpressionBuilderGroup(state, groupId, (group) => ({
		...group,
		clauses: [...group.clauses, createExpressionBuilderClause()],
	}));
}

export function removeExpressionBuilderClause(
	state: ExpressionBuilderState,
	groupId: string,
	clauseId: string,
): ExpressionBuilderState {
	const nextState = updateExpressionBuilderGroup(state, groupId, (group) => {
		const clauses = group.clauses.filter((clause) => clause.id !== clauseId);
		return {
			...group,
			clauses: clauses.length > 0 ? clauses : [createExpressionBuilderClause()],
		};
	});

	if (
		nextState.activeTarget?.groupId === groupId &&
		nextState.activeTarget.clauseId === clauseId
	) {
		return setExpressionBuilderActiveTarget(nextState, null);
	}

	return nextState;
}

export function addExpressionBuilderGroup(
	state: ExpressionBuilderState,
): ExpressionBuilderState {
	const nextGroup = createExpressionBuilderGroup();
	return {
		groups: [...state.groups, nextGroup],
		activeTarget: {
			groupId: nextGroup.id,
			clauseId: nextGroup.clauses[0].id,
		},
	};
}

export function removeExpressionBuilderGroup(
	state: ExpressionBuilderState,
	groupId: string,
): ExpressionBuilderState {
	const groups =
		state.groups.length === 1
			? [createExpressionBuilderGroup()]
			: state.groups.filter((group) => group.id !== groupId);

	return {
		groups,
		activeTarget:
			state.activeTarget?.groupId === groupId ? null : state.activeTarget,
	};
}

export function clearExpressionBuilder(): ExpressionBuilderState {
	return createExpressionBuilderState();
}
