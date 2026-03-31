import type { components } from '@/api/generated'

export type SignalValue = components['schemas']['SignalValueDto'] | null
export type ApiParsedMessage = components['schemas']['ParsedMessageDto']
export type ProtocolSummary = components['schemas']['ProtocolSummaryDto']
export type ParsedCapture = Omit<components['schemas']['ParsedCaptureDto'], 'messages'> & {
	signalFormats: Record<string, string>
	messages: ParsedMessage[]
}
export type ErrorResponse = components['schemas']['ErrorResponseDto']
export type HealthResponse = components['schemas']['HealthResponseDto']

export interface SignalNode {
	name: string
	path: string
	value?: SignalValue
	children: SignalNode[]
}

export type ParsedMessage = Omit<ApiParsedMessage, 'signalTree'> & {
	signalTree: SignalNode[]
	flattenedSignals: Record<string, SignalValue>
}

export interface CaptureRecord {
	id: string
	ownerSubject: string
	ownerDisplayName?: string | null
	fileName: string
	contentType?: string | null
	fileSize: number
	checksumSha256: string
	uploadedAt: string
	totalMessageCount: number
	decodedSectorCount: number
	effectivePermission: string
}

export interface ProtocolDatabaseRecord {
	id: string
	ownerSubject: string
	ownerDisplayName?: string | null
	name: string
	contentType?: string | null
	fileSize: number
	checksumSha256: string
	uploadedAt: string
}

export interface UploadProtocolDatabaseResponse {
	database: ProtocolDatabaseRecord
}

export interface MessagePageFilters {
	query?: string
	protocol?: string
	source?: string[]
	destination?: string[]
	expression?: string
}

export interface ParsedCaptureMessagesPage {
	captureId: string
	fileName: string
	fileSize: number
	ingestedAt: string
	totalMessages: number
	totalMatchingMessages: number
	totalSectors: number
	offset: number
	limit: number
	nextOffset?: number
	filters: MessagePageFilters
	protocols: ProtocolSummary[]
	signalFormats: Record<string, string>
	messages: ParsedMessage[]
}

export interface UploadCaptureResponse {
	capture: CaptureRecord
	firstPage: ParsedCaptureMessagesPage
}

export interface CaptureSession {
	capture: CaptureRecord
	page: ParsedCaptureMessagesPage
	mockCapture?: ParsedCapture
}
