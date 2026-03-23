import { createMockCapture } from '@/lib/mock-capture'
import type { ErrorResponse, ParsedCapture, ParsedMessage } from '@/types/analysis'

const STORAGE_KEY = 'netalizer.capture'
const DEFAULT_API_BASE_URL = 'http://127.0.0.1:9002'

function shouldUseMockCapture() {
	return import.meta.env.VITE_ENABLE_MOCK_CAPTURE === 'true'
}

async function parseViaApi(file: File, apiBaseUrl: string): Promise<ParsedCapture> {
	const formData = new FormData()
	formData.append('file', file)

	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/parse-capture`, {
		method: 'POST',
		body: formData,
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Parser request failed with status ${response.status}`)
	}

	return response.json() as Promise<ParsedCapture>
}

async function evaluateExpressionViaApi(
	expression: string,
	messages: ParsedMessage[],
	apiBaseUrl: string,
): Promise<{ matchedCount: number; matchingIds: string[] }> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/evaluate-expression`, {
		method: 'POST',
		headers: {
			'Content-Type': 'application/json',
		},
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

export async function parseCapture(file: File): Promise<ParsedCapture> {
	const apiBaseUrl = (import.meta.env.VITE_PARSER_API_URL as string | undefined) ?? DEFAULT_API_BASE_URL

	try {
		return await parseViaApi(file, apiBaseUrl)
	} catch (error) {
		if (shouldUseMockCapture()) {
			console.warn('Parser API unavailable, falling back to mock capture data.', error)
			return createMockCapture(file.name, file.size)
		}

		throw error
	}
}

export async function evaluateCaptureExpression(
	expression: string,
	messages: ParsedMessage[],
): Promise<{ matchedCount: number; matchingIds: string[] }> {
	const apiBaseUrl = (import.meta.env.VITE_PARSER_API_URL as string | undefined) ?? DEFAULT_API_BASE_URL
	return evaluateExpressionViaApi(expression, messages, apiBaseUrl)
}

export function saveCaptureSession(capture: ParsedCapture) {
	sessionStorage.setItem(STORAGE_KEY, JSON.stringify(capture))
}

export function loadCaptureSession(): ParsedCapture | null {
	const raw = sessionStorage.getItem(STORAGE_KEY)
	if (!raw) {
		return null
	}

	try {
		return JSON.parse(raw) as ParsedCapture
	} catch {
		sessionStorage.removeItem(STORAGE_KEY)
		return null
	}
}

export function clearCaptureSession() {
	sessionStorage.removeItem(STORAGE_KEY)
}
