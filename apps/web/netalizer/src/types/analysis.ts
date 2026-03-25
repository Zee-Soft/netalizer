import type { components } from '@/api/generated'

export type SignalValue = components['schemas']['SignalValueDto'] | null
export type SignalNode = components['schemas']['SignalNodeDto']
export type ParsedMessage = components['schemas']['ParsedMessageDto']
export type ProtocolSummary = components['schemas']['ProtocolSummaryDto']
export type ParsedCapture = components['schemas']['ParsedCaptureDto']
export type ErrorResponse = components['schemas']['ErrorResponseDto']
export type HealthResponse = components['schemas']['HealthResponseDto']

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

export interface MessagePageFilters {
	query?: string
	protocol?: string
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
