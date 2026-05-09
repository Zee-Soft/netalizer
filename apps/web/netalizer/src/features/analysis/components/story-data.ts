import {
  createExpressionModel,
  type ExpressionModel,
} from "@/features/analysis/lib/expression-builder";
import { EMPTY_FILTERS, type Filters } from "@/features/analysis/lib/analysis-filters";
import type { CaptureSession, ParsedCapture, ParsedCaptureMessagesPage, SignalNode } from "@/features/analysis/types/analysis";

function createSignalTree(index: number, dstPort: number, serviceId: number, methodId: number): SignalNode[] {
  return [
    {
      name: "frame",
      path: "frame",
      children: [
        {
          name: "timestamp",
          path: "frame.timestamp",
          children: [
            { name: "seconds", path: "frame.timestamp.seconds", value: 1711366496 + index, children: [] },
            { name: "nanoseconds", path: "frame.timestamp.nanoseconds", value: [789000000, 1000000, 111000000][index] ?? 0, children: [] },
          ],
        },
      ],
    },
    {
      name: "ipv4",
      path: "ipv4",
      children: [
        { name: "src", path: "ipv4.src", value: [3232235521, 3232235521, 3232235523][index] ?? 3232235521, children: [] },
        { name: "dst", path: "ipv4.dst", value: 3232235530, children: [] },
      ],
    },
    {
      name: "udp",
      path: "udp",
      children: [
        { name: "dst_port", path: "udp.dst_port", value: dstPort, children: [] },
      ],
    },
    {
      name: "someip",
      path: "someip",
      children: [
        { name: "service_id", path: "someip.service_id", value: serviceId, children: [] },
        { name: "method_id", path: "someip.method_id", value: methodId, children: [] },
      ],
    },
  ];
}

export const sampleParsedCapture = {
  id: "capture-story-1",
  fileName: "dhcp-someip-demo.pcap",
  fileSize: 1400,
  ingestedAt: "2026-03-25T12:34:56.000Z",
  protocols: [
    { name: "eth", count: 3 },
    { name: "ipv4", count: 3 },
    { name: "udp", count: 2 },
    { name: "someip", count: 1 },
  ],
  signalFormats: {
    "frame.timestamp": "unix_timespec",
    "frame.timestamp.seconds": "unix_timestamp",
    "frame.timestamp.nanoseconds": "decimal",
    "ipv4.src": "ipv4_address",
    "ipv4.dst": "ipv4_address",
    "udp.src_port": "decimal",
    "udp.dst_port": "decimal",
    "eth.source": "mac_address",
    "eth.destination": "mac_address",
    "someip.service_id": "hex",
    "someip.method_id": "hex",
  },
  messages: [
    {
      id: "msg-1",
      index: 0,
      protocol: "udp",
      rawHex: "ff ff ff ff ff ff 00 0b 82 01 fc 42 08 00 45 00 01 48",
      sizeBytes: 328,
      timestamp: "2026-03-25T12:34:56.789Z",
      signalTree: createSignalTree(0, 67, 4660, 22136),
      flattenedSignals: {
        "eth.source": 48978257474,
        "eth.destination": 733295205870,
        "ipv4.src": 3232235521,
        "ipv4.dst": 3232235530,
        "udp.src_port": 68,
        "udp.dst_port": 67,
        "frame.timestamp.seconds": 1711366496,
        "frame.timestamp.nanoseconds": 789000000,
        "someip.service_id": 4660,
        "someip.method_id": 22136,
      },
    },
    {
      id: "msg-2",
      index: 1,
      protocol: "someip",
      rawHex: "00 0b 82 01 fc 42 ff ff ff ff ff ff 08 00 45 00 00 f2",
      sizeBytes: 242,
      timestamp: "2026-03-25T12:34:57.001Z",
      signalTree: createSignalTree(1, 30501, 4660, 22137),
      flattenedSignals: {
        "eth.source": 48978257474,
        "eth.destination": 733295205870,
        "ipv4.src": 3232235521,
        "ipv4.dst": 3232235530,
        "udp.src_port": 30490,
        "udp.dst_port": 30501,
        "frame.timestamp.seconds": 1711366497,
        "frame.timestamp.nanoseconds": 1000000,
        "someip.service_id": 4660,
        "someip.method_id": 22137,
      },
    },
    {
      id: "msg-3",
      index: 2,
      protocol: "someip",
      rawHex: "00 0b 82 01 fc 42 ff ff ff ff ff ff 08 00 45 00 00 f2",
      sizeBytes: 242,
      timestamp: "2026-03-25T12:34:58.111Z",
      signalTree: createSignalTree(2, 30490, 8192, 22138),
      flattenedSignals: {
        "eth.source": 48978257474,
        "eth.destination": 733295205870,
        "ipv4.src": 3232235523,
        "ipv4.dst": 3232235530,
        "udp.src_port": 30490,
        "udp.dst_port": 30490,
        "frame.timestamp.seconds": 1711366498,
        "frame.timestamp.nanoseconds": 111000000,
        "someip.service_id": 8192,
        "someip.method_id": 22138,
      },
    },
  ],
} satisfies ParsedCapture;

export function createSamplePage(): ParsedCaptureMessagesPage {
  return {
    captureId: sampleParsedCapture.id,
    fileName: sampleParsedCapture.fileName,
    fileSize: sampleParsedCapture.fileSize,
    ingestedAt: sampleParsedCapture.ingestedAt,
    totalMessages: sampleParsedCapture.messages.length,
    totalMatchingMessages: sampleParsedCapture.messages.length,
    totalSectors: 1,
    offset: 0,
    limit: 100,
    filters: {},
    protocols: sampleParsedCapture.protocols,
    signalFormats: sampleParsedCapture.signalFormats,
    messages: sampleParsedCapture.messages,
  };
}

export function createSampleSession(): CaptureSession {
  return {
    capture: {
      id: sampleParsedCapture.id,
      ownerSubject: "mock-user",
      ownerDisplayName: "Mock User",
      fileName: sampleParsedCapture.fileName,
      contentType: "application/octet-stream",
      fileSize: sampleParsedCapture.fileSize,
      checksumSha256: "mock-checksum",
      uploadedAt: sampleParsedCapture.ingestedAt,
      totalMessageCount: sampleParsedCapture.messages.length,
      decodedSectorCount: 1,
      captureKind: "message",
      effectivePermission: "owner",
    },
    page: createSamplePage(),
    mockCapture: sampleParsedCapture,
  };
}

export function createSampleExpression(): ExpressionModel {
  const expression = createExpressionModel();
  const group = expression.builder.groups[0];
  const clause = group?.clauses[0];

  if (group && clause) {
    clause.signalPath = "udp.dst_port";
    clause.signalFormat = "decimal";
    clause.operator = "==";
    clause.value = "30490";
  }

  return expression;
}

export function createSampleFilters(): Filters {
  return {
    ...EMPTY_FILTERS,
    protocol: "udp",
    sources: new Set(["192.168.0.1"]),
    destinations: new Set(["192.168.0.10"]),
    quickFilter: "30490",
    expression: createSampleExpression(),
  };
}