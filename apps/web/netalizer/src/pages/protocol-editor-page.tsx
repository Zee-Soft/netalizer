import {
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
import { useNavigate, useOutletContext, useSearchParams } from "react-router-dom";
import { Button } from "@/components/ui/button";
import { Dialog, DialogPopup, DialogHeader, DialogTitle, DialogBody } from "@/components/ui/dialog";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import {
 MessageEditor,
 SharedFieldDetailPanel,
 parseDecodingYaml,
 serializeDecoding,
 parseSignalTemplateYaml,
 templateBodyToField,
 fieldToTemplateBody,
 type MessageDecoding,
 type SignalTemplate,
 type ExtendResolution,
 type ExtendResolver,
} from "@/features/protocols/components/message-editor";
import { InlineExpressionEditor } from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import type { SignalEntry } from "@/features/analysis/components/expression-dialog/signal-catalog";
import {
 fetchGlobalProtocolContent,
 fetchProtocolDatabaseContent,
 listProtocolDatabases,
 listVehicleContext,
 updateGlobalProtocol,
 updateProtocolDatabase,
 uploadGlobalProtocol,
 uploadProtocolDatabase,
} from "@/features/analysis/lib/parser-client";
import type {
 ProtocolDatabaseRecord,
 ProtocolDatabaseUploadOptions,
 PlatformRecord,
 GlobalProtocolRecord,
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

type ProtocolSignalTemplate = {
 id: string;
 name: string;
 bodyYaml: string;
};

type ProtocolModel = {
 metadata: Record<string, unknown>;
 hooks: ProtocolHook[];
 decodings: ProtocolDecoding[];
 signalTemplates: ProtocolSignalTemplate[];
 decodingsKey: "decodings" | "variables";
};

let __idCounter = 0;
const nextId = (prefix: string) => `${prefix}-${Date.now().toString(36)}-${(__idCounter++).toString(36)}`;

function emptyProtocolModel(): ProtocolModel {
 return {
 metadata: { version: "1.0.0" },
 hooks: [],
 decodings: [],
 signalTemplates: [],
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
 const rawTemplates =
 obj.signal_templates && typeof obj.signal_templates === "object" && !Array.isArray(obj.signal_templates)
 ? (obj.signal_templates as Record<string, unknown>)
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
 const decodings: ProtocolDecoding[] = [];
 const signalTemplates: ProtocolSignalTemplate[] = [];

 // Existing signal_templates section.
 for (const [name, body] of Object.entries(rawTemplates)) {
 signalTemplates.push({
 id: nextId("tpl"),
 name,
 bodyYaml: YAML.stringify(body).trimEnd(),
 });
 }

 // Decodings — auto-migrate fieldless ones with length/format into signal_templates.
 for (const [name, body] of Object.entries(rawDecodings)) {
 const isObj = body && typeof body === "object" && !Array.isArray(body);
 const o = isObj ? (body as Record<string, unknown>) : {};
 const hasFields = Array.isArray(o.fields) && (o.fields as unknown[]).length > 0;
 const hasLength = o.length != null;
 if (!hasFields && hasLength) {
 // Migrate to template (drop name/tag/type from the body, only keep relevant keys).
 const tplBody: Record<string, unknown> = {};
 if (typeof o.long_name === "string") tplBody.long_name = o.long_name;
 tplBody.length = o.length;
 if (typeof o.format === "string") tplBody.format = o.format;
 if (Array.isArray(o.states)) tplBody.states = o.states;
 // Preserve any other unrecognised keys.
 for (const [k, v] of Object.entries(o)) {
 if (!["name", "long_name", "tag", "type", "length", "format", "fields", "states"].includes(k)) {
 tplBody[k] = v;
 }
 }
 signalTemplates.push({
 id: nextId("tpl"),
 name,
 bodyYaml: YAML.stringify(tplBody).trimEnd(),
 });
 continue;
 }
 decodings.push({
 id: nextId("dec"),
 name,
 bodyYaml: YAML.stringify(body).trimEnd(),
 });
 }

 const metadata: Record<string, unknown> = { ...obj };
 delete metadata.hooks;
 delete metadata.decodings;
 delete metadata.variables;
 delete metadata.signal_templates;
 return { metadata, hooks, decodings, signalTemplates, decodingsKey };
}

function serializeProtocolModel(model: ProtocolModel): string {
 const out: Record<string, unknown> = { ...model.metadata };
 out.hooks = model.hooks.map((h) => ({
 expression: h.expression,
 location: h.location,
 decoding: h.decoding,
 }));
 if (model.signalTemplates.length > 0) {
 const tplMap: Record<string, unknown> = {};
 for (const t of model.signalTemplates) {
 let parsed: unknown;
 try {
 parsed = t.bodyYaml.trim().length === 0 ? null : YAML.parse(t.bodyYaml);
 } catch {
 parsed = t.bodyYaml;
 }
 tplMap[t.name || "Unnamed"] = parsed;
 }
 out.signal_templates = tplMap;
 }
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

function tagFromName(value: string): string {
 return value.toLowerCase().trim().replace(/\s+/g, "_");
}

function extractHookLocationsFromYaml(raw: string): string[] {
 if (!raw || !raw.trim()) return [];
 let doc: unknown;
 try {
 doc = YAML.parse(raw);
 } catch {
 return [];
 }
 if (!doc || typeof doc !== "object" || Array.isArray(doc)) return [];
 const obj = doc as Record<string, unknown>;
 const out: string[] = [];

 const collectFromFields = (decodingTag: string, fields: unknown) => {
 if (!Array.isArray(fields)) return;
 for (const entry of fields) {
 if (!entry || typeof entry !== "object" || Array.isArray(entry)) continue;
 const f = entry as Record<string, unknown>;
 if (typeof f.type === "string" && f.type === "hook") {
 const fieldTag =
 (typeof f.tag === "string" && f.tag) ||
 (typeof f.name === "string" && tagFromName(f.name)) ||
 "";
 if (fieldTag) out.push(`${decodingTag}.${fieldTag}`);
 }
 // Nested groups can also contain hook fields.
 if (Array.isArray(f.fields)) collectFromFields(decodingTag, f.fields);
 }
 };

 const visitDecodings = (group: unknown) => {
 if (!group || typeof group !== "object" || Array.isArray(group)) return;
 for (const [key, value] of Object.entries(group as Record<string, unknown>)) {
 if (!value || typeof value !== "object" || Array.isArray(value)) continue;
 const d = value as Record<string, unknown>;
 const dtag =
 (typeof d.tag === "string" && d.tag) ||
 (typeof d.name === "string" && tagFromName(d.name)) ||
 tagFromName(key);
 collectFromFields(dtag, d.fields);
 }
 };

 visitDecodings(obj.decodings);
 visitDecodings(obj.variables);
 return out;
}

type FileKind = "andf" | "dbc" | "vsdb";

function detectFileKind(name: string): FileKind {
 const lower = name.toLowerCase();
 if (lower.endsWith(".dbc")) return "dbc";
 if (lower.endsWith(".vsdb")) return "vsdb";
 return "andf";
}

function protocolExtensionForKind(kind: FileKind) {
 return kind === "dbc" ? ".dbc" : kind === "vsdb" ? ".vsdb" : ".yaml";
}

function normalizeProtocolFileName(value: string, kind: FileKind) {
 const trimmed = value.trim();
 const fallback = `custom-protocol${protocolExtensionForKind(kind)}`;
 if (!trimmed) return fallback;

 const sanitized = trimmed.replace(/[\\/]+/g, "-").trim();
 if (!sanitized) return fallback;

 const validExtension =
  kind === "andf"
    ? /\.(yml|yaml)$/i
    : kind === "dbc"
     ? /\.dbc$/i
     : /\.vsdb$/i;

 if (validExtension.test(sanitized)) return sanitized;

 const stem = sanitized.replace(/\.[^.]+$/, "").trim() || "custom-protocol";
 return `${stem}${protocolExtensionForKind(kind)}`;
}

function protocolDisplayNameFromInput(value: string) {
 const trimmed = value.trim();
 if (!trimmed) return undefined;
 const stripped = trimmed.replace(/\.(yml|yaml|dbc|vsdb)$/i, "").trim();
 return stripped || trimmed;
}

function formatBytes(bytes: number) {
 if (bytes < 1024) return `${bytes} B`;
 if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
 return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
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
 database: Pick<ProtocolDatabaseRecord, "platformId">,
 selection: { platformId: string },
) {
 if (!selection.platformId) return true;
 return database.platformId === selection.platformId;
}

export default function ProtocolEditorPage() {
 const navigate = useNavigate();
 const [searchParams] = useSearchParams();
 const outletContext = useOutletContext<
 {
 refresh?: () => Promise<void>;
 databases?: ProtocolDatabaseRecord[];
 globalProtocols?: GlobalProtocolRecord[];
 } | null
 >();

 const databaseInputRef = useRef<HTMLInputElement>(null);
 const andfInputRef = useRef<HTMLInputElement>(null);

 const [platforms, setPlatforms] = useState<PlatformRecord[]>([]);
 const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
 const [selectedPlatformId, setSelectedPlatformId] = useState(searchParams.get("platformId") ?? "");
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
 const [loadedGlobalProtocolId, setLoadedGlobalProtocolId] = useState<string | null>(null);
 const [loadedFileKind, setLoadedFileKind] = useState<FileKind>("andf");
 const [expandedDecodings, setExpandedDecodings] = useState<Record<string, boolean>>({});
 const [extendedModalStack, setExtendedModalStack] = useState<string[]>([]);
 const [sharedFieldSelection, setSharedFieldSelection] = useState<
 | { kind: "decoding"; decodingId: string; fieldIndex: number }
 | { kind: "template"; templateId: string }
 | null
 >(null);

 const andfDraft = useMemo(() => serializeProtocolModel(protocolModel), [protocolModel]);

 const currentDraft = loadedFileKind === "andf" ? andfDraft : rawDraft;

 const applyAndfYaml = useCallback((raw: string) => {
 setProtocolModel(parseProtocolYaml(raw));
 }, []);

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
 const globalProtocolId = searchParams.get("globalProtocolId");
 if (!databaseId && !globalProtocolId) return;
 let cancelled = false;
 void (async () => {
 try {
 const { content, fileName } = globalProtocolId
 ? await fetchGlobalProtocolContent(globalProtocolId)
 : await fetchProtocolDatabaseContent(databaseId!);
 if (cancelled) return;
 const kind = detectFileKind(fileName);
 if (kind === "andf") {
 applyAndfYaml(content);
 } else {
 setRawDraft(content);
 }
 setAndfName(fileName);
 setLoadedDatabaseId(globalProtocolId ?? databaseId);
 setLoadedDatabaseName(fileName);
 setLoadedGlobalProtocolId(globalProtocolId ?? null);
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
  const param = searchParams.get("platformId") ?? "";
  setSelectedPlatformId((current) => (current === param ? current : param));
 }, [searchParams]);

 useEffect(() => {
  if (platforms.length === 0) return;
  if (selectedPlatformId && !platforms.some((vt) => vt.id === selectedPlatformId)) {
   setSelectedPlatformId("");
  }
 }, [selectedPlatformId, platforms]);

 const refresh = useCallback(async () => {
 setDatabasesPending(true);
 setContextPending(true);
 setDatabaseError(null);
 try {
 const [databaseList, context] = await Promise.all([
 listProtocolDatabases(),
 listVehicleContext(),
 ]);
 setDatabases(databaseList);
 setPlatforms(context.platforms);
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

 const buildScopeOptions = useCallback((): ProtocolDatabaseUploadOptions => {
  return { platformId: selectedPlatformId };
 }, [selectedPlatformId]);

 const filteredDatabases = useMemo(
  () => databases.filter((database) => matchesProtocolSelection(database, {
   platformId: selectedPlatformId,
  })),
  [databases, selectedPlatformId],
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
 setLoadedGlobalProtocolId(null);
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

 // Hook-location autocomplete: collect every `type: hook` field from peer protocols
 // on this version + every global protocol, plus the special root and the user's own draft.
 const peerDatabases = useMemo(() => {
 const all = outletContext?.databases ?? [];
 const currentRecord = loadedDatabaseId
 ? all.find((db) => db.id === loadedDatabaseId)
 : null;
 const currentVersionId =
 currentRecord?.platformVersionId ?? null;
 if (loadedGlobalProtocolId) return [];
 if (currentVersionId) {
 return all.filter(
 (db) => db.platformVersionId === currentVersionId && db.id !== loadedDatabaseId,
 );
 }
 if (selectedPlatformId) {
 return all.filter(
 (db) => db.platformId === selectedPlatformId && db.id !== loadedDatabaseId,
 );
 }
 return [];
 }, [
 outletContext?.databases,
 loadedDatabaseId,
 loadedGlobalProtocolId,
 selectedPlatformId,
 ]);

 const peerGlobals = useMemo(
 () =>
 (outletContext?.globalProtocols ?? []).filter(
 (gp) => gp.id !== loadedGlobalProtocolId,
 ),
 [outletContext?.globalProtocols, loadedGlobalProtocolId],
 );

 const [peerHookLocations, setPeerHookLocations] = useState<string[]>([]);
 const [peerExtendSources, setPeerExtendSources] = useState<{
 decodings: Map<string, MessageDecoding>;
 templates: Map<string, SignalTemplate>;
 }>(() => ({ decodings: new Map(), templates: new Map() }));
 const peerContentCache = useRef<Map<string, string>>(new Map());

 useEffect(() => {
 let cancelled = false;
 const dbIds = peerDatabases.map((db) => db.id);
 const globalIds = peerGlobals.map((gp) => gp.id);
 void (async () => {
 const collected: string[] = [];
 const peerYamls: string[] = [];
 for (const id of dbIds) {
 try {
 let yaml = peerContentCache.current.get(`db:${id}`);
 if (yaml === undefined) {
 const result = await fetchProtocolDatabaseContent(id);
 yaml = result.content;
 peerContentCache.current.set(`db:${id}`, yaml);
 }
 collected.push(...extractHookLocationsFromYaml(yaml));
 peerYamls.push(yaml);
 } catch {
 // Skip peers we cannot read.
 }
 if (cancelled) return;
 }
 for (const id of globalIds) {
 try {
 let yaml = peerContentCache.current.get(`gp:${id}`);
 if (yaml === undefined) {
 const result = await fetchGlobalProtocolContent(id);
 yaml = result.content;
 peerContentCache.current.set(`gp:${id}`, yaml);
 }
 collected.push(...extractHookLocationsFromYaml(yaml));
 peerYamls.push(yaml);
 } catch {
 // Skip peers we cannot read.
 }
 if (cancelled) return;
 }
 if (cancelled) return;
 setPeerHookLocations(collected);
 // Build peer extend lookup: collect every decoding / signal_template
 // from peer YAMLs so cross-protocol `extend: MACAddress` etc resolves.
 const peerDecodings = new Map<string, MessageDecoding>();
 const peerTemplates = new Map<string, SignalTemplate>();
 for (const yaml of peerYamls) {
 const model = parseProtocolYaml(yaml);
 for (const d of model.decodings) {
 if (!peerDecodings.has(d.name)) {
 peerDecodings.set(d.name, parseDecodingYaml(d.name, d.bodyYaml));
 }
 }
 for (const t of model.signalTemplates) {
 if (!peerTemplates.has(t.name)) {
 peerTemplates.set(t.name, parseSignalTemplateYaml(t.name, t.bodyYaml));
 }
 }
 }
 setPeerExtendSources({ decodings: peerDecodings, templates: peerTemplates });
 })();
 return () => {
 cancelled = true;
 };
 }, [peerDatabases, peerGlobals]);

 const availableHookLocations = useMemo(() => {
 const own = extractHookLocationsFromYaml(andfDraft);
 const set = new Set<string>(["parser.main", ...own, ...peerHookLocations]);
 return Array.from(set).sort((a, b) => a.localeCompare(b));
 }, [andfDraft, peerHookLocations]);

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

 const updateSignalTemplate = useCallback(
 (id: string, patch: Partial<Omit<ProtocolSignalTemplate, "id">>) => {
 setProtocolModel((current) => ({
 ...current,
 signalTemplates: current.signalTemplates.map((t) => (t.id === id ? { ...t, ...patch } : t)),
 }));
 },
 [],
 );

 const removeSignalTemplate = useCallback((id: string) => {
 setProtocolModel((current) => ({
 ...current,
 signalTemplates: current.signalTemplates.filter((t) => t.id !== id),
 }));
 }, []);

 const addSignalTemplate = useCallback(() => {
 const newId = nextId("tpl");
 setProtocolModel((current) => {
 const baseName = "NewTemplate";
 let name = baseName;
 let suffix = 1;
 const existing = new Set(current.signalTemplates.map((t) => t.name));
 while (existing.has(name)) {
 suffix += 1;
 name = `${baseName}${suffix}`;
 }
 return {
 ...current,
 signalTemplates: [
 ...current.signalTemplates,
 { id: newId, name, bodyYaml: "length: 8\nformat: hex" },
 ],
 };
 });
 setNotice("Added a new signal template.");
 }, []);

 const toggleDecodingExpanded = useCallback((id: string) => {
 setExpandedDecodings((current) => ({ ...current, [id]: !current[id] }));
 }, []);

 const resolveExtend = useMemo<ExtendResolver>(() => {
 const byName = new Map<string, MessageDecoding>();
 for (const d of protocolModel.decodings) {
 byName.set(d.name, parseDecodingYaml(d.name, d.bodyYaml));
 }
 const templatesByName = new Map<string, SignalTemplate>();
 for (const t of protocolModel.signalTemplates) {
 templatesByName.set(t.name, parseSignalTemplateYaml(t.name, t.bodyYaml));
 }
 // Fall back to peer-protocol decodings/templates so cross-file `extend` refs
 // (e.g. arp.yml -> MACAddress in ethernet.yml) resolve in the editor too.
 for (const [name, decoding] of peerExtendSources.decodings) {
 if (!byName.has(name)) byName.set(name, decoding);
 }
 for (const [name, template] of peerExtendSources.templates) {
 if (!templatesByName.has(name)) templatesByName.set(name, template);
 }
 const cache = new Map<string, ExtendResolution | null>();
 const visit = (name: string, stack: Set<string>): ExtendResolution | null => {
 if (cache.has(name)) return cache.get(name) ?? null;
 if (stack.has(name)) return null;
 // Templates take precedence (they're the canonical reusable signal definitions).
 const tpl = templatesByName.get(name);
 if (tpl) {
 const raw = tpl.length.trim();
 const n = Number(raw);
 const bits = raw !== "" && !Number.isNaN(n) && Number.isFinite(n) ? n : null;
 const value: ExtendResolution = { bits, format: tpl.format };
 cache.set(name, value);
 return value;
 }
 const d = byName.get(name);
 if (!d) {
 cache.set(name, null);
 return null;
 }
 stack.add(name);
 // Prefer the decoding's explicit `length:` when present (e.g. groups like MACAddress
 // declare `length: 48` and contain overlay sub-fields whose summed lengths would
 // mis-report the total).
 const explicitRaw = (d.length ?? "").trim();
 const explicitN = explicitRaw === "" ? NaN : Number(explicitRaw);
 const hasExplicit = explicitRaw !== "" && !Number.isNaN(explicitN) && Number.isFinite(explicitN);
 let total = 0;
 let bitsResolved: number | null = 0;
 if (hasExplicit) {
 total = explicitN;
 } else {
 for (const f of d.fields) {
 // Skip overlay fields (anchored via `start:`) — they re-describe bits inside
 // a sibling rather than appending new bits.
 if (f.start != null && f.start.trim() !== "") continue;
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
 }, [protocolModel.decodings, protocolModel.signalTemplates, peerExtendSources]);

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
 anchor.download = normalizeProtocolFileName(andfName, loadedFileKind);
 anchor.click();
 URL.revokeObjectURL(url);
 setNotice("Downloaded protocol draft.");
 }, [currentDraft, andfName, loadedFileKind]);

 const resetDraft = useCallback(() => {
 setProtocolModel(parseProtocolYaml(DEFAULT_PROTOCOL_YAML));
 setRawDraft("");
 setAndfName("custom-protocol.yml");
 setLoadedDatabaseId(null);
 setLoadedDatabaseName(null);
 setLoadedGlobalProtocolId(null);
 setLoadedFileKind("andf");
 setExpandedDecodings({});
 setDatabaseError(null);
 setNotice("Started a fresh protocol draft.");
 }, []);

 const saveDraft = useCallback(async () => {
 const isEditingGlobal = loadedGlobalProtocolId !== null;
 const isBuiltinGlobal =
 isEditingGlobal && loadedGlobalProtocolId!.startsWith("builtin:");
 if (isBuiltinGlobal) {
 setDatabaseError(
 "Built-in global protocols are read-only. Use 'New' to create a copy, then save it under a platform.",
 );
 return;
 }
 if (!isEditingGlobal && !selectedPlatformId) {
 setDatabaseError(
 "Select a platform from the tree before saving this protocol.",
 );
 return;
 }
 setAndfSaving(true);
 setDatabaseError(null);
 setNotice(null);
 try {
 const mime = loadedFileKind === "andf" ? "text/yaml" : "application/octet-stream";
    const fileName = normalizeProtocolFileName(andfName, loadedFileKind);
    const displayName = protocolDisplayNameFromInput(andfName);
    const file = new File([currentDraft], fileName, { type: mime });
 if (isEditingGlobal) {
    const uploaded = loadedGlobalProtocolId
    ? await updateGlobalProtocol(loadedGlobalProtocolId, file, { name: displayName })
    : await uploadGlobalProtocol(file, { name: displayName });
 setLoadedGlobalProtocolId(uploaded.id);
 setLoadedDatabaseId(uploaded.id);
 setLoadedDatabaseName(uploaded.name);
 setNotice(`Saved global protocol ${uploaded.name}.`);
 void outletContext?.refresh?.();
 return;
 }
 const uploaded = loadedDatabaseId
 ? await updateProtocolDatabase(loadedDatabaseId, file, {
  ...buildScopeOptions(),
    name: displayName,
   })
 : await uploadProtocolDatabase(file, {
  ...buildScopeOptions(),
    name: displayName,
   });
 setDatabases((current) => [uploaded, ...current.filter((item) => item.id !== uploaded.id)]);
 setLoadedDatabaseId(uploaded.id);
 setLoadedDatabaseName(uploaded.name);
 setNotice(loadedDatabaseId ? `Saved changes to ${uploaded.name}.` : "Persisted protocol successfully.");
 void outletContext?.refresh?.();
 } catch (caught) {
 setDatabaseError(caught instanceof Error ? caught.message : "Unable to persist protocol draft");
 } finally {
 setAndfSaving(false);
 }
 }, [
 andfName,
 buildScopeOptions,
 currentDraft,
 loadedDatabaseId,
 loadedFileKind,
 loadedGlobalProtocolId,
 outletContext,
 selectedPlatformId,
 ]);

 return (
 <>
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
 {!selectedPlatformId ? (
 <span className="shrink-0 border border-amber-500/40 bg-amber-500/10 px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-amber-300">
 No platform selected
 </span>
 ) : null}
 </div>
 <div className="flex shrink-0 items-center gap-1.5">
 <ProtocolActionsMenu
 onImport={() => andfInputRef.current?.click()}
 onNew={resetDraft}
 onCopy={() => void copyDraft()}
 onExport={downloadDraft}
 />
 <Button type="button" variant="outline" size="sm" className="h-8 gap-1.5 px-3 text-[11px]" onClick={() => void refresh()} disabled={databasesPending || contextPending}>
 <Database className="h-3.5 w-3.5" />
 {databasesPending || contextPending ? "Refreshing…" : "Refresh"}
 </Button>
 </div>
 </div>

 <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
 <div className="min-h-0 flex flex-1 flex-col overflow-hidden">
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
 if (selectedPlatformId) params.set("platformId", selectedPlatformId);
 navigate(`/platforms/editor?${params.toString()}`);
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

 <TabsContent value="editor" className="min-h-0 flex-1 overflow-hidden px-4 py-3 data-[state=inactive]:hidden">
 <div className="flex h-full min-h-0 flex-col gap-4">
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
 <div className="flex min-h-0 flex-1 flex-col gap-4">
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
 <div className="border border-border">
 <div className="grid grid-cols-[minmax(0,1fr)_140px_140px_24px_24px] items-center gap-1.5 bg-card/30 px-2 py-1 text-[9px] font-semibold uppercase tracking-[0.14em] text-muted-foreground">
 <span>Expression</span>
 <span>Location</span>
 <span>Decoding</span>
 <span />
 <span />
 </div>
 <div className="max-h-[40vh] divide-y divide-border overflow-y-auto">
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
 list="netalizer-hook-locations"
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
 </div>
 )}
 </section>

 <div className="grid min-h-0 flex-1 gap-3 overflow-y-auto lg:grid-cols-[minmax(0,1fr)_360px]">
 <div className="flex min-w-0 flex-col gap-3">
 <section className="flex flex-col border border-border bg-card/30 p-4">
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
 selectedFieldIndex={sharedFieldSelection?.kind === "decoding" && sharedFieldSelection.decodingId === decoding.id ? sharedFieldSelection.fieldIndex : null}
 onSelectedFieldIndexChange={(idx) => setSharedFieldSelection(idx == null ? null : { kind: "decoding", decodingId: decoding.id, fieldIndex: idx })}
 hideDetailPanel
 />
 </div>
 ) : null}
 </div>
 );
 })}
 </div>
 )}
 </section>

 <section className="flex flex-col border border-border bg-card/30 p-4">
 <div className="mb-3 flex items-center justify-between gap-3">
 <div>
 <div className="text-[11px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
 Signal Templates
 </div>
 <div className="mt-1 text-[12px] text-muted-foreground">
 Reusable signals (length, format, states, …). Reference via <code className="font-mono">extend:</code> on a field.
 </div>
 </div>
 <Button type="button" size="sm" variant="outline" className="h-8 gap-1.5 px-3 text-[11px]" onClick={addSignalTemplate}>
 <Plus className="h-3.5 w-3.5" />
 Add Template
 </Button>
 </div>
 {protocolModel.signalTemplates.length === 0 ? (
 <div className="border border-dashed border-border px-4 py-6 text-center text-[12px] text-muted-foreground">
 No signal templates yet.
 </div>
 ) : (
 <div className="space-y-1.5">
 {protocolModel.signalTemplates.map((tpl) => {
 const parsed = parseSignalTemplateYaml(tpl.name, tpl.bodyYaml);
 const selected = sharedFieldSelection?.kind === "template" && sharedFieldSelection.templateId === tpl.id;
 const bits = parsed.length;
 const fmt = parsed.format ?? "—";
 const stateCount = parsed.states.length;
 return (
 <div
 key={tpl.id}
 className={`flex items-center gap-2 border bg-background/40 px-2 py-1.5 transition-colors ${selected ? "border-primary/60 ring-1 ring-primary/30" : "border-border hover:border-primary/30"}`}
 >
 <button
 type="button"
 onClick={() => setSharedFieldSelection({ kind: "template", templateId: tpl.id })}
 className="flex flex-1 items-center gap-2 text-left"
 title="Edit signal"
 >
 <span className="border border-primary/40 bg-primary/10 px-1.5 py-0.5 font-mono text-[9px] font-semibold uppercase tracking-[0.18em] text-primary">
 Tpl
 </span>
 <span className="flex-1 truncate font-mono text-[12px]">{tpl.name || "(unnamed)"}</span>
 <span className="hidden text-[10px] text-muted-foreground tabular-nums sm:inline">
 {bits === "" ? "?" : `${bits} bit${bits === "1" ? "" : "s"}`}
 </span>
 <span className="hidden text-[10px] text-muted-foreground sm:inline">·</span>
 <span className="hidden font-mono text-[10px] text-muted-foreground sm:inline">{fmt}</span>
 {stateCount > 0 ? (
 <span className="hidden border border-border bg-background/60 px-1.5 py-0.5 text-[9px] uppercase tracking-[0.18em] text-muted-foreground sm:inline">
 {stateCount} state{stateCount === 1 ? "" : "s"}
 </span>
 ) : null}
 </button>
 <input
 value={tpl.name}
 onChange={(event) => updateSignalTemplate(tpl.id, { name: event.target.value })}
 placeholder="Name"
 className="h-7 w-32 border border-border bg-background/70 px-2 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
 />
 <button
 type="button"
 onClick={() => {
 if (selected) setSharedFieldSelection(null);
 removeSignalTemplate(tpl.id);
 }}
 className="flex h-7 w-7 items-center justify-center text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
 title="Remove template"
 >
 <Trash2 className="h-3 w-3" />
 </button>
 </div>
 );
 })}
 </div>
 )}
 </section>
 </div>

 <aside className="min-h-0 overflow-y-auto pr-1 lg:sticky lg:top-0 lg:self-start lg:max-h-screen">
 {sharedFieldSelection?.kind === "decoding" ? (() => {
  const target = protocolModel.decodings.find((d) => d.id === sharedFieldSelection.decodingId);
  if (!target) {
   return (
    <div className="border border-dashed border-border px-3 py-6 text-center text-[11px] text-muted-foreground">
     Selected decoding is no longer available.
    </div>
   );
  }
  const parsed = parseDecodingYaml(target.name, target.bodyYaml);
  return (
   <div className="border border-primary/40 bg-background/60 p-2">
    <div className="mb-2 flex items-center justify-between gap-2">
     <div className="truncate text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
      Signal Editor · {target.name}
     </div>
     <Button
      type="button"
      size="sm"
      variant="ghost"
      className="h-7 px-2 text-[10px] text-muted-foreground"
      onClick={() => setSharedFieldSelection(null)}
     >
      Close
     </Button>
    </div>
    <SharedFieldDetailPanel
     decoding={parsed}
     fieldIndex={sharedFieldSelection.fieldIndex}
     resolveExtend={resolveExtend}
     decodingNames={protocolModel.decodings.map((d) => d.name).filter((n) => n !== target.name)}
     signals={protocolSignals}
     onChange={(next) => updateDecoding(target.id, { bodyYaml: serializeDecoding(next) })}
     onOpenExtended={(name) =>
      setExtendedModalStack((stack) => (stack[stack.length - 1] === name ? stack : [...stack, name]))
     }
     onClearSelection={() => setSharedFieldSelection(null)}
    />
   </div>
  );
 })() : sharedFieldSelection?.kind === "template" ? (() => {
  const tpl = protocolModel.signalTemplates.find((t) => t.id === sharedFieldSelection.templateId);
  if (!tpl) {
   return (
    <div className="border border-dashed border-border px-3 py-6 text-center text-[11px] text-muted-foreground">
     Selected signal template is no longer available.
    </div>
   );
  }
  const field = templateBodyToField(tpl.name, tpl.bodyYaml);
  const syntheticDecoding: MessageDecoding = {
   name: tpl.name,
   fields: [field],
   extra: {},
  };
  return (
   <div className="border border-primary/40 bg-background/60 p-2">
    <div className="mb-2 flex items-center justify-between gap-2">
     <div className="truncate text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
      Template Editor · {tpl.name || "(unnamed)"}
     </div>
     <Button
      type="button"
      size="sm"
      variant="ghost"
      className="h-7 px-2 text-[10px] text-muted-foreground"
      onClick={() => setSharedFieldSelection(null)}
     >
      Close
     </Button>
    </div>
    <SharedFieldDetailPanel
     decoding={syntheticDecoding}
     fieldIndex={0}
     resolveExtend={resolveExtend}
     decodingNames={protocolModel.decodings.map((d) => d.name)}
     signals={protocolSignals}
     onChange={(next) => {
      const nextField = next.fields[0];
      if (!nextField) return;
      updateSignalTemplate(tpl.id, { bodyYaml: fieldToTemplateBody(nextField) });
     }}
     onOpenExtended={(name) =>
      setExtendedModalStack((stack) => (stack[stack.length - 1] === name ? stack : [...stack, name]))
     }
     onClearSelection={() => setSharedFieldSelection(null)}
    />
   </div>
  );
 })() : (
  <div className="border border-dashed border-border px-3 py-6 text-center text-[11px] text-muted-foreground">
   Select a signal in any decoding or template to edit it here.
  </div>
 )}
 </aside>
 </div>
 </div>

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
 <datalist id="netalizer-hook-locations">
 {availableHookLocations.map((loc) => (
 <option key={loc} value={loc} />
 ))}
 </datalist>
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
 </>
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
	selectedFieldIndex,
	onSelectedFieldIndexChange,
	hideDetailPanel,
}: {
	name: string;
	bodyYaml: string;
	resolveExtend?: ExtendResolver;
	decodingNames?: string[];
	signals?: SignalEntry[];
	onChange: (next: string) => void;
	onOpenExtended?: (name: string) => void;
	selectedFieldIndex?: number | null;
	onSelectedFieldIndexChange?: (idx: number | null) => void;
	hideDetailPanel?: boolean;
}) {
	const decoding = useMemo<MessageDecoding>(() => parseDecodingYaml(name, bodyYaml), [name, bodyYaml]);
	const handleChange = useCallback(
		(next: MessageDecoding) => {
			onChange(serializeDecoding(next));
		},
		[onChange],
	);
	return (
		<MessageEditor
			decoding={decoding}
			onChange={handleChange}
			resolveExtend={resolveExtend}
			decodingNames={decodingNames}
			signals={signals}
			onOpenExtended={onOpenExtended}
			selectedFieldIndex={selectedFieldIndex}
			onSelectedFieldIndexChange={onSelectedFieldIndexChange}
			hideDetailPanel={hideDetailPanel}
		/>
	);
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
