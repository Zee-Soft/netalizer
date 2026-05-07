import { createMockCapture } from '@/features/analysis/lib/mock-capture'
import { hydrateParsedMessages } from '@/features/analysis/lib/message-signals'
import type { operations } from '@/api/generated'
import type {
	AddTeamMemberInput,
	GrantScopedUserAccessInput,
	GrantScopedTeamAccessInput,
	ScopedUserAccessRecord,
	ScopedTeamAccessRecord,
	CaptureUploadOptions,
	CaptureSession,
	CaptureRecord,
	CreateTeamInput,
	CreateFleetInput,
	CreateVehicleInput,
	CreateVehicleInstanceInput,
	ErrorResponse,
	FleetRecord,
	ParsedCapture,
	ParsedCaptureMessagesPage,
	ParsedMessage,
	ProtocolDatabaseUploadOptions,
	ProtocolDatabaseRecord,
	SignalValue,
	TeamRecord,
	UploadCaptureResponse,
	UploadProtocolDatabaseResponse,
} from '@/features/analysis/types/analysis'

interface PersistedSignalPoint {
	messageId: string
	index: number
	timestamp: string
	value: SignalValue
}

type JsonResponse<
	TOperation extends { responses: Record<number, unknown> },
	TStatus extends keyof TOperation['responses'],
> = TOperation['responses'][TStatus] extends {
	content: { 'application/json': infer TBody }
}
	? TBody
	: never

type RawUploadCaptureApiResponse = JsonResponse<operations['upload_capture'], 201>
type UploadProtocolDatabaseApiResponse = JsonResponse<operations['upload_database'], 201>
type ListDatabasesApiResponse = JsonResponse<operations['list_databases'], 200>
type ListVehicleContextApiResponse = JsonResponse<operations['list_vehicle_context'], 200>
type CreateFleetApiResponse = JsonResponse<operations['create_fleet'], 201>
type CreateVehicleApiResponse = JsonResponse<operations['create_vehicle'], 201>
type CreateVehicleInstanceApiResponse = JsonResponse<operations['create_vehicle_instance'], 201>
type ListCapturesApiResponse = JsonResponse<operations['list_captures'], 200>
type ListCaptureMessagesApiResponse = JsonResponse<operations['list_capture_messages'], 200>
type EvaluateExpressionApiResponse = JsonResponse<operations['evaluate_expression'], 200>
type EvaluateSignalApiResponse = JsonResponse<operations['evaluate_signal'], 200>
type EvaluatePersistedSignalApiResponse = JsonResponse<operations['evaluate_capture_signal'], 200>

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

function normalizeVehicleRecord(vehicle: CreateVehicleApiResponse): CreateVehicleApiResponse & { instances: CreateVehicleInstanceApiResponse[] } {
	return {
		...vehicle,
		instances: vehicle.instances ?? [],
	}
}

function normalizeFleetRecord(
	fleet: CreateFleetApiResponse,
): FleetRecord {
	return {
		...fleet,
		vehicles: (fleet.vehicles ?? []).map(normalizeVehicleRecord),
	}
}

function normalizeFleetHierarchy(fleets: ListVehicleContextApiResponse): FleetRecord[] {
	return fleets.map(normalizeFleetRecord)
}

async function uploadViaApi(
	file: File,
	apiBaseUrl: string,
	options?: CaptureUploadOptions,
): Promise<UploadCaptureResponse> {
	const formData = new FormData()
	formData.append('file', file)
	if (options?.vehicleInstanceId) {
		formData.append('vehicleInstanceId', options.vehicleInstanceId)
	}

	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures`, {
		method: 'POST',
		headers: buildHeaders(),
		body: formData,
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Capture upload failed with status ${response.status}`)
	}

	const payload = await response.json() as RawUploadCaptureApiResponse
	return normalizeUploadCaptureResponse(payload)
}

async function uploadDatabaseViaApi(
	file: File,
	apiBaseUrl: string,
	options?: ProtocolDatabaseUploadOptions,
): Promise<UploadProtocolDatabaseResponse> {
	const formData = new FormData()
	formData.append('file', file)
	if (options?.scopeKind) formData.append('scopeKind', options.scopeKind)
	if (options?.fleetId) formData.append('fleetId', options.fleetId)
	if (options?.vehicleId) formData.append('vehicleId', options.vehicleId)
	if (options?.vehicleInstanceId) formData.append('vehicleInstanceId', options.vehicleInstanceId)

	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/databases`, {
		method: 'POST',
		headers: buildHeaders(),
		body: formData,
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Database upload failed with status ${response.status}`)
	}

	return response.json() as Promise<UploadProtocolDatabaseApiResponse>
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

	return response.json() as Promise<ListDatabasesApiResponse>
}

async function listVehicleContextViaApi(apiBaseUrl: string): Promise<FleetRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicle-context`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle context request failed with status ${response.status}`)
	}

	const fleets = await response.json() as ListVehicleContextApiResponse
	return normalizeFleetHierarchy(fleets)
}

async function createFleetViaApi(input: CreateFleetInput, apiBaseUrl: string): Promise<FleetRecord> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/fleets`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Fleet create failed with status ${response.status}`)
	}

	const fleet = await response.json() as CreateFleetApiResponse
	return normalizeFleetRecord(fleet)
}

async function createVehicleViaApi(input: CreateVehicleInput, apiBaseUrl: string): Promise<CreateVehicleApiResponse> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicles`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle create failed with status ${response.status}`)
	}

	return response.json() as Promise<CreateVehicleApiResponse>
}

async function createVehicleInstanceViaApi(
	input: CreateVehicleInstanceInput,
	apiBaseUrl: string,
): Promise<CreateVehicleInstanceApiResponse> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicle-instances`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle instance create failed with status ${response.status}`)
	}

	return response.json() as Promise<CreateVehicleInstanceApiResponse>
}

async function listTeamsViaApi(apiBaseUrl: string): Promise<TeamRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/teams`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Team list request failed with status ${response.status}`)
	}

	return response.json() as Promise<TeamRecord[]>
}

async function createTeamViaApi(input: CreateTeamInput, apiBaseUrl: string): Promise<TeamRecord> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/teams`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Team create failed with status ${response.status}`)
	}

	return response.json() as Promise<TeamRecord>
}

async function addTeamMemberViaApi(
	teamId: string,
	input: AddTeamMemberInput,
	apiBaseUrl: string,
): Promise<void> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/teams/${teamId}/members`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Add team member failed with status ${response.status}`)
	}
}

async function listFleetUserAccessViaApi(
	fleetId: string,
	apiBaseUrl: string,
): Promise<ScopedUserAccessRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/fleets/${fleetId}/users`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Fleet access request failed with status ${response.status}`)
	}

	return response.json() as Promise<ScopedUserAccessRecord[]>
}

async function grantFleetUserAccessViaApi(
	fleetId: string,
	input: GrantScopedUserAccessInput,
	apiBaseUrl: string,
): Promise<void> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/fleets/${fleetId}/users`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Fleet access grant failed with status ${response.status}`)
	}
}

async function listFleetTeamAccessViaApi(
	fleetId: string,
	apiBaseUrl: string,
): Promise<ScopedTeamAccessRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/fleets/${fleetId}/teams`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Fleet team access request failed with status ${response.status}`)
	}

	return response.json() as Promise<ScopedTeamAccessRecord[]>
}

async function grantFleetTeamAccessViaApi(
	fleetId: string,
	input: GrantScopedTeamAccessInput,
	apiBaseUrl: string,
): Promise<void> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/fleets/${fleetId}/teams`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Fleet team access grant failed with status ${response.status}`)
	}
}

async function listVehicleUserAccessViaApi(
	vehicleId: string,
	apiBaseUrl: string,
): Promise<ScopedUserAccessRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicles/${vehicleId}/users`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle access request failed with status ${response.status}`)
	}

	return response.json() as Promise<ScopedUserAccessRecord[]>
}

async function grantVehicleUserAccessViaApi(
	vehicleId: string,
	input: GrantScopedUserAccessInput,
	apiBaseUrl: string,
): Promise<void> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicles/${vehicleId}/users`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle access grant failed with status ${response.status}`)
	}
}

async function listVehicleTeamAccessViaApi(
	vehicleId: string,
	apiBaseUrl: string,
): Promise<ScopedTeamAccessRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicles/${vehicleId}/teams`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle team access request failed with status ${response.status}`)
	}

	return response.json() as Promise<ScopedTeamAccessRecord[]>
}

async function grantVehicleTeamAccessViaApi(
	vehicleId: string,
	input: GrantScopedTeamAccessInput,
	apiBaseUrl: string,
): Promise<void> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicles/${vehicleId}/teams`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle team access grant failed with status ${response.status}`)
	}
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

	return response.json() as Promise<ListCapturesApiResponse>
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

function normalizePage(
	page: ParsedCaptureMessagesPage | ListCaptureMessagesApiResponse,
): ParsedCaptureMessagesPage {
	const signalFormats = page.signalFormats ?? {}
	return {
		...page,
		signalFormats,
		messages: hydrateParsedMessages(page.messages),
	}
}

function normalizeUploadCaptureResponse(response: RawUploadCaptureApiResponse): UploadCaptureResponse {
	return {
		...response,
		firstPage: normalizePage(response.firstPage),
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
	params: {
		offset?: number
		limit?: number
		query?: string
		protocol?: string
		source?: string[]
		destination?: string[]
		expression?: string
	},
	apiBaseUrl: string,
): Promise<ParsedCaptureMessagesPage> {
	const search = new URLSearchParams()
	if (params.offset != null) search.set('offset', String(params.offset))
	if (params.limit != null) search.set('limit', String(params.limit))
	if (params.query) search.set('query', params.query)
	if (params.protocol) search.set('protocol', params.protocol)
	if (params.source && params.source.length > 0) search.set('source', params.source.join(','))
	if (params.destination && params.destination.length > 0) search.set('destination', params.destination.join(','))
	if (params.expression) search.set('expression', params.expression)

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

	return normalizePage(await response.json() as ListCaptureMessagesApiResponse)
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

	return response.json() as Promise<EvaluateExpressionApiResponse>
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

	return response.json() as Promise<EvaluateSignalApiResponse>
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

	return response.json() as Promise<EvaluatePersistedSignalApiResponse>
}

function buildMockPage(capture: ParsedCapture, params?: {
	offset?: number
	limit?: number
	query?: string
	protocol?: string
	source?: string[]
	destination?: string[]
	expression?: string
}) {
	const offset = params?.offset ?? 0
	const limit = params?.limit ?? 100
	const matching = capture.messages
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
			query: undefined,
			protocol: undefined,
			source: [],
			destination: [],
			expression: undefined,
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

export async function uploadCapture(file: File, options?: CaptureUploadOptions): Promise<CaptureSession> {
	const apiBaseUrl = getApiBaseUrl()

	try {
		const response = await uploadViaApi(file, apiBaseUrl, options)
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

export async function fetchProtocolDatabaseContent(databaseId: string): Promise<{ content: string; fileName: string }> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/databases/${encodeURIComponent(databaseId)}/content`,
		{ method: 'GET', headers: buildHeaders() },
	)
	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Protocol fetch failed with status ${response.status}`)
	}
	const disposition = response.headers.get('content-disposition') ?? ''
	const match = disposition.match(/filename="?([^";]+)"?/i)
	const fileName = match?.[1] ?? databaseId.replace(/^builtin:/, '')
	const content = await response.text()
	return { content, fileName }
}

export async function listVehicleContext(): Promise<FleetRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listVehicleContextViaApi(apiBaseUrl)
}

export async function createFleet(input: CreateFleetInput): Promise<FleetRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return createFleetViaApi(input, apiBaseUrl)
}

export async function createVehicle(input: CreateVehicleInput): Promise<CreateVehicleApiResponse> {
	const apiBaseUrl = getApiBaseUrl()
	return createVehicleViaApi(input, apiBaseUrl)
}

export async function createVehicleInstance(
	input: CreateVehicleInstanceInput,
): Promise<CreateVehicleInstanceApiResponse> {
	const apiBaseUrl = getApiBaseUrl()
	return createVehicleInstanceViaApi(input, apiBaseUrl)
}

export async function listTeams(): Promise<TeamRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listTeamsViaApi(apiBaseUrl)
}

export async function createTeam(input: CreateTeamInput): Promise<TeamRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return createTeamViaApi(input, apiBaseUrl)
}

export async function addTeamMember(teamId: string, input: AddTeamMemberInput): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return addTeamMemberViaApi(teamId, input, apiBaseUrl)
}

export async function listFleetUserAccess(fleetId: string): Promise<ScopedUserAccessRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listFleetUserAccessViaApi(fleetId, apiBaseUrl)
}

export async function grantFleetUserAccess(
	fleetId: string,
	input: GrantScopedUserAccessInput,
): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return grantFleetUserAccessViaApi(fleetId, input, apiBaseUrl)
}

export async function listFleetTeamAccess(fleetId: string): Promise<ScopedTeamAccessRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listFleetTeamAccessViaApi(fleetId, apiBaseUrl)
}

export async function grantFleetTeamAccess(
	fleetId: string,
	input: GrantScopedTeamAccessInput,
): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return grantFleetTeamAccessViaApi(fleetId, input, apiBaseUrl)
}

export async function listVehicleUserAccess(vehicleId: string): Promise<ScopedUserAccessRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listVehicleUserAccessViaApi(vehicleId, apiBaseUrl)
}

export async function grantVehicleUserAccess(
	vehicleId: string,
	input: GrantScopedUserAccessInput,
): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return grantVehicleUserAccessViaApi(vehicleId, input, apiBaseUrl)
}

export async function listVehicleTeamAccess(
	vehicleId: string,
): Promise<ScopedTeamAccessRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listVehicleTeamAccessViaApi(vehicleId, apiBaseUrl)
}

export async function grantVehicleTeamAccess(
	vehicleId: string,
	input: GrantScopedTeamAccessInput,
): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return grantVehicleTeamAccessViaApi(vehicleId, input, apiBaseUrl)
}

export async function listCaptures(): Promise<CaptureRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listCapturesViaApi(apiBaseUrl)
}

export async function deleteCapture(captureId: string): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return deleteCaptureViaApi(captureId, apiBaseUrl)
}

export async function uploadProtocolDatabase(
	file: File,
	options?: ProtocolDatabaseUploadOptions,
): Promise<ProtocolDatabaseRecord> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await uploadDatabaseViaApi(file, apiBaseUrl, options)
	return response.database
}

export async function fetchCaptureMessages(
	captureId: string,
	params: {
		offset?: number
		limit?: number
		query?: string
		protocol?: string
		source?: string[]
		destination?: string[]
		expression?: string
	},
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
