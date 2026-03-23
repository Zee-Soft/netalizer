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

const IPV4_ADDRESS_PATHS = new Set(["ipv4.src", "ipv4.dst"]);

function isIpv4Path(path: string): boolean {
  return IPV4_ADDRESS_PATHS.has(path);
}

function isMacPath(path: string): boolean {
  return path === "eth.source" || path === "eth.destination" || path === "eth.addr";
}

export function formatSignalValue(path: string, value: unknown): string {
  if (value == null) return "";
  if (typeof value === "string") return value;
  if (typeof value === "boolean") return value ? "true" : "false";

  if (typeof value === "number") {
    if (isIpv4Path(path)) return formatIpv4(value);
    if (isMacPath(path)) return formatMac(value);
    return `${value}`;
  }

  if (typeof value === "bigint") return `${value}`;
  return JSON.stringify(value);
}
