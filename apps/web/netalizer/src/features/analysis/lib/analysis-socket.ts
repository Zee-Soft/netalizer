import { buildCaptureAnalysisWebSocketUrl } from '@/features/analysis/lib/parser-client'
import { hydrateParsedMessages } from '@/features/analysis/lib/message-signals'
import type {
	ApiParsedMessage,
	ParsedMessage,
	ProtocolSummary,
	SignalValue,
} from '@/features/analysis/types/analysis'

export interface AnalysisSocketFilters {
	query?: string
	protocol?: string
	source?: string[]
	destination?: string[]
	expression?: string
	replayElapsedMs?: number
}

export interface AnalysisSocketSignalDefinition {
	signalId: string
	name: string
	valueExpression: string
	includeExpression: string
}

export interface AnalysisSocketSignalPoint {
	messageId: string
	index: number
	timestamp: string
	value: SignalValue
}

export interface AnalysisSocketSignalSeries {
	signalId: string
	name: string
	matchedCount: number
	points: AnalysisSocketSignalPoint[]
}

export interface AnalysisSocketBlockEvent {
	actionId?: string
	startRow: number
	endRow: number
	rows: ParsedMessage[]
	lastRow?: number
	protocols: ProtocolSummary[]
	totalMatching: number
}

export interface AnalysisSocketCachePurgedEvent {
	actionId?: string
	totalMatching: number
	protocols: ProtocolSummary[]
}

export interface AnalysisSocketTransactionEvent {
	/** Rows appended to the end of the dataset (Wireshark-style live tail). */
	add: ParsedMessage[]
	/** In-place row mutations applied via `getRowNode(id).setData(row)`. */
	update: ParsedMessage[]
	/** Ids of rows that have been removed. */
	remove: string[]
	/** Latest total matching count after applying the transaction. */
	totalMatching: number
	/** Set once the dataset is sealed (capture finished ingesting). */
	lastRow?: number
}

export interface AnalysisSocketSignalSeriesEvent {
	actionId?: string
	subscriptionId: string
	series: AnalysisSocketSignalSeries
}

export interface AnalysisSocketErrorEvent {
	actionId?: string
	scope: 'session' | 'messages' | 'signals'
	message: string
}

type AnalysisSocketServerMessageRaw =
	| {
		type: 'block'
		actionId?: string
		startRow: number
		endRow: number
		rows: ApiParsedMessage[]
		lastRow?: number
		protocols: ProtocolSummary[]
		totalMatching: number
	}
	| ({
		type: 'cachePurged'
	} & AnalysisSocketCachePurgedEvent)
	| {
		type: 'transaction'
		add?: ApiParsedMessage[]
		update?: ApiParsedMessage[]
		remove?: string[]
		totalMatching: number
		lastRow?: number
	}
	| ({ type: 'signalSeries' } & AnalysisSocketSignalSeriesEvent)
	| ({ type: 'error' } & AnalysisSocketErrorEvent)

export interface AnalysisSocketEventHandlers {
	onBlock?: (event: AnalysisSocketBlockEvent) => void
	onCachePurged?: (event: AnalysisSocketCachePurgedEvent) => void
	onTransaction?: (event: AnalysisSocketTransactionEvent) => void
	onSignalSeries?: (event: AnalysisSocketSignalSeriesEvent) => void
	onError?: (event: AnalysisSocketErrorEvent) => void
	onOpen?: () => void
	onClose?: () => void
}

type HandlerSet = Set<AnalysisSocketEventHandlers>

function createActionId() {
	if (typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function') {
		return crypto.randomUUID()
	}
	return `analysis-${Date.now()}-${Math.random().toString(16).slice(2)}`
}

function normalizeFilters(filters: AnalysisSocketFilters) {
	return {
		query: filters.query,
		protocol: filters.protocol,
		source: filters.source ?? [],
		destination: filters.destination ?? [],
		expression: filters.expression,
		replayElapsedMs: filters.replayElapsedMs,
	}
}

/**
 * Browser websocket client for the persisted analysis session.
 *
 * Backend owns the dataset (ag-grid Viewport / Server-Side Row Model
 * semantics): the client only emits user actions (set filters, declare the
 * current viewport, subscribe to signals) and applies pushed events
 * (`block`, `cachePurged`, `transaction`, `signalSeries`, `error`).
 */
export class AnalysisSocketClient {
	private readonly socket: WebSocket
	private readonly ready: Promise<void>
	private readonly outgoingQueue: string[] = []
	private isOpen = false
	private isDisposed = false
	private readonly subscribers: HandlerSet = new Set()

	constructor(captureId: string) {
		this.socket = new WebSocket(buildCaptureAnalysisWebSocketUrl(captureId))
		this.ready = new Promise<void>((resolve, reject) => {
			const handleOpen = () => {
				this.isOpen = true
				this.flushQueue()
				for (const handler of this.subscribers) handler.onOpen?.()
				resolve()
			}
			const handleError = () => reject(new Error('Analysis websocket connection failed'))

			this.socket.addEventListener('open', handleOpen, { once: true })
			this.socket.addEventListener('error', handleError, { once: true })
		})

		this.socket.addEventListener('message', (event) => {
			this.handleMessage(event.data)
		})

		this.socket.addEventListener('close', () => {
			this.isOpen = false
			for (const handler of this.subscribers) handler.onClose?.()
		})
	}

	subscribe(handlers: AnalysisSocketEventHandlers): () => void {
		this.subscribers.add(handlers)
		return () => {
			this.subscribers.delete(handlers)
		}
	}

	whenReady(): Promise<void> {
		return this.ready
	}

	setFilters(filters: AnalysisSocketFilters): string {
		return this.dispatch({
			type: 'setFilters',
			filters: normalizeFilters(filters),
		})
	}

	/**
	 * Declare the row range `[startRow, endRow)` the client is currently
	 * viewing. Mirrors ag-grid's Viewport / Server-Side Row Model semantics:
	 * the client owns the visible window, the server owns the data and pushes
	 * a `block` covering the requested viewport. Resolves with the matching
	 * `block` event so callers can await the response.
	 */
	setViewport(startRow: number, endRow: number): Promise<AnalysisSocketBlockEvent> {
		const actionId = createActionId()
		const payload = JSON.stringify({
			type: 'setViewport',
			actionId,
			startRow,
			endRow,
		})

		return new Promise<AnalysisSocketBlockEvent>((resolve, reject) => {
			const unsubscribe = this.subscribe({
				onBlock: (event) => {
					if (event.actionId !== actionId) return
					unsubscribe()
					resolve(event)
				},
				onError: (event) => {
					if (event.actionId !== actionId) return
					unsubscribe()
					reject(new Error(event.message))
				},
				onClose: () => {
					unsubscribe()
					reject(new Error('Analysis websocket closed before viewport resolved'))
				},
			})

			this.send(payload)
		})
	}

	subscribeSignals(
		subscriptionId: string,
		definitions: AnalysisSocketSignalDefinition[],
	): string {
		return this.dispatch({
			type: 'subscribeSignals',
			subscriptionId,
			definitions,
		})
	}

	unsubscribeSignals(subscriptionId: string): string {
		return this.dispatch({ type: 'unsubscribeSignals', subscriptionId })
	}

	evaluateSignalsOnce(
		definitions: AnalysisSocketSignalDefinition[],
	): Promise<AnalysisSocketSignalSeries[]> {
		if (definitions.length === 0) {
			return Promise.resolve([])
		}

		const subscriptionId = createActionId()
		const collected: AnalysisSocketSignalSeries[] = []
		const expected = definitions.length

		return new Promise<AnalysisSocketSignalSeries[]>((resolve, reject) => {
			const unsubscribe = this.subscribe({
				onSignalSeries: (event) => {
					if (event.subscriptionId !== subscriptionId) return
					collected.push(event.series)
					if (collected.length >= expected) {
						unsubscribe()
						this.unsubscribeSignals(subscriptionId)
						resolve(collected)
					}
				},
				onError: (event) => {
					if (event.scope !== 'signals') return
					unsubscribe()
					this.unsubscribeSignals(subscriptionId)
					reject(new Error(event.message))
				},
				onClose: () => {
					unsubscribe()
					reject(new Error('Analysis websocket closed before signals resolved'))
				},
			})

			this.subscribeSignals(subscriptionId, definitions)
		})
	}

	dispose() {
		if (this.isDisposed) return
		this.isDisposed = true
		try {
			this.socket.close()
		} catch {
			// ignore
		}
	}

	private dispatch(message: Record<string, unknown>): string {
		const actionId = createActionId()
		const payload = JSON.stringify({ ...message, actionId })
		this.send(payload)
		return actionId
	}

	private send(payload: string) {
		if (this.isDisposed) return
		if (this.isOpen) {
			try {
				this.socket.send(payload)
			} catch {
				this.outgoingQueue.push(payload)
			}
		} else {
			this.outgoingQueue.push(payload)
		}
	}

	private flushQueue() {
		while (this.outgoingQueue.length > 0) {
			const payload = this.outgoingQueue.shift()
			if (!payload) continue
			try {
				this.socket.send(payload)
			} catch {
				this.outgoingQueue.unshift(payload)
				return
			}
		}
	}

	private handleMessage(rawData: unknown) {
		if (typeof rawData !== 'string') return

		let message: AnalysisSocketServerMessageRaw
		try {
			message = JSON.parse(rawData) as AnalysisSocketServerMessageRaw
		} catch {
			return
		}

		switch (message.type) {
			case 'block': {
				const hydrated: AnalysisSocketBlockEvent = {
					actionId: message.actionId,
					startRow: message.startRow,
					endRow: message.endRow,
					rows: hydrateParsedMessages(message.rows),
					lastRow: message.lastRow,
					protocols: message.protocols,
					totalMatching: message.totalMatching,
				}
				for (const handler of this.subscribers) handler.onBlock?.(hydrated)
				return
			}
			case 'cachePurged':
				for (const handler of this.subscribers) handler.onCachePurged?.(message)
				return
			case 'transaction': {
				const hydrated: AnalysisSocketTransactionEvent = {
					add: hydrateParsedMessages(message.add ?? []),
					update: hydrateParsedMessages(message.update ?? []),
					remove: message.remove ?? [],
					totalMatching: message.totalMatching,
					lastRow: message.lastRow,
				}
				for (const handler of this.subscribers) handler.onTransaction?.(hydrated)
				return
			}
			case 'signalSeries':
				for (const handler of this.subscribers) handler.onSignalSeries?.(message)
				return
			case 'error':
				for (const handler of this.subscribers) handler.onError?.(message)
				return
		}
	}
}

export function createAnalysisSocketClient(captureId: string) {
	return new AnalysisSocketClient(captureId)
}
