import { createMockCapture } from '@/features/analysis/lib/mock-capture'
import { getMessageSummary } from '@/features/analysis/lib/message-summary'
import { hydrateParsedMessages } from '@/features/analysis/lib/message-signals'
import type {
	CaptureSession,
	CaptureRecord,
	ErrorResponse,
	ParsedCapture,
	ParsedCaptureMessagesPage,
	ParsedMessage,
	ProtocolDatabaseRecord,
	SignalValue,
	UploadCaptureResponse,
	UploadProtocolDatabaseResponse,
} from '@/features/analysis/types/analysis'

interface PersistedSignalPoint {
	messageId: string
	index: number
	timestamp: string
	value: SignalValue
}

const STORAGE_KEY = 'netalizer.capture'
const DEFAULT_API_BASE_URL = 'http://127.0.0.1:9002'
const AUTH_TOKEN_STORAGE_KEY = 'netalizer.authToken'

function shouldUseMockCapture() {
	return import.meta.env.VITE_ENABLE_MOCK_CAPTURE === 'true'
}

function getApiBaseUrl() {
	return (import.meta.env.VITE_PARSER_API_URL as string | undefined) ?? DEFAULT_API_BASE_URL
}

function getAuthToken() {
	const envToken = import.meta.env.VITE_PARSER_BEARER_TOKEN as string | undefined
	if (envToken && envToken.trim()) {
		return envToken.trim()
	}

	if (typeof window === 'undefined') {
		return null
	}

	const sessionToken = sessionStorage.getItem(AUTH_TOKEN_STORAGE_KEY)
	return sessionToken && sessionToken.trim() ? sessionToken.trim() : null
}

function buildHeaders(contentType?: string) {
	const headers = new Headers()
	if (contentType) {
		headers.set('Content-Type', contentType)
	}
	const token = getAuthToken()
	if (token) {
		headers.set('Authorization', `Bearer ${token}`)
	}
	return headers
}

async function uploadViaApi(file: File, apiBaseUrl: string): Promise<UploadCaptureResponse> {
	const formData = new FormData()
	formData.append('file', file)

	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures`, {
		method: 'POST',
		headers: buildHeaders(),
		body: formData,
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Capture upload failed with status ${response.status}`)
	}

	return response.json() as Promise<UploadCaptureResponse>
}

async function uploadDatabaseViaApi(file: File, apiBaseUrl: string): Promise<UploadProtocolDatabaseResponse> {
	const formData = new FormData()
	formData.append('file', file)

	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/databases`, {
		method: 'POST',
		headers: buildHeaders(),
		body: formData,
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Database upload failed with status ${response.status}`)
	}

	return response.json() as Promise<UploadProtocolDatabaseResponse>
}

async function listDatabasesViaApi(apiBaseUrl: string): Promise<ProtocolDatabaseRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/databases`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Database list request failed with status ${response.status}`)
	}

	return response.json() as Promise<ProtocolDatabaseRecord[]>
}

async function listCapturesViaApi(apiBaseUrl: string): Promise<CaptureRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Capture list request failed with status ${response.status}`)
	}

	return response.json() as Promise<CaptureRecord[]>
}

async function deleteCaptureViaApi(captureId: string, apiBaseUrl: string): Promise<void> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures/${captureId}`, {
		method: 'DELETE',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Capture delete failed with status ${response.status}`)
	}
}

function normalizePage(page: ParsedCaptureMessagesPage): ParsedCaptureMessagesPage {
	const signalFormats = page.signalFormats ?? {}
	return {
		...page,
		signalFormats,
		messages: hydrateParsedMessages(page.messages),
	}
}

function normalizeCapture(capture: ParsedCapture): ParsedCapture {
	const signalFormats = capture.signalFormats ?? {}
	return {
		...capture,
		signalFormats,
		messages: hydrateParsedMessages(capture.messages),
	}
}

function normalizeSession(session: CaptureSession): CaptureSession {
	return {
		...session,
		page: normalizePage(session.page),
		mockCapture: session.mockCapture ? normalizeCapture(session.mockCapture) : undefined,
	}
}

async function fetchMessagesViaApi(
	captureId: string,
	params: { offset?: number; limit?: number; query?: string; protocol?: string },
	apiBaseUrl: string,
): Promise<ParsedCaptureMessagesPage> {
	const search = new URLSearchParams()
	if (params.offset != null) search.set('offset', String(params.offset))
	if (params.limit != null) search.set('limit', String(params.limit))
	if (params.query) search.set('query', params.query)
	if (params.protocol) search.set('protocol', params.protocol)

	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/captures/${captureId}/messages?${search.toString()}`,
		{
			method: 'GET',
			headers: buildHeaders(),
		},
	)

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Message page request failed with status ${response.status}`)
	}

	return normalizePage(await response.json() as ParsedCaptureMessagesPage)
}

async function evaluateExpressionViaApi(
	expression: string,
	messages: ParsedMessage[],
	apiBaseUrl: string,
): Promise<{ matchedCount: number; matchingIds: string[] }> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/evaluate-expression`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify({
			expression,
			messages: messages.map((message) => ({
				id: message.id,
				flattenedSignals: message.flattenedSignals,
			})),
		}),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Expression request failed with status ${response.status}`)
	}

	return response.json() as Promise<{ matchedCount: number; matchingIds: string[] }>
}

async function evaluateSignalViaApi(
	valueExpression: string,
	includeExpression: string,
	messages: ParsedMessage[],
	apiBaseUrl: string,
): Promise<{ matchedCount: number; points: Array<{ messageId: string; value: SignalValue }> }> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/evaluate-signal`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify({
			valueExpression,
			includeExpression,
			messages: messages.map((message) => ({
				id: message.id,
				flattenedSignals: message.flattenedSignals,
			})),
		}),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Signal request failed with status ${response.status}`)
	}

	return response.json() as Promise<{
		matchedCount: number
		points: Array<{ messageId: string; value: SignalValue }>
	}>
}

async function evaluatePersistedSignalViaApi(
	captureId: string,
	valueExpression: string,
	includeExpression: string,
	apiBaseUrl: string,
): Promise<{ matchedCount: number; points: PersistedSignalPoint[] }> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures/${captureId}/signals/evaluate`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify({
			valueExpression,
			includeExpression,
		}),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Persisted signal request failed with status ${response.status}`)
	}

	return response.json() as Promise<{ matchedCount: number; points: PersistedSignalPoint[] }>
}

function buildMockPage(capture: ParsedCapture, params?: { offset?: number; limit?: number; query?: string; protocol?: string }) {
	const offset = params?.offset ?? 0
	const limit = params?.limit ?? 100
	const query = params?.query?.trim().toLowerCase() ?? ''
	const protocol = params?.protocol?.trim().toUpperCase() ?? ''
	const matching = capture.messages.filter((message) => {
		if (protocol && message.protocol !== protocol) {
			return false
		}
		if (!query) {
			return true
		}
		if (
			message.id.toLowerCase().includes(query)
			|| message.protocol.toLowerCase().includes(query)
			|| getMessageSummary(message).toLowerCase().includes(query)
			|| message.rawHex.toLowerCase().includes(query)
		) {
			return true
		}
		return Object.entries(message.flattenedSignals).some(([key, value]) => {
			if (key.toLowerCase().includes(query)) return true
			return String(value ?? '').toLowerCase().includes(query)
		})
	})
	const messages = matching.slice(offset, offset + limit)

	return {
		captureId: capture.id,
		fileName: capture.fileName,
		fileSize: capture.fileSize,
		ingestedAt: capture.ingestedAt,
		totalMessages: capture.messages.length,
		totalMatchingMessages: matching.length,
		totalSectors: Math.ceil(capture.messages.length / 100),
		offset,
		limit,
		nextOffset: offset + messages.length < matching.length ? offset + messages.length : undefined,
		filters: {
			query: params?.query,
			protocol: params?.protocol,
		},
		protocols: capture.protocols,
		signalFormats: capture.signalFormats,
		messages,
	} satisfies ParsedCaptureMessagesPage
}

function buildMockSession(capture: ParsedCapture): CaptureSession {
	return {
		capture: {
			id: capture.id,
			ownerSubject: 'mock-user',
			ownerDisplayName: 'Mock User',
			fileName: capture.fileName,
			contentType: 'application/octet-stream',
			fileSize: capture.fileSize,
			checksumSha256: 'mock-checksum',
			uploadedAt: capture.ingestedAt,
			totalMessageCount: capture.messages.length,
			decodedSectorCount: Math.ceil(capture.messages.length / 100),
			effectivePermission: 'owner',
		},
		page: buildMockPage(capture),
		mockCapture: capture,
	}
}

export async function uploadCapture(file: File): Promise<CaptureSession> {
	const apiBaseUrl = getApiBaseUrl()

	try {
		const response = await uploadViaApi(file, apiBaseUrl)
		return {
			capture: response.capture,
			page: normalizePage(response.firstPage),
		}
	} catch (error) {
		if (shouldUseMockCapture()) {
			console.warn('Parser API unavailable, falling back to mock capture data.', error)
			return buildMockSession(createMockCapture(file.name, file.size))
		}

		throw error
	}
}

export async function listProtocolDatabases(): Promise<ProtocolDatabaseRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listDatabasesViaApi(apiBaseUrl)
}

export async function listCaptures(): Promise<CaptureRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listCapturesViaApi(apiBaseUrl)
}

export async function deleteCapture(captureId: string): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return deleteCaptureViaApi(captureId, apiBaseUrl)
}

export async function uploadProtocolDatabase(file: File): Promise<ProtocolDatabaseRecord> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await uploadDatabaseViaApi(file, apiBaseUrl)
	return response.database
}

export async function fetchCaptureMessages(
	captureId: string,
	params: { offset?: number; limit?: number; query?: string; protocol?: string },
): Promise<ParsedCaptureMessagesPage> {
	const apiBaseUrl = getApiBaseUrl()
	const session = loadCaptureSession()
	if (session?.mockCapture?.id === captureId) {
		return buildMockPage(session.mockCapture, params)
	}
	return fetchMessagesViaApi(captureId, params, apiBaseUrl)
}

export async function evaluateCaptureExpression(
	expression: string,
	messages: ParsedMessage[],
): Promise<{ matchedCount: number; matchingIds: string[] }> {
	const apiBaseUrl = getApiBaseUrl()
	return evaluateExpressionViaApi(expression, messages, apiBaseUrl)
}

export async function evaluateCaptureSignal(
	valueExpression: string,
	includeExpression: string,
	messages: ParsedMessage[],
): Promise<{ matchedCount: number; points: Array<{ messageId: string; value: SignalValue }> }> {
	const apiBaseUrl = getApiBaseUrl()
	return evaluateSignalViaApi(valueExpression, includeExpression, messages, apiBaseUrl)
}

export async function evaluatePersistedCaptureSignal(
	captureId: string,
	valueExpression: string,
	includeExpression: string,
): Promise<{ matchedCount: number; points: PersistedSignalPoint[] }> {
	const apiBaseUrl = getApiBaseUrl()
	return evaluatePersistedSignalViaApi(captureId, valueExpression, includeExpression, apiBaseUrl)
}

export function saveCaptureSession(capture: CaptureSession) {
	sessionStorage.setItem(STORAGE_KEY, JSON.stringify(normalizeSession(capture)))
}

export function loadCaptureSession(): CaptureSession | null {
	const raw = sessionStorage.getItem(STORAGE_KEY)
	if (!raw) {
		return null
	}

	try {
		return normalizeSession(JSON.parse(raw) as CaptureSession)
	} catch {
		sessionStorage.removeItem(STORAGE_KEY)
		return null
	}
}

export function saveAuthToken(token: string | null) {
	if (!token) {
		sessionStorage.removeItem(AUTH_TOKEN_STORAGE_KEY)
		return
	}
	sessionStorage.setItem(AUTH_TOKEN_STORAGE_KEY, token)
}

export function clearCaptureSession() {
	sessionStorage.removeItem(STORAGE_KEY)
}
