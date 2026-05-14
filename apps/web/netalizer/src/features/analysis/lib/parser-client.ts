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
	CreatePlatformInput,
	CreatePlatformVersionInput,
	ErrorResponse,
	FleetRecord,
	GlobalProtocolRecord,
	ParsedCapture,
	ParsedCaptureMessagesPage,
	ParsedMessage,
	ProtocolDatabaseUploadOptions,
	ProtocolDatabaseRecord,
	PlatformRecord,
	PlatformVersionRecord,
	SignalValue,
	TeamRecord,
	UploadCaptureResponse,
	UploadProtocolDatabaseResponse,
	VehicleContext,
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
type CreatePlatformApiResponse = JsonResponse<operations['create_vehicle_platform'], 201>
type ListPlatformVersionsApiResponse = JsonResponse<operations['list_platform_versions'], 200>
type CreatePlatformVersionApiResponse = JsonResponse<operations['create_platform_version'], 201>
type GetLatestPlatformVersionApiResponse = JsonResponse<operations['get_latest_platform_version'], 200>
type ListGlobalProtocolsApiResponse = JsonResponse<operations['list_global_protocols'], 200>
type UploadGlobalProtocolApiResponse = JsonResponse<operations['upload_global_protocol'], 201>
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

export function getParserApiBaseUrl() {
	return getApiBaseUrl()
}

export function getParserAuthToken() {
	return getAuthToken()
}

export function buildCaptureAnalysisWebSocketUrl(captureId: string) {
	const url = new URL(getApiBaseUrl())
	url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:'
	url.pathname = `${url.pathname.replace(/\/$/, '')}/captures/${encodeURIComponent(captureId)}/analysis/ws`
	url.search = ''

	const token = getAuthToken()
	if (token) {
		url.searchParams.set('accessToken', token)
	}

	return url.toString()
}

/**
 * Live frame as published by the server's `/devices/:device_id/live/ws`
 * endpoint, which fans out ANDF Frame envelopes received from the
 * Netalizer Device agent over NATS.
 *
 * The payload is best-effort decoded — `can` is populated for CAN frames,
 * Ethernet bodies stay raw in `bodyHex` until DBC integration ships.
 */
export interface LiveDeviceFrame {
	deviceId: string
	kind: string
	iface: string
	timestampSecs: number
	timestampNanos: number
	network: number
	frameType: number
	bodyHex: string
	can?: {
		arbId: number
		extended: boolean
		error: boolean
		remote: boolean
		fd: boolean
		received: boolean
		brs: boolean
		esi: boolean
		dataHex: string
	}
}

export interface LiveDeviceInterface {
	kind: string
	iface: string
	network?: number
	lastSeen: string
	frameCount: number
}

/** Live status snapshot for a device — populated when the device's agent
 *  has been heard on NATS since the server started. */
export interface LiveDeviceState {
	lastSeen: string
	agentVersion?: string
	interfaces: LiveDeviceInterface[]
}

/** Persistent device record. `id` is the server-assigned UUID; `agentId`
 *  is the stable identifier the device's agent publishes under. */
export interface DeviceRecord {
	id: string
	agentId: string
	name: string
	description?: string
	vehicleId?: string
	vehicleName?: string
	fleetId?: string
	fleetName?: string
	createdAt: string
	updatedAt: string
	live?: LiveDeviceState
}

interface RawLiveDeviceFrame {
	device_id: string
	kind: string
	iface: string
	timestamp_secs: number
	timestamp_nanos: number
	network: number
	frame_type: number
	body_hex: string
	can?: {
		arb_id: number
		extended: boolean
		error: boolean
		remote: boolean
		fd: boolean
		received: boolean
		brs: boolean
		esi: boolean
		data_hex: string
	}
}

interface RawLiveDeviceInterface {
	kind: string
	iface: string
	network?: number
	lastSeen: string
	frameCount: number
}

interface RawLiveDeviceState {
	lastSeen: string
	agentVersion?: string
	interfaces: RawLiveDeviceInterface[]
}

interface RawDeviceRecord {
	id: string
	agentId: string
	name: string
	description?: string
	vehicleId?: string
	vehicleName?: string
	fleetId?: string
	fleetName?: string
	createdAt: string
	updatedAt: string
	live?: RawLiveDeviceState
}

function normalizeDeviceRecord(raw: RawDeviceRecord): DeviceRecord {
	return {
		id: raw.id,
		agentId: raw.agentId,
		name: raw.name,
		description: raw.description,
		vehicleId: raw.vehicleId,
		vehicleName: raw.vehicleName,
		fleetId: raw.fleetId,
		fleetName: raw.fleetName,
		createdAt: raw.createdAt,
		updatedAt: raw.updatedAt,
		live: raw.live
			? {
				lastSeen: raw.live.lastSeen,
				agentVersion: raw.live.agentVersion,
				interfaces: raw.live.interfaces.map((iface) => ({
					kind: iface.kind,
					iface: iface.iface,
					network: iface.network,
					lastSeen: iface.lastSeen,
					frameCount: iface.frameCount,
				})),
			}
			: undefined,
	}
}

function normalizeLiveDeviceFrame(raw: RawLiveDeviceFrame): LiveDeviceFrame {
	return {
		deviceId: raw.device_id,
		kind: raw.kind,
		iface: raw.iface,
		timestampSecs: raw.timestamp_secs,
		timestampNanos: raw.timestamp_nanos,
		network: raw.network,
		frameType: raw.frame_type,
		bodyHex: raw.body_hex,
		can: raw.can
			? {
				arbId: raw.can.arb_id,
				extended: raw.can.extended,
				error: raw.can.error,
				remote: raw.can.remote,
				fd: raw.can.fd,
				received: raw.can.received,
				brs: raw.can.brs,
				esi: raw.can.esi,
				dataHex: raw.can.data_hex,
			}
			: undefined,
	}
}

export interface CreateDeviceRequest {
	agentId: string
	name: string
	description?: string
	vehicleId?: string
}

export interface UpdateDeviceRequest {
	name: string
	description?: string
}

/** Fetch all persistent devices visible to the current user, with the
 *  most recent live status merged in when available. */
export async function listDevices(): Promise<DeviceRecord[]> {
	const response = await fetch(`${getApiBaseUrl()}/devices`, {
		method: 'GET',
		headers: buildHeaders(),
	})
	if (!response.ok) {
		throw new Error(`Failed to list devices: ${response.status} ${response.statusText}`)
	}
	const raw = (await response.json()) as RawDeviceRecord[]
	return raw.map(normalizeDeviceRecord)
}

/** Fetch a single device by its server-assigned UUID. */
export async function getDevice(deviceId: string): Promise<DeviceRecord> {
	const response = await fetch(
		`${getApiBaseUrl()}/devices/${encodeURIComponent(deviceId)}`,
		{ method: 'GET', headers: buildHeaders() },
	)
	if (!response.ok) {
		throw new Error(`Failed to load device: ${response.status} ${response.statusText}`)
	}
	return normalizeDeviceRecord((await response.json()) as RawDeviceRecord)
}

/** Register a new device. `agentId` must be globally unique and match the
 *  identifier the device's agent publishes on NATS. */
export async function createDevice(request: CreateDeviceRequest): Promise<DeviceRecord> {
	const response = await fetch(`${getApiBaseUrl()}/devices`, {
		method: 'POST',
		headers: { ...buildHeaders(), 'content-type': 'application/json' },
		body: JSON.stringify(request),
	})
	if (!response.ok) {
		throw new Error(`Failed to create device: ${response.status} ${response.statusText}`)
	}
	return normalizeDeviceRecord((await response.json()) as RawDeviceRecord)
}

/** Update a device's display metadata (name + description). Use
 *  {@link assignDeviceToVehicle} to change vehicle assignment. */
export async function updateDevice(
	deviceId: string,
	request: UpdateDeviceRequest,
): Promise<DeviceRecord> {
	const response = await fetch(
		`${getApiBaseUrl()}/devices/${encodeURIComponent(deviceId)}`,
		{
			method: 'PUT',
			headers: { ...buildHeaders(), 'content-type': 'application/json' },
			body: JSON.stringify(request),
		},
	)
	if (!response.ok) {
		throw new Error(`Failed to update device: ${response.status} ${response.statusText}`)
	}
	return normalizeDeviceRecord((await response.json()) as RawDeviceRecord)
}

/** Assign the device to a vehicle, or pass `null` to remove the
 *  assignment. Caller must have write access on the target vehicle. */
export async function assignDeviceToVehicle(
	deviceId: string,
	vehicleId: string | null,
): Promise<DeviceRecord> {
	const response = await fetch(
		`${getApiBaseUrl()}/devices/${encodeURIComponent(deviceId)}/vehicle`,
		{
			method: 'PUT',
			headers: { ...buildHeaders(), 'content-type': 'application/json' },
			body: JSON.stringify({ vehicleId }),
		},
	)
	if (!response.ok) {
		throw new Error(`Failed to assign device: ${response.status} ${response.statusText}`)
	}
	return normalizeDeviceRecord((await response.json()) as RawDeviceRecord)
}

/** Permanently remove a device record. Live frames continue to be
 *  observed but will be unattributed until re-registered. */
export async function deleteDevice(deviceId: string): Promise<void> {
	const response = await fetch(
		`${getApiBaseUrl()}/devices/${encodeURIComponent(deviceId)}`,
		{ method: 'DELETE', headers: buildHeaders() },
	)
	if (!response.ok) {
		throw new Error(`Failed to delete device: ${response.status} ${response.statusText}`)
	}
}

/**
 * Build the WebSocket URL for streaming live frames from one device.
 *
 * `interfaces` is an optional filter of `<kind>:<iface>` pairs (e.g.
 * `[['can', 'can0'], ['eth', 'eth0']]`); when omitted the client receives
 * every interface on the device.
 */
export function buildLiveDeviceWebSocketUrl(
	deviceId: string,
	interfaces?: ReadonlyArray<readonly [string, string]>,
) {
	const url = new URL(getApiBaseUrl())
	url.protocol = url.protocol === 'https:' ? 'wss:' : 'ws:'
	url.pathname = `${url.pathname.replace(/\/$/, '')}/devices/${encodeURIComponent(deviceId)}/live/ws`
	url.search = ''

	if (interfaces && interfaces.length > 0) {
		url.searchParams.set(
			'interfaces',
			interfaces.map(([kind, iface]) => `${kind}:${iface}`).join(','),
		)
	}
	const token = getAuthToken()
	if (token) {
		url.searchParams.set('accessToken', token)
	}
	return url.toString()
}

/**
 * Open a WebSocket subscription to live frames from one device. Returns a
 * disposer that closes the socket.
 */
export function subscribeLiveDeviceFrames(
	deviceId: string,
	options: {
		interfaces?: ReadonlyArray<readonly [string, string]>
		onFrame: (frame: LiveDeviceFrame) => void
		onError?: (error: Event | Error) => void
		onClose?: () => void
	},
): () => void {
	const url = buildLiveDeviceWebSocketUrl(deviceId, options.interfaces)
	const socket = new WebSocket(url)
	socket.onmessage = (event) => {
		if (typeof event.data !== 'string') return
		try {
			const raw = JSON.parse(event.data) as RawLiveDeviceFrame
			options.onFrame(normalizeLiveDeviceFrame(raw))
		} catch (err) {
			options.onError?.(err instanceof Error ? err : new Error(String(err)))
		}
	}
	socket.onerror = (event) => options.onError?.(event)
	socket.onclose = () => options.onClose?.()

	return () => {
		if (
			socket.readyState === WebSocket.OPEN ||
			socket.readyState === WebSocket.CONNECTING
		) {
			socket.close()
		}
	}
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

function normalizeFleetRecord(
	fleet: CreateFleetApiResponse,
): FleetRecord {
	return {
		...fleet,
		vehicles: fleet.vehicles ?? [],
	}
}

function normalizeVehicleContext(payload: ListVehicleContextApiResponse): VehicleContext {
	return {
		fleets: (payload.fleets ?? []).map(normalizeFleetRecord),
		platforms: payload.platforms ?? [],
	}
}

async function uploadViaApi(
	file: File,
	apiBaseUrl: string,
	options?: CaptureUploadOptions,
): Promise<UploadCaptureResponse> {
	const formData = new FormData()
	formData.append('file', file)
	if (options?.vehicleId) {
		formData.append('vehicleId', options.vehicleId)
	}
	if (options?.kind) {
		formData.append('kind', options.kind)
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
	if (options?.platformId) formData.append('platformId', options.platformId)
	if (options?.platformVersionId) formData.append('platformVersionId', options.platformVersionId)
	if (options?.name && options.name.trim().length > 0) {
		formData.append('name', options.name.trim())
	}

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

async function listVehicleContextViaApi(apiBaseUrl: string): Promise<VehicleContext> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/vehicle-context`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Vehicle context request failed with status ${response.status}`)
	}

	const payload = await response.json() as ListVehicleContextApiResponse
	return normalizeVehicleContext(payload)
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

async function createVehiclePlatformViaApi(
	input: CreatePlatformInput,
	apiBaseUrl: string,
): Promise<CreatePlatformApiResponse> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/platforms`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify(input),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Platform create failed with status ${response.status}`)
	}

	return response.json() as Promise<CreatePlatformApiResponse>
}

async function listPlatformVersionsViaApi(
	platformId: string,
	apiBaseUrl: string,
): Promise<PlatformVersionRecord[]> {
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/platforms/${platformId}/versions`,
		{ method: 'GET', headers: buildHeaders() },
	)

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Platform versions request failed with status ${response.status}`)
	}

	return response.json() as Promise<ListPlatformVersionsApiResponse>
}

async function createPlatformVersionViaApi(
	platformId: string,
	input: CreatePlatformVersionInput,
	apiBaseUrl: string,
): Promise<PlatformVersionRecord> {
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/platforms/${platformId}/versions`,
		{
			method: 'POST',
			headers: buildHeaders('application/json'),
			body: JSON.stringify(input),
		},
	)

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Platform version create failed with status ${response.status}`)
	}

	return response.json() as Promise<CreatePlatformVersionApiResponse>
}

async function getLatestPlatformVersionViaApi(
	platformId: string,
	apiBaseUrl: string,
): Promise<PlatformVersionRecord> {
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/platforms/${platformId}/versions/latest`,
		{ method: 'GET', headers: buildHeaders() },
	)

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Latest platform version request failed with status ${response.status}`)
	}

	return response.json() as Promise<GetLatestPlatformVersionApiResponse>
}

async function listGlobalProtocolsViaApi(apiBaseUrl: string): Promise<GlobalProtocolRecord[]> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/global-protocols`, {
		method: 'GET',
		headers: buildHeaders(),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Global protocols request failed with status ${response.status}`)
	}

	return response.json() as Promise<ListGlobalProtocolsApiResponse>
}

async function uploadGlobalProtocolViaApi(
	file: File,
	apiBaseUrl: string,
	options?: { name?: string; slug?: string },
): Promise<GlobalProtocolRecord> {
	const formData = new FormData()
	formData.append('file', file)
	if (options?.name) formData.append('name', options.name)
	if (options?.slug) formData.append('slug', options.slug)

	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/global-protocols`, {
		method: 'POST',
		headers: buildHeaders(),
		body: formData,
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Global protocol upload failed with status ${response.status}`)
	}

	const payload = await response.json() as UploadGlobalProtocolApiResponse
	return payload.protocol
}

async function updateGlobalProtocolViaApi(
	protocolId: string,
	file: File,
	apiBaseUrl: string,
	options?: { name?: string; slug?: string },
): Promise<GlobalProtocolRecord> {
	const formData = new FormData()
	formData.append('file', file)
	if (options?.name) formData.append('name', options.name)
	if (options?.slug) formData.append('slug', options.slug)

	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/global-protocols/${encodeURIComponent(protocolId)}`,
		{
			method: 'PUT',
			headers: buildHeaders(),
			body: formData,
		},
	)

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Global protocol update failed with status ${response.status}`)
	}

	const payload = await response.json() as UploadGlobalProtocolApiResponse
	return payload.protocol
}

async function deleteGlobalProtocolViaApi(protocolId: string, apiBaseUrl: string): Promise<void> {
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/global-protocols/${encodeURIComponent(protocolId)}`,
		{ method: 'DELETE', headers: buildHeaders() },
	)

	if (!response.ok && response.status !== 204) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Global protocol delete failed with status ${response.status}`)
	}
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

async function assignCaptureViaApi(
	captureId: string,
	vehicleId: string | null,
	apiBaseUrl: string,
): Promise<CaptureRecord> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures/${captureId}`, {
		method: 'PATCH',
		headers: buildHeaders('application/json'),
		body: JSON.stringify({ vehicleId }),
	})

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Capture update failed with status ${response.status}`)
	}

	return response.json() as Promise<CaptureRecord>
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
		replayElapsedMs?: number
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
	if (params.replayElapsedMs != null) search.set('replayElapsedMs', String(params.replayElapsedMs))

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
	replayElapsedMs: number | undefined,
	apiBaseUrl: string,
): Promise<{ matchedCount: number; points: PersistedSignalPoint[] }> {
	const response = await fetch(`${apiBaseUrl.replace(/\/$/, '')}/captures/${captureId}/signals/evaluate`, {
		method: 'POST',
		headers: buildHeaders('application/json'),
		body: JSON.stringify({
			valueExpression,
			includeExpression,
			replayElapsedMs,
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
			captureKind: 'message',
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

export async function listVehicleContext(): Promise<VehicleContext> {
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

export async function createPlatform(
	input: CreatePlatformInput,
): Promise<PlatformRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return createVehiclePlatformViaApi(input, apiBaseUrl)
}

export async function listPlatformVersions(platformId: string): Promise<PlatformVersionRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listPlatformVersionsViaApi(platformId, apiBaseUrl)
}

export async function createPlatformVersion(
	platformId: string,
	input: CreatePlatformVersionInput,
): Promise<PlatformVersionRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return createPlatformVersionViaApi(platformId, input, apiBaseUrl)
}

export async function duplicatePlatformVersion(
	platformId: string,
	versionId: string,
	input: CreatePlatformVersionInput = {},
): Promise<PlatformVersionRecord> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/platforms/${encodeURIComponent(platformId)}/versions/${encodeURIComponent(versionId)}/duplicate`,
		{
			method: 'POST',
			headers: buildHeaders('application/json'),
			body: JSON.stringify(input),
		},
	)
	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(
			maybeJson?.error ?? `Platform version duplicate failed with status ${response.status}`,
		)
	}
	return response.json() as Promise<PlatformVersionRecord>
}

export async function updatePlatformVersion(
	platformId: string,
	versionId: string,
	input: { label?: string; notes?: string },
): Promise<PlatformVersionRecord> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/platforms/${encodeURIComponent(platformId)}/versions/${encodeURIComponent(versionId)}`,
		{
			method: 'PATCH',
			headers: buildHeaders('application/json'),
			body: JSON.stringify(input),
		},
	)
	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(
			maybeJson?.error ?? `Platform version update failed with status ${response.status}`,
		)
	}
	return response.json() as Promise<PlatformVersionRecord>
}

export async function getLatestPlatformVersion(platformId: string): Promise<PlatformVersionRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return getLatestPlatformVersionViaApi(platformId, apiBaseUrl)
}

export async function listGlobalProtocols(): Promise<GlobalProtocolRecord[]> {
	const apiBaseUrl = getApiBaseUrl()
	return listGlobalProtocolsViaApi(apiBaseUrl)
}

export async function uploadGlobalProtocol(
	file: File,
	options?: { name?: string; slug?: string },
): Promise<GlobalProtocolRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return uploadGlobalProtocolViaApi(file, apiBaseUrl, options)
}

export async function updateGlobalProtocol(
	protocolId: string,
	file: File,
	options?: { name?: string; slug?: string },
): Promise<GlobalProtocolRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return updateGlobalProtocolViaApi(protocolId, file, apiBaseUrl, options)
}

export async function deleteGlobalProtocol(protocolId: string): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	return deleteGlobalProtocolViaApi(protocolId, apiBaseUrl)
}

export async function deleteProtocolDatabase(databaseId: string): Promise<void> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/databases/${encodeURIComponent(databaseId)}`,
		{ method: 'DELETE', headers: buildHeaders() },
	)
	if (!response.ok && response.status !== 204) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Protocol delete failed with status ${response.status}`)
	}
}

export async function fetchGlobalProtocolContent(
	protocolId: string,
): Promise<{ content: string; fileName: string }> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/global-protocols/${encodeURIComponent(protocolId)}/content`,
		{ method: 'GET', headers: buildHeaders() },
	)
	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Global protocol fetch failed with status ${response.status}`)
	}
	const disposition = response.headers.get('content-disposition') ?? ''
	const match = disposition.match(/filename="?([^";]+)"?/i)
	const fileName = match?.[1] ?? protocolId.replace(/^builtin:/, '')
	const content = await response.text()
	return { content, fileName }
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

export async function assignCapture(
	captureId: string,
	vehicleId: string | null,
): Promise<CaptureRecord> {
	const apiBaseUrl = getApiBaseUrl()
	return assignCaptureViaApi(captureId, vehicleId, apiBaseUrl)
}

export async function uploadProtocolDatabase(
	file: File,
	options?: ProtocolDatabaseUploadOptions,
): Promise<ProtocolDatabaseRecord> {
	const apiBaseUrl = getApiBaseUrl()
	const response = await uploadDatabaseViaApi(file, apiBaseUrl, options)
	return response.database
}

export async function updateProtocolDatabase(
	databaseId: string,
	file: File,
	options?: ProtocolDatabaseUploadOptions,
): Promise<ProtocolDatabaseRecord> {
	const apiBaseUrl = getApiBaseUrl()
	const formData = new FormData()
	formData.append('file', file)
	if (options?.platformId) formData.append('platformId', options.platformId)
	if (options?.platformVersionId) formData.append('platformVersionId', options.platformVersionId)
	if (options?.name && options.name.trim().length > 0) {
		formData.append('name', options.name.trim())
	}

	const response = await fetch(
		`${apiBaseUrl.replace(/\/$/, '')}/databases/${encodeURIComponent(databaseId)}`,
		{
			method: 'PUT',
			headers: buildHeaders(),
			body: formData,
		},
	)

	if (!response.ok) {
		const maybeJson = (await response.json().catch(() => null)) as ErrorResponse | null
		throw new Error(maybeJson?.error ?? `Protocol update failed with status ${response.status}`)
	}

	const payload = await response.json() as UploadProtocolDatabaseApiResponse
	return payload.database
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
		replayElapsedMs?: number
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
	replayElapsedMs?: number,
): Promise<{ matchedCount: number; points: PersistedSignalPoint[] }> {
	const apiBaseUrl = getApiBaseUrl()
	return evaluatePersistedSignalViaApi(
		captureId,
		valueExpression,
		includeExpression,
		replayElapsedMs,
		apiBaseUrl,
	)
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
