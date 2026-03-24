import type { components } from '@/api/generated'

export type SignalValue = components['schemas']['SignalValueDto'] | null
export type SignalNode = components['schemas']['SignalNodeDto']
export type ParsedMessage = components['schemas']['ParsedMessageDto']
export type ProtocolSummary = components['schemas']['ProtocolSummaryDto']
export type ParsedCapture = components['schemas']['ParsedCaptureDto']
export type ErrorResponse = components['schemas']['ErrorResponseDto']
export type HealthResponse = components['schemas']['HealthResponseDto']
