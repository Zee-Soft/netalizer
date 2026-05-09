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

export type PlatformRecord = Schemas['VehiclePlatformRecordDto']

export type PlatformVersionRecord = Schemas['VehiclePlatformVersionRecordDto']

export type GlobalProtocolRecord = Schemas['GlobalProtocolRecordDto']

export type VehicleRecord = Schemas['VehicleRecordDto']

export type FleetRecord = Omit<Schemas['FleetRecordDto'], 'vehicles'> & {
	vehicles: VehicleRecord[]
}

export type VehicleContext = {
	fleets: FleetRecord[]
	platforms: PlatformRecord[]
}

export interface AccessPolicy {
	canView: boolean
	canCreate: boolean
	canEdit: boolean
	canDelete: boolean
}

export interface ScopedUserAccessRecord {
	subject: string
	email?: string | null
	preferredUsername?: string | null
	displayName?: string | null
	permissions: AccessPolicy
	grantedAt: string
}

export interface GrantScopedUserAccessInput {
	subject: string
	email?: string
	preferredUsername?: string
	displayName?: string
	permissions: AccessPolicy
}

export type TeamRole = Schemas['GroupRoleDto']

export interface TeamMemberRecord {
	subject: string
	email?: string | null
	preferredUsername?: string | null
	displayName?: string | null
	role: TeamRole
}

export interface TeamRecord {
	id: string
	name: string
	slug: string
	description?: string | null
	membershipRole: TeamRole
	members: TeamMemberRecord[]
	createdAt: string
}

export interface ScopedTeamAccessRecord {
	id: string
	name: string
	slug: string
	description?: string | null
	permissions: AccessPolicy
	grantedAt: string
}

export interface GrantScopedTeamAccessInput {
	teamId: string
	permissions: AccessPolicy
}

export type CreateTeamInput = Omit<Schemas['CreateTeamRequestDto'], 'description' | 'slug'> & {
	description?: string
	slug?: string
}

export interface AddTeamMemberInput {
	subject: string
	email?: string
	preferredUsername?: string
	displayName?: string
	role: TeamRole
}

export type CreateFleetInput = Omit<Schemas['CreateFleetRequestDto'], 'description'> & {
	description?: string
}

export type CreateVehicleInput = Omit<Schemas['CreateVehicleRequestDto'], 'description'> & {
	description?: string
}

export type CreatePlatformInput = Omit<
	Schemas['CreatePlatformRequestDto'],
	'description'
> & {
	description?: string
}

export type CreatePlatformVersionInput = Schemas['CreatePlatformVersionRequestDto']

export interface CaptureUploadOptions {
	vehicleId?: string | null
	kind?: CaptureKind
}

export type CaptureKind = 'message' | 'signal'

export interface ProtocolDatabaseUploadOptions {
	platformId: string
	platformVersionId?: string | null
	name?: string | null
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
