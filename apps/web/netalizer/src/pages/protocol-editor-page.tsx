import {
 ArrowLeft,
 ChevronDown,
 ChevronLeft,
 ChevronRight,
 Copy,
 Database,
 Download,
 ExternalLink,
 FileArchive,
 FileCode2,
 MoreHorizontal,
 Plus,
 Sparkles,
 Trash2,
 UploadCloud,
} from "lucide-react";
import { Fragment, useCallback, useEffect, useMemo, useRef, useState } from "react";
import YAML from "yaml";
import { useNavigate, useSearchParams } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
import { Button } from "@/components/ui/button";
import { Dialog, DialogPopup, DialogHeader, DialogTitle, DialogBody } from "@/components/ui/dialog";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import {
 MessageEditor,
 parseDecodingYaml,
 serializeDecoding,
 type MessageDecoding,
 type ExtendResolution,
 type ExtendResolver,
} from "@/features/protocols/components/message-editor";
import { InlineExpressionEditor } from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import type { SignalEntry } from "@/features/analysis/components/expression-dialog/signal-catalog";
import {
 fetchProtocolDatabaseContent,
 listProtocolDatabases,
 listVehicleContext,
 uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type {
 FleetRecord,
 ProtocolDatabaseRecord,
 ProtocolDatabaseUploadOptions,
} from "@/features/analysis/types/analysis";

const ANDF_DRAFT_STORAGE_KEY = "netalizer.andfStudioDraft";
const ANDF_NAME_STORAGE_KEY = "netalizer.andfStudioName";

const DEFAULT_PROTOCOL_YAML = `version: 1.0.0
hooks:
 - expression: "1"
 location: parser.main
 decoding: Example
decodings:
 Example:
 name: Example Protocol
 tag: example
 type: group
 fields:
 - name: Payload
 tag: payload
 length: 8
`;

type ProtocolHook = {
 id: string;
 expression: string;
 location: string;
 decoding: string;
};

type ProtocolDecoding = {
 id: string;
 name: string;
 bodyYaml: string;
};

type ProtocolModel = {
 metadata: Record<string, unknown>;
 hooks: ProtocolHook[];
 decodings: ProtocolDecoding[];
 decodingsKey: "decodings" | "variables";
};

let __idCounter = 0;
const nextId = (prefix: string) => `${prefix}-${Date.now().toString(36)}-${(__idCounter++).toString(36)}`;

function emptyProtocolModel(): ProtocolModel {
 return {
 metadata: { version: "1.0.0" },
 hooks: [],
 decodings: [],
 decodingsKey: "decodings",
 };
}

function parseProtocolYaml(raw: string): ProtocolModel {
 let doc: unknown;
 try {
 doc = YAML.parse(raw);
 } catch {
 doc = null;
 }
 if (!doc || typeof doc !== "object" || Array.isArray(doc)) {
 return emptyProtocolModel();
 }
 const obj = doc as Record<string, unknown>;
 const decodingsKey: "decodings" | "variables" =
 "variables" in obj && !("decodings" in obj) ? "variables" : "decodings";
 const rawHooks = Array.isArray(obj.hooks) ? (obj.hooks as unknown[]) : [];
 const rawDecodings =
 obj[decodingsKey] && typeof obj[decodingsKey] === "object" && !Array.isArray(obj[decodingsKey])
 ? (obj[decodingsKey] as Record<string, unknown>)
 : {};
 const hooks: ProtocolHook[] = rawHooks.map((entry) => {
 const h = (entry && typeof entry === "object" ? (entry as Record<string, unknown>) : {});
 return {
 id: nextId("hook"),
 expression: h.expression == null ? "" : String(h.expression),
 location: h.location == null ? "" : String(h.location),
 decoding: typeof h.decoding === "string" ? h.decoding : "",
 };
 });
 const decodings: ProtocolDecoding[] = Object.entries(rawDecodings).map(([name, body]) => ({
 id: nextId("dec"),
 name,
 bodyYaml: YAML.stringify(body).trimEnd(),
 }));
 const metadata: Record<string, unknown> = { ...obj };
 delete metadata.hooks;
 delete metadata.decodings;
 delete metadata.variables;
 return { metadata, hooks, decodings, decodingsKey };
}

function serializeProtocolModel(model: ProtocolModel): string {
 const out: Record<string, unknown> = { ...model.metadata };
 out.hooks = model.hooks.map((h) => ({
 expression: h.expression,
 location: h.location,
 decoding: h.decoding,
 }));
 const decMap: Record<string, unknown> = {};
 for (const d of model.decodings) {
 let parsed: unknown;
 try {
 parsed = d.bodyYaml.trim().length === 0 ? null : YAML.parse(d.bodyYaml);
 } catch {
 parsed = d.bodyYaml;
 }
 decMap[d.name || "Unnamed"] = parsed;
 }
 out[model.decodingsKey] = decMap;
 return YAML.stringify(out);
}

type ScopeKind = "user" | "vehicle" | "vehicle_instance";
type FileKind = "andf" | "dbc" | "vsdb";

function detectFileKind(name: string): FileKind {
 const lower = name.toLowerCase();
 if (lower.endsWith(".dbc")) return "dbc";
 if (lower.endsWith(".vsdb")) return "vsdb";
 return "andf";
}

function formatBytes(bytes: number) {
 if (bytes < 1024) return `${bytes} B`;
 if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
 return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function scopeLabel(scopeKind: string) {
 switch (scopeKind) {
 case "fleet":
 return "Legacy Fleet";
 case "vehicle":
 return "Vehicle";
 case "vehicle_instance":
 return "Version";
 default:
 return "User";
 }
}

function fileKindLabel(fileKind: string) {
 switch (fileKind) {
 case "andf":
 return "ANDF";
 case "vsdb":
 return "VSDB";
 default:
 return "DBC";
 }
}

function matchesProtocolSelection(
 database: Pick<ProtocolDatabaseRecord, "scopeKind" | "fleetId" | "vehicleId" | "vehicleInstanceId">,
 selection: {
 fleetId: string;
 vehicleId: string;
 vehicleInstanceId: string;
 },
) {
 if (!selection.fleetId && !selection.vehicleId && !selection.vehicleInstanceId) {
 return true;
 }

 if (database.scopeKind === "user") {
 return true;
 }

 if (selection.vehicleInstanceId) {
 if (database.scopeKind === "vehicle") return database.vehicleId === selection.vehicleId;
 if (database.scopeKind === "vehicle_instance") return database.vehicleInstanceId === selection.vehicleInstanceId;
 return false;
 }

 if (selection.vehicleId) {
 if (database.scopeKind === "vehicle") return database.vehicleId === selection.vehicleId;
 if (database.scopeKind === "vehicle_instance") return database.vehicleId === selection.vehicleId;
 return false;
 }

 if (selection.fleetId) {
 if (database.scopeKind === "vehicle") return database.fleetId === selection.fleetId;
 if (database.scopeKind === "vehicle_instance") return database.fleetId === selection.fleetId;
 }

 return false;
}

export default function ProtocolEditorPage() {
 const navigate = useNavigate();
 const [searchParams] = useSearchParams();
 const initialScopeKind = searchParams.get("scopeKind");
 const normalizedScopeKind: ScopeKind =
 initialScopeKind === "vehicle"
 ? "vehicle"
 : initialScopeKind === "vehicle_instance"
 ? "vehicle_instance"
 : "user";

 const databaseInputRef = useRef<HTMLInputElement>(null);
 const andfInputRef = useRef<HTMLInputElement>(null);

 const [fleets, setFleets] = useState<FleetRecord[]>([]);
 const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
 const [scopeKind, setScopeKind] = useState<ScopeKind>(normalizedScopeKind);
 const [selectedFleetId, setSelectedFleetId] = useState(searchParams.get("fleetId") ?? "");
 const [selectedVehicleId, setSelectedVehicleId] = useState(searchParams.get("vehicleId") ?? "");
 const [selectedVehicleInstanceId, setSelectedVehicleInstanceId] = useState(searchParams.get("vehicleInstanceId") ?? "");
 const [studioTab, setStudioTab] = useState("editor");
 const [databaseLoading, setDatabaseLoading] = useState(false);
 const [andfSaving, setAndfSaving] = useState(false);
 const [databasesPending, setDatabasesPending] = useState(false);
 const [contextPending, setContextPending] = useState(false);
 const [databaseError, setDatabaseError] = useState<string | null>(null);
 const [notice, setNotice] = useState<string | null>(null);
 const [andfName, setAndfName] = useState("custom-protocol.yml");
 const [protocolModel, setProtocolModel] = useState<ProtocolModel>(() => parseProtocolYaml(DEFAULT_PROTOCOL_YAML));
 const [rawDraft, setRawDraft] = useState("");
 const [loadedDatabaseId, setLoadedDatabaseId] = useState<string | null>(null);
 const [loadedDatabaseName, setLoadedDatabaseName] = useState<string | null>(null);
 const [loadedFileKind, setLoadedFileKind] = useState<FileKind>("andf");
 const [expandedDecodings, setExpandedDecodings] = useState<Record<string, boolean>>({});
 const [extendedModalStack, setExtendedModalStack] = useState<string[]>([]);

 const andfDraft = useMemo(() => serializeProtocolModel(protocolModel), [protocolModel]);

 const currentDraft = loadedFileKind === "andf" ? andfDraft : rawDraft;

 const applyAndfYaml = useCallback((raw: string) => {
 setProtocolModel(parseProtocolYaml(raw));
 }, []);

 const vehicleOptions = useMemo(() => {
 const fleet = fleets.find((item) => item.id === selectedFleetId);
 return fleet ? fleet.vehicles : fleets.flatMap((item) => item.vehicles);
 }, [fleets, selectedFleetId]);

 const instanceOptions = useMemo(() => {
 if (selectedVehicleId) {
 const vehicle = vehicleOptions.find((item) => item.id === selectedVehicleId);
 return vehicle ? vehicle.instances : [];
 }
 return vehicleOptions.flatMap((item) => item.instances);
 }, [selectedVehicleId, vehicleOptions]);

 useEffect(() => {
 const savedDraft = window.localStorage.getItem(ANDF_DRAFT_STORAGE_KEY);
 const savedName = window.localStorage.getItem(ANDF_NAME_STORAGE_KEY);

 if (savedDraft) applyAndfYaml(savedDraft);
 if (savedName) setAndfName(savedName);
 }, [applyAndfYaml]);

 useEffect(() => {
 window.localStorage.setItem(ANDF_DRAFT_STORAGE_KEY, andfDraft);
 }, [andfDraft]);

 useEffect(() => {
 window.localStorage.setItem(ANDF_NAME_STORAGE_KEY, andfName);
 }, [andfName]);

 useEffect(() => {
 const databaseId = searchParams.get("databaseId");
 if (!databaseId) return;
 let cancelled = false;
 void (async () => {
 try {
 const { content, fileName } = await fetchProtocolDatabaseContent(databaseId);
 if (cancelled) return;
 const kind = detectFileKind(fileName);
 if (kind === "andf") {
 applyAndfYaml(content);
 } else {
 setRawDraft(content);
 }
 setAndfName(fileName);
 setLoadedDatabaseId(databaseId);
 setLoadedDatabaseName(fileName);
 setLoadedFileKind(kind);
 setStudioTab("editor");
 setNotice(`Loaded ${fileName}`);
 } catch (caught) {
 if (cancelled) return;
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to load protocol");
 }
 })();
 return () => {
 cancelled = true;
 };
 }, [searchParams, applyAndfYaml]);

 useEffect(() => {
 if (selectedVehicleId && !vehicleOptions.some((vehicle) => vehicle.id === selectedVehicleId)) {
 setSelectedVehicleId("");
 setSelectedVehicleInstanceId("");
 }
 }, [selectedVehicleId, vehicleOptions]);

 useEffect(() => {
 if (selectedVehicleInstanceId && !instanceOptions.some((instance) => instance.id === selectedVehicleInstanceId)) {
 setSelectedVehicleInstanceId("");
 }
 }, [instanceOptions, selectedVehicleInstanceId]);

 const refresh = useCallback(async () => {
 setDatabasesPending(true);
 setContextPending(true);
 setDatabaseError(null);
 try {
 const [databaseList, hierarchy] = await Promise.all([
 listProtocolDatabases(),
 listVehicleContext(),
 ]);
 setDatabases(databaseList);
 setFleets(hierarchy);
 } catch (caught) {
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to load protocol editor context");
 } finally {
 setDatabasesPending(false);
 setContextPending(false);
 }
 }, []);

 useEffect(() => {
 void refresh();
 }, [refresh]);

 const selectedVehicle = useMemo(
 () => vehicleOptions.find((vehicle) => vehicle.id === selectedVehicleId) ?? null,
 [selectedVehicleId, vehicleOptions],
 );
 const selectedVehicleVersion = useMemo(
 () => instanceOptions.find((instance) => instance.id === selectedVehicleInstanceId) ?? null,
 [instanceOptions, selectedVehicleInstanceId],
 );

 const renderedScopeSummary = (() => {
 if (scopeKind === "vehicle") return selectedVehicle?.name ?? "Choose a vehicle";
 if (scopeKind === "vehicle_instance") return selectedVehicleVersion?.name ?? "Choose a version";
 return "Applies to your base protocol set";
 })();

 const buildScopeOptions = useCallback((): ProtocolDatabaseUploadOptions => {
 if (scopeKind === "vehicle") {
 return { scopeKind, vehicleId: selectedVehicleId || undefined };
 }
 if (scopeKind === "vehicle_instance") {
 return { scopeKind, vehicleInstanceId: selectedVehicleInstanceId || undefined };
 }
 return { scopeKind: "user" };
 }, [scopeKind, selectedFleetId, selectedVehicleId, selectedVehicleInstanceId]);

 const filteredDatabases = useMemo(
 () => databases.filter((database) => matchesProtocolSelection(database, {
 fleetId: selectedFleetId,
 vehicleId: selectedVehicleId,
 vehicleInstanceId: selectedVehicleInstanceId,
 })),
 [databases, selectedFleetId, selectedVehicleId, selectedVehicleInstanceId],
 );

 const processDatabaseFile = useCallback(async (file: File) => {
 setDatabaseLoading(true);
 setDatabaseError(null);
 setNotice(null);
 try {
 const uploaded = await uploadProtocolDatabase(file, buildScopeOptions());
 setDatabases((current) => [uploaded, ...current.filter((item) => item.id !== uploaded.id)]);
 const text = await file.text().catch(() => "");
 const kind = detectFileKind(file.name);
 if (kind === "andf") {
 applyAndfYaml(text);
 } else {
 setRawDraft(text);
 }
 setAndfName(file.name);
 setLoadedDatabaseId(uploaded.id);
 setLoadedDatabaseName(uploaded.name);
 setLoadedFileKind(kind);
 setStudioTab("editor");
 setNotice("Protocol uploaded.");
 } catch (caught) {
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to upload protocol");
 } finally {
 setDatabaseLoading(false);
 }
 }, [applyAndfYaml, buildScopeOptions]);

 const processAndfFile = useCallback(async (file: File) => {
 setDatabaseError(null);
 setNotice(null);
 try {
 const text = await file.text();
 const kind = detectFileKind(file.name);
 if (kind === "andf") {
 applyAndfYaml(text);
 } else {
 setRawDraft(text);
 }
 setAndfName(file.name || "custom-protocol.yml");
 setLoadedDatabaseId(null);
 setLoadedDatabaseName(null);
 setLoadedFileKind(kind);
 setNotice(`Loaded ${file.name} into the editor.`);
 } catch (caught) {
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to read protocol file");
 }
 }, [applyAndfYaml]);

 const updateHook = useCallback((id: string, patch: Partial<Omit<ProtocolHook, "id">>) => {
 setProtocolModel((current) => ({
 ...current,
 hooks: current.hooks.map((h) => (h.id === id ? { ...h, ...patch } : h)),
 }));
 }, []);

 const removeHook = useCallback((id: string) => {
 setProtocolModel((current) => ({
 ...current,
 hooks: current.hooks.filter((h) => h.id !== id),
 }));
 }, []);

 const addHook = useCallback(() => {
 setProtocolModel((current) => {
 const defaultDecoding = current.decodings[0]?.name ?? "";
 return {
 ...current,
 hooks: [
 ...current.hooks,
 {
 id: nextId("hook"),
 expression: "\"1\"",
 location: "parser.main",
 decoding: defaultDecoding,
 },
 ],
 };
 });
 setNotice("Added a new hook.");
 }, []);

 const updateDecoding = useCallback((id: string, patch: Partial<Omit<ProtocolDecoding, "id">>) => {
 setProtocolModel((current) => ({
 ...current,
 decodings: current.decodings.map((d) => (d.id === id ? { ...d, ...patch } : d)),
 }));
 }, []);

 const removeDecoding = useCallback((id: string) => {
 setProtocolModel((current) => ({
 ...current,
 decodings: current.decodings.filter((d) => d.id !== id),
 }));
 }, []);

 const addDecoding = useCallback(() => {
 const newId = nextId("dec");
 setProtocolModel((current) => {
 const baseName = "NewDecoding";
 let name = baseName;
 let suffix = 1;
 const existing = new Set(current.decodings.map((d) => d.name));
 while (existing.has(name)) {
 suffix += 1;
 name = `${baseName}${suffix}`;
 }
 return {
 ...current,
 decodings: [
 ...current.decodings,
 {
 id: newId,
 name,
 bodyYaml: `name: ${name}\ntag: ${name.toLowerCase()}\ntype: group\nfields:\n - name: Value\n tag: value\n length: 8`,
 },
 ],
 };
 });
 setExpandedDecodings((current) => ({ ...current, [newId]: true }));
 setNotice("Added a new decoding.");
 }, []);

 const toggleDecodingExpanded = useCallback((id: string) => {
 setExpandedDecodings((current) => ({ ...current, [id]: !current[id] }));
 }, []);

 const resolveExtend = useMemo<ExtendResolver>(() => {
 const byName = new Map<string, MessageDecoding>();
 for (const d of protocolModel.decodings) {
 byName.set(d.name, parseDecodingYaml(d.name, d.bodyYaml));
 }
 const cache = new Map<string, ExtendResolution | null>();
 const visit = (name: string, stack: Set<string>): ExtendResolution | null => {
 if (cache.has(name)) return cache.get(name) ?? null;
 if (stack.has(name)) return null;
 const d = byName.get(name);
 if (!d) {
 cache.set(name, null);
 return null;
 }
 stack.add(name);
 let total = 0;
 let bitsResolved: number | null = 0;
 for (const f of d.fields) {
 const raw = f.length.trim();
 if (raw !== "") {
 const n = Number(raw);
 if (!Number.isNaN(n) && Number.isFinite(n)) {
 total += n;
 continue;
 }
 bitsResolved = null;
 break;
 }
 if (f.extend) {
 const r = visit(f.extend, stack);
 if (r == null || r.bits == null) {
 bitsResolved = null;
 break;
 }
 total += r.bits;
 continue;
 }
 bitsResolved = null;
 break;
 }
 stack.delete(name);
 // If the extended decoding has a single field, propagate its format/type
 // as the effective default for the extending field.
 let format: string | undefined;
 let type: string | undefined;
 if (d.fields.length === 1) {
 const only = d.fields[0];
 format = only.format;
 type = only.type;
 if (!format && only.extend) {
 const r = visit(only.extend, new Set<string>());
 format = r?.format;
 type = type ?? r?.type;
 }
 }
 const value: ExtendResolution = {
 bits: bitsResolved == null ? null : total,
 format,
 type,
 };
 cache.set(name, value);
 return value;
 };
 return (name: string) => visit(name, new Set<string>());
 }, [protocolModel.decodings]);

 const protocolSignals = useMemo<SignalEntry[]>(() => {
 const out: SignalEntry[] = [];
 const seen = new Set<string>();
 for (const d of protocolModel.decodings) {
 const parsed = parseDecodingYaml(d.name, d.bodyYaml);
 const proto = (parsed.tag || parsed.name || "").trim();
 if (!proto) continue;
 for (const f of parsed.fields) {
 const tag = (f.tag ?? "").trim() || (f.name ?? "").trim().toLowerCase().replace(/\s+/g, "_");
 if (!tag) continue;
 const path = `${proto}.${tag}`;
 if (seen.has(path)) continue;
 seen.add(path);
 out.push({
 path,
 count: 0,
 sample: "",
 format: f.format,
 protocol: proto,
 });
 }
 }
 return out;
 }, [protocolModel.decodings]);

 const copyDraft = useCallback(async () => {
 setDatabaseError(null);
 try {
 await navigator.clipboard.writeText(currentDraft);
 setNotice("Copied protocol draft to clipboard.");
 } catch (caught) {
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to copy protocol draft");
 }
 }, [currentDraft]);

 const downloadDraft = useCallback(() => {
 const blob = new Blob([currentDraft], { type: "text/plain;charset=utf-8" });
 const url = URL.createObjectURL(blob);
 const anchor = document.createElement("a");
 anchor.href = url;
 anchor.download = andfName || "custom-protocol.yml";
 anchor.click();
 URL.revokeObjectURL(url);
 setNotice("Downloaded protocol draft.");
 }, [currentDraft, andfName]);

 const resetDraft = useCallback(() => {
 setProtocolModel(parseProtocolYaml(DEFAULT_PROTOCOL_YAML));
 setRawDraft("");
 setAndfName("custom-protocol.yml");
 setLoadedDatabaseId(null);
 setLoadedDatabaseName(null);
 setLoadedFileKind("andf");
 setExpandedDecodings({});
 setDatabaseError(null);
 setNotice("Started a fresh protocol draft.");
 }, []);

 const saveDraft = useCallback(async () => {
 setAndfSaving(true);
 setDatabaseError(null);
 setNotice(null);
 try {
 const mime = loadedFileKind === "andf" ? "text/yaml" : "application/octet-stream";
 const fallbackName = loadedFileKind === "dbc"
 ? "custom-protocol.dbc"
 : loadedFileKind === "vsdb"
 ? "custom-protocol.vsdb"
 : "custom-protocol.yml";
 const file = new File([currentDraft], andfName || fallbackName, { type: mime });
 const uploaded = await uploadProtocolDatabase(file, buildScopeOptions());
 setDatabases((current) => [uploaded, ...current.filter((item) => item.id !== uploaded.id)]);
 setLoadedDatabaseId(uploaded.id);
 setLoadedDatabaseName(uploaded.name);
 setNotice(loadedDatabaseId ? `Saved changes to ${uploaded.name}.` : "Persisted protocol successfully.");
 } catch (caught) {
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to persist protocol draft");
 } finally {
 setAndfSaving(false);
 }
 }, [currentDraft, andfName, buildScopeOptions, loadedDatabaseId, loadedFileKind]);

 return (
 <AnalysisShell active="protocols" selectionSummary={`${scopeLabel(scopeKind)} · ${renderedScopeSummary}`}>
 <section className="flex h-full min-h-0 flex-col overflow-hidden">
 <div className="flex h-14 shrink-0 items-center justify-between gap-3 border-b border-border px-4">
 <div className="flex min-w-0 items-center gap-2">
 <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
 {loadedDatabaseId ? "Editing" : "Draft"}
 </span>
 <input
 aria-label="Protocol identifier"
 value={andfName}
 onChange={(event) => setAndfName(event.target.value)}
 className="h-8 min-w-[180px] max-w-[320px] flex-1 border border-transparent bg-transparent px-2 text-[13px] font-medium text-foreground outline-none transition-colors hover:border-border focus:border-primary/40 focus:bg-background/70"
 placeholder="custom-protocol.yml"
 />
 <span className="shrink-0 border border-border bg-background/60 px-1.5 py-px font-mono text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
 {fileKindLabel(loadedFileKind)}
 </span>
 </div>
 <div className="flex shrink-0 items-center gap-1.5">
 <ProtocolActionsMenu
 onImport={() => andfInputRef.current?.click()}
 onNew={resetDraft}
 onCopy={() => void copyDraft()}
 onExport={downloadDraft}
 />
 <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => navigate("/protocols")}>
 <ArrowLeft className="h-3.5 w-3.5" />
 Library
 </Button>
 <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => void refresh()} disabled={databasesPending || contextPending}>
 <Database className="h-3.5 w-3.5" />
 {databasesPending || contextPending ? "Refreshing…" : "Refresh"}
 </Button>
 </div>
 </div>

 <div className="grid min-h-0 flex-1 overflow-hidden xl:grid-cols-[260px_minmax(0,1fr)]">
 <div className="flex min-h-0 flex-col overflow-y-auto border-b border-border xl:border-b-0 xl:border-r">
 <div className="flex h-8 shrink-0 items-center border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
 Protocol Scope
 </div>
 <div className="flex flex-col gap-2 px-4 py-3">
 <label className="flex flex-col gap-1">
 <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Scope kind</span>
 <select
 value={scopeKind}
 onChange={(event) => {
 const nextScope = event.target.value as ScopeKind;
 setScopeKind(nextScope);
 if (nextScope === "user") {
 setSelectedFleetId("");
 setSelectedVehicleId("");
 setSelectedVehicleInstanceId("");
 }
 }}
 className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
 >
 <option value="user">User baseline</option>
 <option value="vehicle">Vehicle</option>
 <option value="vehicle_instance">Vehicle version</option>
 </select>
 </label>

 {(scopeKind === "vehicle" || scopeKind === "vehicle_instance") ? (
 <label className="flex flex-col gap-1">
 <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Fleet</span>
 <select
 value={selectedFleetId}
 onChange={(event) => {
 setSelectedFleetId(event.target.value);
 setSelectedVehicleId("");
 if (scopeKind === "vehicle_instance") setSelectedVehicleInstanceId("");
 }}
 className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
 >
 <option value="">Select fleet</option>
 {fleets.map((fleet) => (
 <option key={fleet.id} value={fleet.id}>{fleet.name}</option>
 ))}
 </select>
 </label>
 ) : null}

 {(scopeKind === "vehicle" || scopeKind === "vehicle_instance") ? (
 <label className="flex flex-col gap-1">
 <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Vehicle</span>
 <select
 value={selectedVehicleId}
 onChange={(event) => {
 setSelectedVehicleId(event.target.value);
 if (scopeKind === "vehicle_instance") setSelectedVehicleInstanceId("");
 }}
 className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
 >
 <option value="">Select vehicle</option>
 {vehicleOptions.map((vehicle) => (
 <option key={vehicle.id} value={vehicle.id}>{vehicle.name}</option>
 ))}
 </select>
 </label>
 ) : null}

 {scopeKind === "vehicle_instance" ? (
 <label className="flex flex-col gap-1">
 <span className="text-[10px] uppercase tracking-[0.14em] text-muted-foreground">Version</span>
 <select
 value={selectedVehicleInstanceId}
 onChange={(event) => setSelectedVehicleInstanceId(event.target.value)}
 className="h-8 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
 >
 <option value="">Select version</option>
 {instanceOptions.map((instance) => (
 <option key={instance.id} value={instance.id}>{instance.name}</option>
 ))}
 </select>
 </label>
 ) : null}
 </div>

 <div className="flex h-8 shrink-0 items-center justify-between border-y border-border bg-card/20 px-4 text-[10px] uppercase tracking-[0.16em] text-muted-foreground">
 <span className="font-semibold">Scope Protocols</span>
 <span className="tabular-nums">{filteredDatabases.length}</span>
 </div>
 <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
 {databasesPending ? (
 <div className="px-4 py-3 text-[11px] text-muted-foreground">Loading protocols…</div>
 ) : filteredDatabases.length > 0 ? filteredDatabases.map((database) => {
 const openProtocol = () => {
 const params = new URLSearchParams();
 params.set("databaseId", database.id);
 if (selectedFleetId) params.set("fleetId", selectedFleetId);
 if (selectedVehicleId) params.set("vehicleId", selectedVehicleId);
 if (selectedVehicleInstanceId) params.set("vehicleInstanceId", selectedVehicleInstanceId);
 params.set("scopeKind", database.scopeKind || "user");
 navigate(`/protocols/editor?${params.toString()}`);
 };
 return (
 <button
 key={database.id}
 type="button"
 onClick={openProtocol}
 className="block w-full border-b border-border px-4 py-1.5 text-left transition-colors last:border-b-0 hover:bg-accent/20 focus:bg-accent/30 focus:outline-none"
 >
 <div className="flex items-center justify-between gap-2">
 <span className="min-w-0 truncate text-[11px] font-medium text-foreground">{database.name}</span>
 <span className="shrink-0 border border-border px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-muted-foreground">
 {fileKindLabel(database.fileKind)}
 </span>
 </div>
 <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
 {scopeLabel(database.scopeKind)} · {database.vehicleInstanceName || database.vehicleName || database.fleetName || "User baseline"}
 </div>
 </button>
 );
 }) : (
 <div className="px-4 py-6 text-center text-[11px] text-muted-foreground">No protocols for this target yet.</div>
 )}
 </div>
 </div>

 <div className="min-h-0 flex flex-col overflow-hidden">
 <Tabs value={studioTab} onValueChange={setStudioTab} className="flex h-full min-h-0 flex-col gap-0">
 {databaseError ? (
 <div className="shrink-0 border-b border-destructive/30 bg-destructive/8 px-2 py-1 text-[11px] text-red-300">
 {databaseError}
 </div>
 ) : null}
 {notice ? (
 <div className="shrink-0 border-b border-primary/25 bg-primary/8 px-2 py-1 text-[11px] text-primary">
 {notice}
 </div>
 ) : null}

 <TabsContent value="library" className="min-h-0 flex-1 overflow-y-auto px-4 py-3 data-[state=inactive]:hidden">
 <div className="space-y-5">
 <div>
 <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
 Add Protocol
 </div>
 <div className="mt-2 text-sm text-foreground">
 Upload an ANDF, DBC, or VSDB file and attach it to the currently selected scope.
 </div>
 </div>

 <button
 type="button"
 onClick={() => databaseInputRef.current?.click()}
 className="flex w-full flex-col items-center justify-center border-2 border-dashed border-border bg-card/30 px-6 py-12 text-center transition-colors hover:border-primary/30 hover:bg-card/50"
 >
 <div className="mb-3 border border-border bg-card p-3 text-muted-foreground">
 <Database className="h-6 w-6" />
 </div>
 <div className="text-sm font-medium">Choose protocol file</div>
 <div className="mt-1 text-[12px] text-muted-foreground">Supported formats: ANDF (.yml/.andf), DBC, VSDB. Stored on the server and used for future decodes at this scope.</div>
 <Button size="sm" className="mt-5 h-8 px-4 text-xs" disabled={databaseLoading}>
 {databaseLoading ? "Uploading…" : "Browse Protocol File"}
 </Button>
 <input
 ref={databaseInputRef}
 type="file"
 accept=".yml,.yaml,.andf,.dbc,.vsdb"
 className="hidden"
 onChange={(event) => {
 const file = event.target.files?.[0];
 if (file) void processDatabaseFile(file);
 }}
 />
 </button>

 <div className="border border-border bg-card/35 p-4">
 <div className="mb-3 flex items-center justify-between gap-3">
 <div>
 <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
 Matching Protocols
 </div>
 <div className="mt-1 text-[12px] text-muted-foreground">
 Existing protocols already attached to this scope chain.
 </div>
 </div>
 <Button size="sm" variant="outline" className="h-8 px-3 text-xs" onClick={() => void refresh()} disabled={databasesPending || contextPending}>
 {databasesPending || contextPending ? "Refreshing…" : "Refresh"}
 </Button>
 </div>

 {filteredDatabases.length > 0 ? (
 <div className="space-y-2">
 {filteredDatabases.map((database) => {
 const openProtocol = () => {
 const params = new URLSearchParams();
 params.set("databaseId", database.id);
 if (selectedFleetId) params.set("fleetId", selectedFleetId);
 if (selectedVehicleId) params.set("vehicleId", selectedVehicleId);
 if (selectedVehicleInstanceId) params.set("vehicleInstanceId", selectedVehicleInstanceId);
 params.set("scopeKind", database.scopeKind || "user");
 navigate(`/protocols/editor?${params.toString()}`);
 };
 return (
 <button key={database.id} type="button" onClick={openProtocol} className="flex w-full items-center justify-between gap-4 border border-border bg-background/55 px-4 py-3 text-left transition-colors hover:bg-accent/20 focus:outline-none focus:ring-1 focus:ring-primary/40">
 <div className="min-w-0">
 <div className="truncate text-[13px] font-medium text-foreground">{database.name}</div>
 <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px] text-muted-foreground">
 <span>{fileKindLabel(database.fileKind)}</span>
 <span>•</span>
 <span>{formatBytes(database.fileSize)}</span>
 <span>•</span>
 <span>{new Date(database.uploadedAt).toLocaleString()}</span>
 </div>
 </div>
 <FileArchive className="h-5 w-5 shrink-0 text-muted-foreground" />
 </button>
 );
 })}
 </div>
 ) : (
 <div className="border border-dashed border-border px-4 py-10 text-center text-[12px] text-muted-foreground">
 No uploaded protocols yet for this scope.
 </div>
 )}
 </div>
 </div>
 </TabsContent>

 <TabsContent value="editor" className="min-h-0 flex-1 overflow-y-auto px-4 py-3 data-[state=inactive]:hidden">
 <div className="flex min-h-0 flex-col gap-4">
 <input
 ref={andfInputRef}
 type="file"
 accept=".yml,.yaml,.andf,.dbc,.vsdb"
 className="hidden"
 onChange={(event) => {
 const file = event.target.files?.[0];
 if (file) void processAndfFile(file);
 }}
 />

 {loadedFileKind === "andf" ? (
 <>
 <section className="border border-border bg-card/30 p-2">
 <div className="mb-1.5 flex items-center justify-between gap-2">
 <div className="flex items-baseline gap-2">
 <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
 Hooks
 </div>
 <div className="text-[10px] text-muted-foreground/70 tabular-nums">
 {protocolModel.hooks.length}
 </div>
 </div>
 <Button type="button" size="sm" variant="outline" className="h-7 gap-1 px-2 text-[10px]" onClick={addHook}>
 <Plus className="h-3 w-3" />
 Add Hook
 </Button>
 </div>

 {protocolModel.hooks.length === 0 ? (
 <div className="border border-dashed border-border px-2 py-3 text-center text-[11px] text-muted-foreground">
 No hooks. Click <strong>Add Hook</strong> to attach this protocol.
 </div>
 ) : (
 <div className="divide-y divide-border border border-border">
 <div className="grid grid-cols-[minmax(0,1fr)_140px_140px_24px_24px] items-center gap-1.5 bg-card/30 px-2 py-1 text-[9px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
 <span>Expression</span>
 <span>Location</span>
 <span>Decoding</span>
 <span />
 <span />
 </div>
 {protocolModel.hooks.map((hook) => (
 <div key={hook.id} className="grid grid-cols-[minmax(0,1fr)_140px_140px_24px_24px] items-center gap-1.5 px-2 py-1">
 <InlineExpressionEditor
 value={hook.expression}
 signals={protocolSignals}
 onChange={(next) => updateHook(hook.id, { expression: next })}
 placeholder='"1"'
 dialogTitle="Edit hook expression"
 />
 <input
 value={hook.location}
 onChange={(event) => updateHook(hook.id, { location: event.target.value })}
 className="h-8 w-full border border-border bg-background/70 px-2 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
 placeholder="parser.main"
 />
 {protocolModel.decodings.length > 0 ? (
 <select
 value={hook.decoding}
 onChange={(event) => updateHook(hook.id, { decoding: event.target.value })}
 className="h-8 w-full border border-border bg-background/70 px-1.5 text-[11px] outline-none transition-colors focus:border-primary/40"
 >
 <option value="">— decoding —</option>
 {protocolModel.decodings.map((d) => (
 <option key={d.id} value={d.name}>{d.name}</option>
 ))}
 {hook.decoding && !protocolModel.decodings.some((d) => d.name === hook.decoding) ? (
 <option value={hook.decoding}>{hook.decoding} (missing)</option>
 ) : null}
 </select>
 ) : (
 <input
 value={hook.decoding}
 onChange={(event) => updateHook(hook.id, { decoding: event.target.value })}
 className="h-8 w-full border border-border bg-background/70 px-2 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
 placeholder="DecodingName"
 />
 )}
 <button
 type="button"
 onClick={() => hook.decoding && setExtendedModalStack((stack) => (stack[stack.length - 1] === hook.decoding ? stack : [...stack, hook.decoding]))}
 disabled={!hook.decoding || !protocolModel.decodings.some((d) => d.name === hook.decoding)}
 className="flex h-7 w-6 items-center justify-center text-muted-foreground transition-colors hover:bg-accent/40 hover:text-foreground disabled:cursor-not-allowed disabled:opacity-30 disabled:hover:bg-transparent"
 title={hook.decoding ? `Open decoding "${hook.decoding}"` : "No decoding selected"}
 >
 <ExternalLink className="h-3 w-3" />
 </button>
 <button
 type="button"
 onClick={() => removeHook(hook.id)}
 className="flex h-7 w-6 items-center justify-center text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
 title="Remove hook"
 >
 <Trash2 className="h-3 w-3" />
 </button>
 </div>
 ))}
 </div>
 )}
 </section>

 <section className="border border-border bg-card/30 p-4">
 <div className="mb-3 flex items-center justify-between gap-3">
 <div>
 <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
 Decodings
 </div>
 <div className="mt-1 text-[12px] text-muted-foreground">
 Named field structures referenced by hooks.
 </div>
 </div>
 <Button type="button" size="sm" variant="outline" className="h-8 gap-1.5 px-3 text-[11px]" onClick={addDecoding}>
 <Plus className="h-3.5 w-3.5" />
 Add Decoding
 </Button>
 </div>

 {protocolModel.decodings.length === 0 ? (
 <div className="border border-dashed border-border px-4 py-8 text-center text-[12px] text-muted-foreground">
 No decodings yet. Click <strong>Add Decoding</strong> to define a field structure.
 </div>
 ) : (
 <div className="space-y-3">
 {protocolModel.decodings.map((decoding) => {
 const expanded = expandedDecodings[decoding.id] ?? false;
 return (
 <div key={decoding.id} className="border border-border bg-background/40">
 <div className="flex items-center gap-2 px-3 py-2">
 <button
 type="button"
 onClick={() => toggleDecodingExpanded(decoding.id)}
 className="flex h-7 w-7 items-center justify-center text-muted-foreground hover:bg-accent/40"
 >
 {expanded ? <ChevronDown className="h-4 w-4" /> : <ChevronRight className="h-4 w-4" />}
 </button>
 <input
 value={decoding.name}
 onChange={(event) => updateDecoding(decoding.id, { name: event.target.value })}
 className="h-8 flex-1 border border-border bg-background/70 px-2 font-mono text-[12px] outline-none transition-colors focus:border-primary/40"
 placeholder="DecodingName"
 />
 <Button type="button" size="sm" variant="ghost" className="h-7 gap-1 px-2 text-[10px] text-muted-foreground hover:text-destructive" onClick={() => removeDecoding(decoding.id)}>
 <Trash2 className="h-3.5 w-3.5" />
 Remove
 </Button>
 </div>
 {expanded ? (
 <div className="border-t border-border px-3 py-3">
 <DecodingMessageEditor
 name={decoding.name}
 bodyYaml={decoding.bodyYaml}
 resolveExtend={resolveExtend}
 decodingNames={protocolModel.decodings.map((d) => d.name).filter((n) => n !== decoding.name)}
 signals={protocolSignals}
 onChange={(nextYaml) => updateDecoding(decoding.id, { bodyYaml: nextYaml })}
 onOpenExtended={(name) => setExtendedModalStack((stack) => (stack[stack.length - 1] === name ? stack : [...stack, name]))}
 />
 </div>
 ) : null}
 </div>
 );
 })}
 </div>
 )}
 </section>

 <Button type="button" className="w-full gap-2" disabled={andfSaving} onClick={() => void saveDraft()}>
 <UploadCloud className="h-4 w-4" />
 {andfSaving ? "Saving…" : loadedDatabaseId ? `Save Changes To ${loadedDatabaseName ?? andfName}` : "Save Protocol"}
 </Button>
 </>
 ) : (
 <div className="flex min-h-0 flex-col border border-border bg-card/30 p-4">
 <div className="mb-3 flex items-center justify-between gap-3">
 <div>
 <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
 Source · {fileKindLabel(loadedFileKind)}
 </div>
 <div className="mt-1 text-[12px] text-muted-foreground">
 Edit the raw {fileKindLabel(loadedFileKind)} contents and save it back to the selected scope.
 </div>
 </div>
 </div>
 <div className="flex min-h-0 flex-1 flex-col">
 <div className="mb-1.5 flex items-center justify-between">
 <label className="text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground" htmlFor="raw-editor">Source</label>
 <span className="text-[10px] text-muted-foreground">raw {fileKindLabel(loadedFileKind)} content</span>
 </div>
 <textarea
 id="raw-editor"
 value={rawDraft}
 onChange={(event) => setRawDraft(event.target.value)}
 className="min-h-0 flex-1 border border-border bg-background/75 px-4 py-4 font-mono text-[12px] leading-5 text-foreground outline-none transition-colors focus:border-primary/40"
 spellCheck={false}
 placeholder={`Load a ${fileKindLabel(loadedFileKind)} file from the library or via Upload.`}
 />
 </div>
 <Button type="button" className="mt-4 w-full gap-2" disabled={andfSaving} onClick={() => void saveDraft()}>
 <UploadCloud className="h-4 w-4" />
 {andfSaving ? "Saving…" : loadedDatabaseId ? `Save Changes To ${loadedDatabaseName ?? andfName}` : "Save Protocol"}
 </Button>
 </div>
 )}
 </div>
 </TabsContent>
 </Tabs>
 </div>
 </div>
 </section>
 <ExtendedDecodingModal
 stack={extendedModalStack}
 decodings={protocolModel.decodings}
 resolveExtend={resolveExtend}
 signals={protocolSignals}
 onUpdateBody={(name, body) => {
 const target = protocolModel.decodings.find((d) => d.name === name);
 if (target) updateDecoding(target.id, { bodyYaml: body });
 }}
 onPush={(name) => setExtendedModalStack((stack) => (stack[stack.length - 1] === name ? stack : [...stack, name]))}
 onPop={() => setExtendedModalStack((stack) => stack.slice(0, -1))}
 onClose={() => setExtendedModalStack([])}
 />
 </AnalysisShell>
 );
}

function ProtocolActionsMenu({
 onImport,
 onNew,
 onCopy,
 onExport,
}: {
 onImport: () => void;
 onNew: () => void;
 onCopy: () => void;
 onExport: () => void;
}) {
 const [menuOpen, setMenuOpen] = useState(false);
 const menuRef = useRef<HTMLDivElement | null>(null);

 useEffect(() => {
 if (!menuOpen) return;
 const handle = (event: MouseEvent) => {
 if (menuRef.current && !menuRef.current.contains(event.target as Node)) {
 setMenuOpen(false);
 }
 };
 const handleKey = (event: KeyboardEvent) => {
 if (event.key === "Escape") setMenuOpen(false);
 };
 document.addEventListener("mousedown", handle);
 document.addEventListener("keydown", handleKey);
 return () => {
 document.removeEventListener("mousedown", handle);
 document.removeEventListener("keydown", handleKey);
 };
 }, [menuOpen]);

 const runAction = (fn: () => void) => () => {
 setMenuOpen(false);
 fn();
 };

 return (
 <div className="relative" ref={menuRef}>
 <Button
 type="button"
 variant="outline"
 size="sm"
 className="h-8 gap-1.5 px-2 text-[11px]"
 aria-haspopup="menu"
 aria-expanded={menuOpen}
 onClick={() => setMenuOpen((v) => !v)}
 >
 <MoreHorizontal className="h-3.5 w-3.5" />
 Actions
 </Button>
 {menuOpen ? (
 <div
 role="menu"
 className="absolute right-0 top-full z-30 mt-1 w-52 overflow-hidden border border-border bg-popover py-1 text-[12px] shadow-lg"
 >
 <button type="button" role="menuitem" onClick={runAction(onImport)} className="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-accent/40">
 <FileCode2 className="h-3.5 w-3.5" />
 Import…
 </button>
 <button type="button" role="menuitem" onClick={runAction(onNew)} className="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-accent/40">
 <Sparkles className="h-3.5 w-3.5" />
 New Protocol
 </button>
 <button type="button" role="menuitem" onClick={runAction(onCopy)} className="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-accent/40">
 <Copy className="h-3.5 w-3.5" />
 Copy YAML
 </button>
 <button type="button" role="menuitem" onClick={runAction(onExport)} className="flex w-full items-center gap-2 px-3 py-1.5 text-left hover:bg-accent/40">
 <Download className="h-3.5 w-3.5" />
 Export…
 </button>
 </div>
 ) : null}
 </div>
 );
}

function DecodingMessageEditor({
 name,
 bodyYaml,
 resolveExtend,
 decodingNames,
 signals,
 onChange,
	onOpenExtended,
}: {
	name: string;
	bodyYaml: string;
	resolveExtend?: ExtendResolver;
	decodingNames?: string[];
	signals?: SignalEntry[];
	onChange: (next: string) => void;
	onOpenExtended?: (name: string) => void;
}) {
	const decoding = useMemo<MessageDecoding>(() => parseDecodingYaml(name, bodyYaml), [name, bodyYaml]);
	const handleChange = useCallback(
		(next: MessageDecoding) => {
			onChange(serializeDecoding(next));
		},
		[onChange],
	);
	return <MessageEditor decoding={decoding} onChange={handleChange} resolveExtend={resolveExtend} decodingNames={decodingNames} signals={signals} onOpenExtended={onOpenExtended} />;
}

function ExtendedDecodingModal({
 stack,
 decodings,
 resolveExtend,
 signals,
 onUpdateBody,
 onPush,
 onPop,
 onClose,
}: {
 stack: string[];
 decodings: ProtocolDecoding[];
 resolveExtend: ExtendResolver;
 signals: SignalEntry[];
 onUpdateBody: (name: string, body: string) => void;
 onPush: (name: string) => void;
 onPop: () => void;
 onClose: () => void;
}) {
 const open = stack.length > 0;
 const currentName = stack[stack.length - 1] ?? null;
 const decoding = currentName ? decodings.find((d) => d.name === currentName) ?? null : null;
 const decodingNames = decodings.map((d) => d.name).filter((n) => n !== currentName);
 const popTo = (index: number) => {
  for (let k = stack.length - 1; k > index; k -= 1) onPop();
 };
 return (
  <Dialog open={open} onOpenChange={(next) => { if (!next) onClose(); }}>
   <DialogPopup className="!w-[min(calc(100vw-2rem),1100px)] !max-h-[92vh]">
    <DialogHeader className="!py-2">
     <div className="flex min-w-0 flex-1 items-center gap-2">
      {stack.length > 1 ? (
       <button
        type="button"
        onClick={onPop}
        className="flex h-6 w-6 shrink-0 items-center justify-center border border-border bg-background/60 text-muted-foreground transition-colors hover:border-primary/40 hover:text-foreground"
        title="Back"
        aria-label="Back"
       >
        <ChevronLeft className="h-3.5 w-3.5" />
       </button>
      ) : null}
      <DialogTitle className="sr-only">{currentName ?? "Decoding"}</DialogTitle>
      <nav aria-label="Decoding stack" className="flex min-w-0 flex-1 items-center gap-1 overflow-x-auto text-[12px]">
       {stack.map((name, i) => {
        const isLast = i === stack.length - 1;
        return (
         <Fragment key={`${name}-${i}`}>
          {i > 0 ? <span className="shrink-0 text-muted-foreground">/</span> : null}
          {isLast ? (
           <span className="truncate font-mono font-medium text-foreground" title={name}>
            {name}
           </span>
          ) : (
           <button
            type="button"
            onClick={() => popTo(i)}
            className="truncate font-mono text-muted-foreground transition-colors hover:text-foreground"
            title={`Back to ${name}`}
           >
            {name}
           </button>
          )}
         </Fragment>
        );
       })}
      </nav>
     </div>
    </DialogHeader>
    <DialogBody>
     {decoding ? (
      <DecodingMessageEditor
       name={decoding.name}
       bodyYaml={decoding.bodyYaml}
       resolveExtend={resolveExtend}
       decodingNames={decodingNames}
       signals={signals}
       onChange={(nextYaml) => onUpdateBody(decoding.name, nextYaml)}
       onOpenExtended={(nextName) => onPush(nextName)}
      />
     ) : (
      <div className="text-[12px] text-muted-foreground">
       Decoding {currentName ? <span className="font-mono">{currentName}</span> : null} not found in this protocol.
      </div>
     )}
    </DialogBody>
   </DialogPopup>
  </Dialog>
 );
}
