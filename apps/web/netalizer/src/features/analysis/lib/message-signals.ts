import type { ApiParsedMessage, ParsedMessage, SignalNode, SignalValue } from '@/features/analysis/types/analysis'

function normalizeSignalNodes(nodes: SignalNode[]): SignalNode[] {
	return nodes.map((node) => ({
		name: node.name,
		path: node.path,
		value: node.value,
		children: normalizeSignalNodes(node.children ?? []),
	}))
}

export function flattenSignalTree(nodes: SignalNode[]): Record<string, SignalValue> {
	const flattened: Record<string, SignalValue> = {}

	function visit(currentNodes: SignalNode[]) {
		for (const node of currentNodes) {
			if (node.value !== undefined) {
				flattened[node.path] = node.value ?? null
			}
			if (node.children.length > 0) {
				visit(node.children)
			}
		}
	}

	visit(nodes)
	return flattened
}

export function hydrateParsedMessage(
	message: ApiParsedMessage | ParsedMessage,
): ParsedMessage {
	const signalTree = normalizeSignalNodes(message.signalTree as SignalNode[])
	const flattenedSignals = 'flattenedSignals' in message && message.flattenedSignals
		? message.flattenedSignals
		: flattenSignalTree(signalTree)

	return {
		...message,
		signalTree,
		flattenedSignals,
	}
}

export function hydrateParsedMessages(
	messages: Array<ApiParsedMessage | ParsedMessage>,
): ParsedMessage[] {
	return messages.map((message) => hydrateParsedMessage(message))
}