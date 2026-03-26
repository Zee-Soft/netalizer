function formatIpv4(value: number): string {
	const normalized = Math.trunc(value);
	if (!Number.isFinite(normalized) || normalized < 0 || normalized > 0xffffffff) {
		return `${value}`;
	}

	const uint32 = normalized >>> 0;
	return [
		(uint32 >>> 24) & 0xff,
		(uint32 >>> 16) & 0xff,
		(uint32 >>> 8) & 0xff,
		uint32 & 0xff,
	].join(".");
}

function formatMac(value: number): string {
	const normalized = Math.trunc(value);
	if (!Number.isFinite(normalized) || normalized < 0 || normalized > 0xffffffffffff) {
		return `${value}`;
	}

	const mac = BigInt(normalized);
	const parts: string[] = [];
	for (let shift = 40n; shift >= 0n; shift -= 8n) {
		parts.push(Number((mac >> shift) & 0xffn).toString(16).padStart(2, "0"));
	}
	return parts.join(":");
}

function formatIpv6(value: string): string | null {
	try {
		const normalized = BigInt(value);
		if (normalized < 0n || normalized > ((1n << 128n) - 1n)) {
			return null;
		}

		const parts: string[] = [];
		for (let shift = 112n; shift >= 0n; shift -= 16n) {
			parts.push(((normalized >> shift) & 0xffffn).toString(16));
		}
		return parts.join(":");
	} catch {
		return null;
	}
}

function formatTimestamp(value: number, divisor: number): string {
	const ms = Math.trunc(value / divisor);
	return new Date(ms).toISOString();
}

function formatUnixTimespec(
	path: string | undefined,
	signals: Record<string, unknown> | null | undefined,
): string | null {
	if (!path || !signals) return null;

	const seconds = signals[`${path}.seconds`];
	const nanoseconds = signals[`${path}.nanoseconds`];
	if (typeof seconds !== "number" || typeof nanoseconds !== "number") {
		return null;
	}

	if (!Number.isFinite(seconds) || !Number.isFinite(nanoseconds)) {
		return null;
	}

	const wholeSeconds = Math.trunc(seconds);
	const fractionalNanoseconds = Math.trunc(nanoseconds);
	if (fractionalNanoseconds < 0 || fractionalNanoseconds >= 1_000_000_000) {
		return null;
	}

	const millis = wholeSeconds * 1000 + Math.trunc(fractionalNanoseconds / 1_000_000);
	const iso = new Date(millis).toISOString();
	const dotIndex = iso.indexOf(".");
	if (dotIndex === -1) {
		return iso.replace("Z", `.${fractionalNanoseconds.toString().padStart(9, "0")}Z`);
	}

	return `${iso.slice(0, dotIndex)}.${fractionalNanoseconds.toString().padStart(9, "0")}Z`;
}

function formatByType(
	value: number,
	format: string,
	path?: string,
	signals?: Record<string, unknown> | null,
): string | null {
	switch (format) {
		case "boolean":
		case "tf":
			return Math.trunc(value) === 0 ? "false" : "true";
		case "ipv4_address":
			return formatIpv4(value);
		case "mac_address":
			return formatMac(value);
		case "unix_timespec":
			return formatUnixTimespec(path, signals);
		case "unix_timestamp":
			return formatTimestamp(value, 0.001);
		case "unix_timestamp_ms":
			return formatTimestamp(value, 1);
		case "unix_timestamp_us":
			return formatTimestamp(value, 1_000);
		case "unix_timestamp_ns":
			return formatTimestamp(value, 1_000_000);
		case "ntp_timestamp":
			return formatTimestamp(value, 0.001);
		case "hex":
			return `0x${Math.trunc(value).toString(16)}`;
		case "hex_decimal":
			return `${value} (0x${Math.trunc(value).toString(16)})`;
		default:
			return null;
	}
}

export function getSignalFormat(
	formats: Record<string, string> | null | undefined,
	path: string,
	value?: unknown,
	signals?: Record<string, unknown> | null | undefined,
): string | undefined {
	if (!formats) return undefined;
	const exact = formats[path];
	if (exact) return exact;

	if (
		signals &&
		`${path}.seconds` in signals &&
		`${path}.nanoseconds` in signals
	) {
		return "unix_timespec";
	}

	if (value == null || !signals) return undefined;

	const prefix = `${path}.`;
	for (const [candidate, format] of Object.entries(formats)) {
		if (candidate.startsWith(prefix) && signals[candidate] === value) {
			return format;
		}
	}

	return undefined;
}

export function formatSignalValue(
	value: unknown,
	format?: string | null,
	path?: string,
	signals?: Record<string, unknown> | null,
): string {
	if (value == null) return "";
	if (typeof value === "string") {
		if (format === "ipv6_address") {
			return formatIpv6(value) ?? value;
		}
		return value;
	}
	if (typeof value === "boolean") return value ? "true" : "false";

	if (typeof value === "number") {
		if (format) {
			const formatted = formatByType(value, format, path, signals);
			if (formatted !== null) return formatted;
		}
		return `${value}`;
	}

	if (typeof value === "bigint") return `${value}`;
	return JSON.stringify(value);
}

export function getSignalDisplayValue(
	formats: Record<string, string> | null | undefined,
	path: string,
	signals?: Record<string, unknown> | null,
): string {
	if (!signals) {
		return "";
	}

	const value = signals[path];
	const format = getSignalFormat(formats, path, value, signals);
	if (value != null) {
		return formatSignalValue(value, format, path, signals);
	}

	if (format === "unix_timespec") {
		return formatSignalValue(0, format, path, signals);
	}

	return "";
}

export function getSignalSortValue(
	formats: Record<string, string> | null | undefined,
	path: string,
	signals?: Record<string, unknown> | null,
): string | number | boolean | bigint | null {
	if (!signals) {
		return null;
	}

	const value = signals[path];
	const format = getSignalFormat(formats, path, value, signals);

	if (value != null) {
		if (typeof value === "string" && format === "ipv6_address") {
			try {
				return BigInt(value);
			} catch {
				return value;
			}
		}

		if (
			typeof value === "number" ||
			typeof value === "string" ||
			typeof value === "boolean" ||
			typeof value === "bigint"
		) {
			return value;
		}

		return JSON.stringify(value);
	}

	if (format === "unix_timespec") {
		const seconds = signals[`${path}.seconds`];
		const nanoseconds = signals[`${path}.nanoseconds`];
		if (typeof seconds === "number" && typeof nanoseconds === "number") {
			return BigInt(Math.trunc(seconds)) * 1_000_000_000n + BigInt(Math.trunc(nanoseconds));
		}
	}

	return null;
}
