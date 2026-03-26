import type { ParsedCapture, ParsedMessage, ProtocolSummary, SignalNode } from '@/features/analysis/types/analysis'

const protocolPool = ['ETH', 'IPv4', 'UDP', 'TCP', 'DHCP', 'ARP', 'ICMP', 'SOMEIP']

function buildSignalTree(index: number, protocol: string): SignalNode[] {
	const srcIp = `192.168.${index % 4}.${20 + (index % 180)}`
	const dstIp = `10.42.${index % 8}.${40 + (index % 120)}`
	const srcPort = 1000 + ((index * 7) % 50000)
	const dstPort = [67, 68, 80, 443, 30490, 30509][index % 6]
	const payloadLength = 72 + ((index * 13) % 1300)

	return [
		{
			name: 'eth',
			path: 'eth',
			children: [
				{ name: 'source', path: 'eth.source', value: `02:00:00:00:${(index % 99).toString().padStart(2, '0')}:10`, children: [] },
				{ name: 'destination', path: 'eth.destination', value: 'ff:ff:ff:ff:ff:ff', children: [] },
				{ name: 'type', path: 'eth.type', value: protocol, children: [] },
			],
		},
		{
			name: 'ipv4',
			path: 'ipv4',
			children: [
				{ name: 'src', path: 'ipv4.src', value: srcIp, children: [] },
				{ name: 'dst', path: 'ipv4.dst', value: dstIp, children: [] },
				{ name: 'ttl', path: 'ipv4.ttl', value: 64 + (index % 32), children: [] },
			],
		},
		{
			name: protocol.toLowerCase(),
			path: protocol.toLowerCase(),
			children: [
				{ name: 'src.port', path: `${protocol.toLowerCase()}.src.port`, value: srcPort, children: [] },
				{ name: 'dst.port', path: `${protocol.toLowerCase()}.dst.port`, value: dstPort, children: [] },
				{ name: 'length', path: `${protocol.toLowerCase()}.length`, value: payloadLength, children: [] },
			],
		},
	]
}

function flattenSignalTree(nodes: SignalNode[], target: Record<string, string | number | boolean>) {
	for (const node of nodes) {
		if (node.value !== undefined && node.value !== null) {
			target[node.path] = node.value
		}
		if (node.children) {
			flattenSignalTree(node.children, target)
		}
	}
}

function buildMessage(index: number, baseTime: number): ParsedMessage {
	const protocol = protocolPool[index % protocolPool.length]
	const signalTree = buildSignalTree(index, protocol)
	const flattenedSignals: Record<string, string | number | boolean> = {}
	flattenSignalTree(signalTree, flattenedSignals)
	const sizeBytes = 64 + ((index * 17) % 1440)

	return {
		id: `msg-${index}`,
		index,
		timestamp: new Date(baseTime + index * 42).toISOString(),
		protocol,
		sizeBytes,
		rawHex: Array.from({ length: 24 }, (_, hexIndex) => ((index + hexIndex) % 255).toString(16).padStart(2, '0')).join(' '),
		signalTree,
		flattenedSignals,
	}
}

export function createMockCapture(fileName: string, fileSize: number): ParsedCapture {
	const baseTime = Date.now() - 120_000
	const messages = Array.from({ length: 240 }, (_, index) => buildMessage(index, baseTime))
	const protocolCounts = messages.reduce((acc, message) => {
		acc.set(message.protocol, (acc.get(message.protocol) ?? 0) + 1)
		return acc
	}, new Map<string, number>())

	const protocols: ProtocolSummary[] = Array.from(protocolCounts.entries())
		.map(([name, count]) => ({ name, count }))
		.sort((left, right) => right.count - left.count)

	return {
		id: `${fileName}-${fileSize}`,
		fileName,
		fileSize,
		ingestedAt: new Date().toISOString(),
		signalFormats: {
			'eth.source': 'mac_address',
			'eth.destination': 'mac_address',
			'ipv4.src': 'ipv4_address',
			'ipv4.dst': 'ipv4_address',
		},
		messages,
		protocols,
	}
}
