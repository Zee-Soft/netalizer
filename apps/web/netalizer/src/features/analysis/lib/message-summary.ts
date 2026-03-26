import type { ParsedMessage } from '@/features/analysis/types/analysis'

export function getMessageSummary(message: ParsedMessage): string {
	const signalCount = Object.keys(message.flattenedSignals ?? {}).length
	const label = signalCount === 1 ? 'signal' : 'signals'
	return `${message.protocol} · ${signalCount} ${label}`
}