import type { components } from '@/api/generated'

type Schemas = components['schemas']

export type SignalValue = components['schemas']['SignalValueDto'] | null
export type ApiParsedMessage = components['schemas']['ParsedMessageDto']
export type ProtocolSummary = components['schemas']['ProtocolSummaryDto']
export type ParsedCapture = Omit<Schemas['ParsedCaptureDto'], 'messages' | 'signalFormats'> & {
	signalFormats: Record<string, string>
	messages: ParsedMessage[]
}
export type ErrorResponse = Schemas['ErrorResponseDto']
export type HealthResponse = Schemas['HealthResponseDto']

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

export type CaptureRecord = Schemas['CaptureRecordDto']

export type ProtocolDatabaseRecord = Schemas['ProtocolDatabaseRecordDto']

export type VehicleInstanceRecord = Schemas['VehicleInstanceRecordDto']

export type VehicleRecord = Omit<Schemas['VehicleRecordDto'], 'instances'> & {
	instances: VehicleInstanceRecord[]
}

export type FleetRecord = Omit<Schemas['FleetRecordDto'], 'vehicles'> & {
	vehicles: VehicleRecord[]
}

export type CreateFleetInput = Omit<Schemas['CreateFleetRequestDto'], 'description'> & {
	description?: string
}

export type CreateVehicleInput = Omit<Schemas['CreateVehicleRequestDto'], 'description'> & {
	description?: string
}

export type CreateVehicleInstanceInput = Omit<
	Schemas['CreateVehicleInstanceRequestDto'],
	'description'
> & {
	description?: string
}

export interface CaptureUploadOptions {
	vehicleInstanceId?: string | null
}

export interface ProtocolDatabaseUploadOptions {
	scopeKind?: 'user' | 'fleet' | 'vehicle' | 'vehicle_instance'
	fleetId?: string | null
	vehicleId?: string | null
	vehicleInstanceId?: string | null
}

export type UploadProtocolDatabaseResponse = Omit<Schemas['UploadProtocolDatabaseResponseDto'], 'database'> & {
	database: ProtocolDatabaseRecord
}

export type MessagePageFilters = Schemas['MessagePageFiltersDto']

export type ParsedCaptureMessagesPage = Omit<
	Schemas['ParsedCaptureMessagesPageDto'],
	'messages' | 'signalFormats' | 'filters'
> & {
	filters: MessagePageFilters
	signalFormats: Record<string, string>
	messages: ParsedMessage[]
}

export type UploadCaptureResponse = Omit<Schemas['UploadCaptureResponseDto'], 'capture' | 'firstPage'> & {
	capture: CaptureRecord
	firstPage: ParsedCaptureMessagesPage
}

export interface CaptureSession {
	capture: CaptureRecord
	page: ParsedCaptureMessagesPage
	mockCapture?: ParsedCapture
}
