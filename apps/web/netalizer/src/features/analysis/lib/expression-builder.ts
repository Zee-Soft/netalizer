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
	signalFormat?: string;
	operator: ExpressionBuilderOperator;
	value: string;
}

type TimestampSignalFormat =
	| "unix_timestamp"
	| "unix_timestamp_ms"
	| "unix_timestamp_us"
	| "unix_timestamp_ns"
	| "ntp_timestamp"
	| "unix_timespec";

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
	switch (clause.signalFormat) {
		case "boolean":
		case "tf":
			return buildBooleanClauseExpression(clause);
		case "ipv4_address":
			return buildIpv4ClauseExpression(clause);
		case "ipv6_address":
			return buildIpv6ClauseExpression(clause);
		case "mac_address":
			return buildMacClauseExpression(clause);
		case "hex":
		case "hex_decimal":
			return buildNumericLiteralClauseExpression(clause);
		case "unix_timestamp":
		case "unix_timestamp_ms":
		case "unix_timestamp_us":
		case "unix_timestamp_ns":
		case "ntp_timestamp":
		case "unix_timespec":
			return buildTimestampClauseExpression(clause, clause.signalFormat);
		default:
			return `${clause.signalPath.trim()} ${clause.operator} ${clause.value.trim()}`;
	}
}

function buildBooleanClauseExpression(
	clause: ExpressionBuilderClause,
): string | null {
	if (clause.operator !== "==" && clause.operator !== "!=") return null;

	const normalized = clause.value.trim().toLowerCase();
	if (normalized === "true") {
		return `${clause.signalPath.trim()} ${clause.operator} 1`;
	}
	if (normalized === "false") {
		return `${clause.signalPath.trim()} ${clause.operator} 0`;
	}

	return null;
}

function buildIpv4ClauseExpression(
	clause: ExpressionBuilderClause,
): string | null {
	const octets = parseIpv4Pattern(clause.value);
	if (!octets) return null;

	return buildMaskedClauseExpression(clause, octets, 8);
}

function buildIpv6ClauseExpression(
	clause: ExpressionBuilderClause,
): string | null {
	const segments = parseIpv6Pattern(clause.value);
	if (!segments) return null;

	return buildMaskedClauseExpression(clause, segments, 16);
}

function buildMacClauseExpression(
	clause: ExpressionBuilderClause,
): string | null {
	const bytes = parseMacPattern(clause.value);
	if (!bytes) return null;

	return buildMaskedClauseExpression(clause, bytes, 8);
}

function buildMaskedClauseExpression(
	clause: ExpressionBuilderClause,
	segments: Array<number | null>,
	segmentBits: number,
): string | null {
	if (clause.operator !== "==" && clause.operator !== "!=") return null;

	let mask = 0n;
	let expected = 0n;
	let specifiedSegments = 0;
	const segmentMask = (1n << BigInt(segmentBits)) - 1n;

	for (const [index, segment] of segments.entries()) {
		if (segment == null) continue;
		const shift = BigInt((segments.length - 1 - index) * segmentBits);
		mask |= segmentMask << shift;
		expected |= BigInt(segment) << shift;
		specifiedSegments += 1;
	}

	if (specifiedSegments === 0) {
		return clause.operator === "==" ? "1" : "0";
	}

	if (specifiedSegments === segments.length) {
		return `${clause.signalPath.trim()} ${clause.operator} ${formatMaskedLiteral(expected)}`;
	}

	return `((${clause.signalPath.trim()} & ${formatMaskedLiteral(mask)}) ${clause.operator} ${formatMaskedLiteral(expected)})`;
}

function formatMaskedLiteral(value: bigint): string {
	const maxSignedHexLiteral = (1n << 63n) - 1n;
	if (value >= 0n && value <= maxSignedHexLiteral) {
		return `0x${value.toString(16)}`;
	}

	return value.toString();
}

function parseIpv4Pattern(value: string): Array<number | null> | null {
	const parts = value
		.trim()
		.split(".")
		.map((part) => part.trim());

	if (parts.length !== 4) return null;

	const octets: Array<number | null> = [];
	for (const part of parts) {
		if (part === "" || part === "*") {
			octets.push(null);
			continue;
		}

		if (!/^\d+$/.test(part)) return null;
		const parsed = Number.parseInt(part, 10);
		if (parsed < 0 || parsed > 255) return null;
		octets.push(parsed);
	}

	return octets;
}

function parseMacPattern(value: string): Array<number | null> | null {
	const parts = value
		.trim()
		.split(":")
		.map((part) => part.trim().toLowerCase());

	if (parts.length !== 6) return null;

	const bytes: Array<number | null> = [];
	for (const part of parts) {
		if (part === "" || part === "*") {
			bytes.push(null);
			continue;
		}

		if (!/^[0-9a-f]{1,2}$/i.test(part)) return null;
		const parsed = Number.parseInt(part, 16);
		if (parsed < 0 || parsed > 0xff) return null;
		bytes.push(parsed);
	}

	return bytes;
}

function parseIpv6Pattern(value: string): Array<number | null> | null {
	const segments = value
		.trim()
		.split(":")
		.map((part) => part.trim().toLowerCase());

	if (segments.length !== 8) return null;

	const parts: Array<number | null> = [];
	for (const segment of segments) {
		if (segment === "" || segment === "*") {
			parts.push(null);
			continue;
		}

		if (!/^[0-9a-f]{1,4}$/i.test(segment)) return null;
		const parsed = Number.parseInt(segment, 16);
		if (parsed < 0 || parsed > 0xffff) return null;
		parts.push(parsed);
	}

	return parts;
}

function buildNumericLiteralClauseExpression(
	clause: ExpressionBuilderClause,
): string | null {
	const literal = normalizeNumericLiteral(clause.value);
	if (!literal) return null;
	return `${clause.signalPath.trim()} ${clause.operator} ${literal}`;
}

function normalizeNumericLiteral(value: string): string | null {
	const trimmed = value.trim().toLowerCase();
	if (!trimmed) return null;

	if (/^-?0x[0-9a-f]+$/i.test(trimmed)) return trimmed;
	if (/^-?0b[01]+$/i.test(trimmed)) return trimmed;
	if (/^-?0o[0-7]+$/i.test(trimmed)) return trimmed;
	if (/^-?\d+(\.\d+)?$/.test(trimmed)) return trimmed;

	return null;
}

function buildTimestampClauseExpression(
	clause: ExpressionBuilderClause,
	format: TimestampSignalFormat,
): string | null {
	const literal = timestampInputToLiteral(clause.value, format);
	if (!literal) return null;
	return `${clause.signalPath.trim()} ${clause.operator} ${literal}`;
}

function timestampInputToLiteral(
	value: string,
	format: TimestampSignalFormat,
): string | null {
	const millis = Date.parse(value.trim());
	if (!Number.isFinite(millis)) return null;

	switch (format) {
		case "unix_timestamp":
		case "ntp_timestamp":
		case "unix_timespec": {
			const seconds = millis / 1000;
			return seconds.toFixed(3).replace(/\.0+$/, "").replace(/(\.\d*?)0+$/, "$1");
		}
		case "unix_timestamp_ms":
			return `${Math.trunc(millis)}`;
		case "unix_timestamp_us":
			return `${Math.trunc(millis) * 1000}`;
		case "unix_timestamp_ns":
			return `${Math.trunc(millis) * 1000000}`;
	}

	return null;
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
