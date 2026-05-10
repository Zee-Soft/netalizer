import {
  Anchor,
  ArrowLeftRight,
  ExternalLink,
  GitBranch,
  Info,
  Layers,
  Link2,
  List,
  Plus,
  Trash2,
  Waves,
  Webhook,
} from "lucide-react";
import { Fragment, useCallback, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import YAML from "yaml";
import { Button } from "@/components/ui/button";
import { InlineExpressionEditor } from "@/features/analysis/components/expression-dialog/manual-expression-editor";
import type { SignalEntry } from "@/features/analysis/components/expression-dialog/signal-catalog";

export type MessageFieldState = {
  id: string;
  name: string;
  value: string;
};

export type MessageField = {
  id: string;
  name: string;
  short_name?: string;
  long_name?: string;
  tag?: string;
  aliases?: string[];
  length: string;
  format?: string;
  type?: string;
  enable?: string;
  extend?: string;
  value?: string;
  start?: string;
  endian?: "big" | "little";
  summary?: boolean;
  states: MessageFieldState[];
  /** Internal: round-trips unknown keys (e.g. recursion, mask_type, lua) so we never lose data. Not shown in UI. */
  extra: Record<string, unknown>;
};

export type MessageDecoding = {
  name: string;
  long_name?: string;
  tag?: string;
  type?: string;
  /** Signal-template length (in bits). Only meaningful when `fields` is empty. */
  length?: string;
  /** Signal-template format. Only meaningful when `fields` is empty. */
  format?: string;
  fields: MessageField[];
  extra: Record<string, unknown>;
};

const FIELD_KNOWN_KEYS = new Set([
  "name",
  "short_name",
  "long_name",
  "tag",
  "aliases",
  "length",
  "format",
  "type",
  "enable",
  "extend",
  "value",
  "start",
  "endian",
  "summary",
  "states",
]);

const DECODING_KNOWN_KEYS = new Set([
  "name",
  "long_name",
  "tag",
  "type",
  "length",
  "format",
  "fields",
]);

const FORMATS = ["decimal", "hex", "binary", "ascii", "float", "signed"] as const;
// Schema types: blank = Variable (simple binary read). Others map to the `type:` discriminator.
const TYPES = ["", "group", "hook", "derived-message", "lua"] as const;
const VARIABLE_TYPE_LABEL = "variable";

let __idCounter = 0;
const nextId = (prefix: string) => `${prefix}-${Date.now().toString(36)}-${(__idCounter++).toString(36)}`;

export function parseDecodingYaml(name: string, raw: string): MessageDecoding {
  let doc: unknown;
  try {
    doc = raw.trim().length === 0 ? {} : YAML.parse(raw);
  } catch {
    doc = {};
  }
  if (!doc || typeof doc !== "object" || Array.isArray(doc)) {
    return {
      name,
      fields: [],
      extra: {},
    };
  }
  const obj = doc as Record<string, unknown>;
  const rawFields = Array.isArray(obj.fields) ? (obj.fields as unknown[]) : [];
  const fields: MessageField[] = rawFields.map((entry) => {
    const f = entry && typeof entry === "object" && !Array.isArray(entry)
      ? (entry as Record<string, unknown>)
      : {};
    const rawStates = Array.isArray(f.states) ? (f.states as unknown[]) : [];
    const states: MessageFieldState[] = rawStates.map((stateEntry) => {
      const s = stateEntry && typeof stateEntry === "object" && !Array.isArray(stateEntry)
        ? (stateEntry as Record<string, unknown>)
        : {};
      return {
        id: nextId("state"),
        name: s.name == null ? "" : String(s.name),
        value: s.value == null ? "" : String(s.value),
      };
    });
    const extra: Record<string, unknown> = {};
    for (const [k, v] of Object.entries(f)) {
      if (!FIELD_KNOWN_KEYS.has(k)) extra[k] = v;
    }
    const aliases = Array.isArray(f.aliases)
      ? (f.aliases as unknown[]).map((a) => String(a)).filter((a) => a.length > 0)
      : undefined;
    const endianRaw = f.endian == null ? undefined : String(f.endian).toLowerCase();
    const endian = endianRaw === "little" || endianRaw === "big" ? (endianRaw as "little" | "big") : undefined;
    return {
      id: nextId("field"),
      name: f.name == null ? "" : String(f.name),
      short_name: f.short_name == null ? undefined : String(f.short_name),
      long_name: f.long_name == null ? undefined : String(f.long_name),
      tag: f.tag == null ? undefined : String(f.tag),
      aliases: aliases && aliases.length > 0 ? aliases : undefined,
      length: f.length == null ? "" : String(f.length),
      format: f.format == null ? undefined : String(f.format),
      type: f.type == null ? undefined : String(f.type),
      enable: f.enable == null ? undefined : String(f.enable),
      extend: f.extend == null ? undefined : String(f.extend),
      value: f.value == null ? undefined : String(f.value),
      start: f.start == null ? undefined : String(f.start),
      endian,
      summary: typeof f.summary === "boolean" ? f.summary : undefined,
      states,
      extra,
    };
  });
  const extra: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(obj)) {
    if (!DECODING_KNOWN_KEYS.has(k)) extra[k] = v;
  }
  return {
    name: typeof obj.name === "string" ? obj.name : name,
    long_name: typeof obj.long_name === "string" ? obj.long_name : undefined,
    tag: typeof obj.tag === "string" ? obj.tag : undefined,
    type: typeof obj.type === "string" ? obj.type : undefined,
    length: obj.length == null ? undefined : String(obj.length),
    format: typeof obj.format === "string" ? obj.format : undefined,
    fields,
    extra,
  };
}

export function serializeDecoding(decoding: MessageDecoding): string {
  const out: Record<string, unknown> = {};
  if (decoding.long_name) out.long_name = decoding.long_name;
  out.name = decoding.name;
  if (decoding.tag) out.tag = decoding.tag;
  if (decoding.type) out.type = decoding.type;
  // Signal-template properties: only emit when there are no fields, otherwise
  // length/format are field-level concerns and the decoding-level ones are stale.
  if (decoding.fields.length === 0) {
    if (decoding.length != null && decoding.length !== "") {
      const n = Number(decoding.length);
      out.length = decoding.length.match(/^-?\d+$/) && !Number.isNaN(n) ? n : decoding.length;
    }
    if (decoding.format) out.format = decoding.format;
  }
  for (const [k, v] of Object.entries(decoding.extra)) {
    out[k] = v;
  }
  if (decoding.fields.length > 0) {
    out.fields = decoding.fields.map((f) => {
    const entry: Record<string, unknown> = {};
    if (f.name) entry.name = f.name;
    if (f.short_name) entry.short_name = f.short_name;
    if (f.long_name) entry.long_name = f.long_name;
    if (f.tag) entry.tag = f.tag;
    if (f.aliases && f.aliases.length > 0) entry.aliases = f.aliases;
    if (f.length !== "") {
      const asNum = Number(f.length);
      entry.length = f.length.match(/^-?\d+$/) && !Number.isNaN(asNum) ? asNum : f.length;
    }
    if (f.format) entry.format = f.format;
    if (f.type) entry.type = f.type;
    if (f.enable) entry.enable = f.enable;
    if (f.extend) entry.extend = f.extend;
    if (f.value) {
      const asNum = Number(f.value);
      entry.value = f.value.match(/^-?\d+$/) && !Number.isNaN(asNum) ? asNum : f.value;
    }
    if (f.start) {
      const asNum = Number(f.start);
      entry.start = f.start.match(/^-?\d+$/) && !Number.isNaN(asNum) ? asNum : f.start;
    }
    if (f.endian) entry.endian = f.endian;
    if (f.summary === true) entry.summary = true;
    for (const [k, v] of Object.entries(f.extra)) {
      entry[k] = v;
    }
    if (f.states.length > 0) {
      entry.states = f.states.map((s) => {
        const valNum = Number(s.value);
        const value = s.value.match(/^-?\d+$/) && !Number.isNaN(valNum)
          ? valNum
          : s.value.match(/^0x[0-9a-fA-F]+$/)
            ? Number.parseInt(s.value, 16)
            : s.value;
        return { name: s.name, value };
      });
    }
    return entry;
  });
  }
  return YAML.stringify(out).trimEnd();
}

export type SignalTemplate = {
  name: string;
  long_name?: string;
  length: string;
  format?: string;
  states: MessageFieldState[];
  extra: Record<string, unknown>;
};

const TEMPLATE_KNOWN_KEYS = new Set([
  "name",
  "long_name",
  "length",
  "format",
  "states",
]);

export function parseSignalTemplateYaml(name: string, raw: string): SignalTemplate {
  let doc: unknown;
  try {
    doc = raw.trim().length === 0 ? {} : YAML.parse(raw);
  } catch {
    doc = {};
  }
  const obj = doc && typeof doc === "object" && !Array.isArray(doc) ? (doc as Record<string, unknown>) : {};
  const rawStates = Array.isArray(obj.states) ? (obj.states as unknown[]) : [];
  const states: MessageFieldState[] = rawStates.map((entry) => {
    const s = entry && typeof entry === "object" && !Array.isArray(entry) ? (entry as Record<string, unknown>) : {};
    return {
      id: nextId("state"),
      name: s.name == null ? "" : String(s.name),
      value: s.value == null ? "" : String(s.value),
    };
  });
  const extra: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(obj)) {
    if (!TEMPLATE_KNOWN_KEYS.has(k)) extra[k] = v;
  }
  return {
    name: typeof obj.name === "string" ? obj.name : name,
    long_name: typeof obj.long_name === "string" ? obj.long_name : undefined,
    length: obj.length == null ? "" : String(obj.length),
    format: typeof obj.format === "string" ? obj.format : undefined,
    states,
    extra,
  };
}

export function serializeSignalTemplate(tpl: SignalTemplate): string {
  const out: Record<string, unknown> = {};
  if (tpl.long_name) out.long_name = tpl.long_name;
  if (tpl.length !== "") {
    const n = Number(tpl.length);
    out.length = tpl.length.match(/^-?\d+$/) && !Number.isNaN(n) ? n : tpl.length;
  }
  if (tpl.format) out.format = tpl.format;
  for (const [k, v] of Object.entries(tpl.extra)) {
    out[k] = v;
  }
  if (tpl.states.length > 0) {
    out.states = tpl.states.map((s) => {
      const valNum = Number(s.value);
      const value = s.value.match(/^-?\d+$/) && !Number.isNaN(valNum)
        ? valNum
        : s.value.match(/^0x[0-9a-fA-F]+$/)
          ? Number.parseInt(s.value, 16)
          : s.value;
      return { name: s.name, value };
    });
  }
  return YAML.stringify(out).trimEnd();
}

/**
 * Bridge a signal-template body YAML to a synthetic single MessageField for editing
 * with the existing FieldDetailPanel. The template's name is used as the field's name.
 */
export function templateBodyToField(name: string, raw: string): MessageField {
  let doc: unknown;
  try {
    doc = raw.trim().length === 0 ? {} : YAML.parse(raw);
  } catch {
    doc = {};
  }
  const f = doc && typeof doc === "object" && !Array.isArray(doc) ? (doc as Record<string, unknown>) : {};
  const rawStates = Array.isArray(f.states) ? (f.states as unknown[]) : [];
  const states: MessageFieldState[] = rawStates.map((entry) => {
    const s = entry && typeof entry === "object" && !Array.isArray(entry) ? (entry as Record<string, unknown>) : {};
    return {
      id: nextId("state"),
      name: s.name == null ? "" : String(s.name),
      value: s.value == null ? "" : String(s.value),
    };
  });
  const extra: Record<string, unknown> = {};
  for (const [k, v] of Object.entries(f)) {
    if (!FIELD_KNOWN_KEYS.has(k)) extra[k] = v;
  }
  const aliases = Array.isArray(f.aliases)
    ? (f.aliases as unknown[]).map((a) => String(a)).filter((a) => a.length > 0)
    : undefined;
  const endianRaw = f.endian == null ? undefined : String(f.endian).toLowerCase();
  const endian = endianRaw === "little" || endianRaw === "big" ? (endianRaw as "little" | "big") : undefined;
  return {
    id: nextId("field"),
    name,
    short_name: f.short_name == null ? undefined : String(f.short_name),
    long_name: f.long_name == null ? undefined : String(f.long_name),
    tag: f.tag == null ? undefined : String(f.tag),
    aliases: aliases && aliases.length > 0 ? aliases : undefined,
    length: f.length == null ? "" : String(f.length),
    format: f.format == null ? undefined : String(f.format),
    type: f.type == null ? undefined : String(f.type),
    enable: f.enable == null ? undefined : String(f.enable),
    extend: f.extend == null ? undefined : String(f.extend),
    value: f.value == null ? undefined : String(f.value),
    start: f.start == null ? undefined : String(f.start),
    endian,
    summary: typeof f.summary === "boolean" ? f.summary : undefined,
    states,
    extra,
  };
}

/**
 * Inverse of `templateBodyToField`. Returns the YAML body for the template
 * (without `name` since that lives at the top-level YAML key).
 */
export function fieldToTemplateBody(field: MessageField): string {
  const entry: Record<string, unknown> = {};
  if (field.short_name) entry.short_name = field.short_name;
  if (field.long_name) entry.long_name = field.long_name;
  if (field.tag) entry.tag = field.tag;
  if (field.aliases && field.aliases.length > 0) entry.aliases = field.aliases;
  if (field.length !== "") {
    const asNum = Number(field.length);
    entry.length = field.length.match(/^-?\d+$/) && !Number.isNaN(asNum) ? asNum : field.length;
  }
  if (field.format) entry.format = field.format;
  if (field.type) entry.type = field.type;
  if (field.enable) entry.enable = field.enable;
  if (field.extend) entry.extend = field.extend;
  if (field.value) {
    const asNum = Number(field.value);
    entry.value = field.value.match(/^-?\d+$/) && !Number.isNaN(asNum) ? asNum : field.value;
  }
  if (field.start) {
    const asNum = Number(field.start);
    entry.start = field.start.match(/^-?\d+$/) && !Number.isNaN(asNum) ? asNum : field.start;
  }
  if (field.endian) entry.endian = field.endian;
  if (field.summary === true) entry.summary = true;
  for (const [k, v] of Object.entries(field.extra)) {
    entry[k] = v;
  }
  if (field.states.length > 0) {
    entry.states = field.states.map((s) => {
      const valNum = Number(s.value);
      const value = s.value.match(/^-?\d+$/) && !Number.isNaN(valNum)
        ? valNum
        : s.value.match(/^0x[0-9a-fA-F]+$/)
          ? Number.parseInt(s.value, 16)
          : s.value;
      return { name: s.name, value };
    });
  }
  return YAML.stringify(entry).trimEnd();
}

export type ExtendResolution = {
  bits: number | null;
  format?: string;
  type?: string;
};
export type ExtendResolver = (name: string) => ExtendResolution | null;

function fieldLengthBits(field: MessageField, resolveExtend?: ExtendResolver): number | null {
  const raw = field.length.trim();
  if (raw !== "") {
    const asNum = Number(raw);
    if (!Number.isNaN(asNum) && Number.isFinite(asNum)) return asNum;
    return null;
  }
  if (field.extend && resolveExtend) {
    const resolved = resolveExtend(field.extend);
    if (resolved && resolved.bits != null && Number.isFinite(resolved.bits)) return resolved.bits;
  }
  return null;
}

type Layout = {
  rows: LayoutRow[];
  hasVariable: boolean;
  totalBits: number;
};

type LayoutRow = {
  rowIndex: number;
  cells: LayoutCell[];
  laneCount: number;
};

type LayoutCell = {
  field: MessageField;
  fieldIndex: number;
  startBit: number; // within the row
  bits: number;
  variable: boolean;
  lane: number;
  anchored: boolean;
};

const ROW_BITS = 32;

function parseStartBit(start: string | undefined): number | null {
  if (start == null) return null;
  const s = start.trim();
  if (!s || !/^-?\d+$/.test(s)) return null;
  const n = Number(s);
  if (!Number.isFinite(n) || n < 0) return null;
  return n;
}

function computeLayout(fields: MessageField[], resolveExtend?: ExtendResolver): Layout {
  const rows: LayoutRow[] = [];
  // Per-row, per-lane occupancy: rowOccupancy[rowIndex][lane] = boolean[ROW_BITS]
  const rowOccupancy: boolean[][][] = [];
  let cursorBits = 0;
  let hasVariable = false;
  let totalBits = 0;

  function ensureLane(rowIndex: number, lane: number) {
    while (rowOccupancy.length <= rowIndex) rowOccupancy.push([]);
    while (rowOccupancy[rowIndex].length <= lane) rowOccupancy[rowIndex].push(new Array(ROW_BITS).fill(false));
  }
  function isFree(rowIndex: number, lane: number, bit: number, len: number): boolean {
    ensureLane(rowIndex, lane);
    const occ = rowOccupancy[rowIndex][lane];
    for (let b = bit; b < bit + len; b++) if (occ[b]) return false;
    return true;
  }
  function claim(rowIndex: number, lane: number, bit: number, len: number) {
    ensureLane(rowIndex, lane);
    const occ = rowOccupancy[rowIndex][lane];
    for (let b = bit; b < bit + len; b++) occ[b] = true;
  }

  type Span = { rowIndex: number; bitInRow: number; len: number };
  function spansOf(absStart: number, total: number): Span[] {
    const spans: Span[] = [];
    let pos = absStart;
    let rem = total;
    while (rem > 0) {
      const r = Math.floor(pos / ROW_BITS);
      const b = pos % ROW_BITS;
      const slice = Math.min(rem, ROW_BITS - b);
      spans.push({ rowIndex: r, bitInRow: b, len: slice });
      pos += slice;
      rem -= slice;
    }
    return spans;
  }
  function placeSpans(
    spans: Span[],
    field: MessageField,
    fieldIndex: number,
    variable: boolean,
    anchored: boolean,
  ) {
    let lane = 0;
    while (true) {
      let ok = true;
      for (const s of spans) {
        if (!isFree(s.rowIndex, lane, s.bitInRow, s.len)) {
          ok = false;
          break;
        }
      }
      if (ok) break;
      lane++;
    }
    spans.forEach((s) => {
      claim(s.rowIndex, lane, s.bitInRow, s.len);
      const row = ensureRow(rows, s.rowIndex);
      row.cells.push({
        field,
        fieldIndex,
        startBit: s.bitInRow,
        bits: s.len,
        variable,
        lane,
        anchored,
      });
    });
  }

  fields.forEach((field, fieldIndex) => {
    const bits = fieldLengthBits(field, resolveExtend);
    const startNum = parseStartBit(field.start);
    if (bits == null) {
      hasVariable = true;
      // Variable-length: start at the true bit offset (not rounded to a row boundary)
      // and span the remainder of the current row. If we're already row-aligned,
      // take a full row. Subsequent fields resume on the next row so they don't
      // visually overlap the variable cell.
      const rowIndex = Math.floor(cursorBits / ROW_BITS);
      const bitInRow = cursorBits % ROW_BITS;
      const len = ROW_BITS - bitInRow;
      placeSpans(
        [{ rowIndex, bitInRow, len }],
        field,
        fieldIndex,
        true,
        false,
      );
      cursorBits = (rowIndex + 1) * ROW_BITS;
      totalBits = Math.max(totalBits, cursorBits);
      return;
    }
    if (startNum != null) {
      // Anchored: place at explicit absolute start; do NOT advance the flow cursor.
      placeSpans(spansOf(startNum, bits), field, fieldIndex, false, true);
      totalBits = Math.max(totalBits, startNum + bits);
    } else {
      placeSpans(spansOf(cursorBits, bits), field, fieldIndex, false, false);
      cursorBits += bits;
      totalBits = Math.max(totalBits, cursorBits);
    }
  });

  rows.forEach((row, idx) => {
    const occ = rowOccupancy[idx];
    row.laneCount = occ && occ.length > 0 ? occ.length : 1;
  });

  return { rows, hasVariable, totalBits };
}

function preferLong(field: MessageField): string {
  return (
    field.name?.trim() ||
    field.long_name?.trim() ||
    field.short_name?.trim() ||
    field.tag?.trim() ||
    ""
  );
}

function preferShort(field: MessageField): string {
  return (
    field.short_name?.trim() ||
    field.name?.trim() ||
    field.long_name?.trim() ||
    field.tag?.trim() ||
    ""
  );
}

function cellLabelFor(field: MessageField, cellWidthPx: number): string {
  // Narrow cells (≤ ~5 bits / 90px) prefer the short_name when available.
  return cellWidthPx <= 90 ? preferShort(field) : preferLong(field);
}

function ensureRow(rows: LayoutRow[], rowIndex: number): LayoutRow {
  while (rows.length <= rowIndex) {
    rows.push({ rowIndex: rows.length, cells: [], laneCount: 1 });
  }
  return rows[rowIndex];
}

const FIELD_PALETTE = [
  "bg-sky-500/30 border-sky-400/40 text-sky-100",
  "bg-emerald-500/30 border-emerald-400/40 text-emerald-100",
  "bg-amber-500/30 border-amber-400/40 text-amber-100",
  "bg-fuchsia-500/30 border-fuchsia-400/40 text-fuchsia-100",
  "bg-rose-500/30 border-rose-400/40 text-rose-100",
  "bg-indigo-500/30 border-indigo-400/40 text-indigo-100",
  "bg-cyan-500/30 border-cyan-400/40 text-cyan-100",
  "bg-lime-500/30 border-lime-400/40 text-lime-100",
];

function paletteFor(index: number): string {
  return FIELD_PALETTE[index % FIELD_PALETTE.length];
}

type Props = {
  decoding: MessageDecoding;
  onChange: (next: MessageDecoding) => void;
  resolveExtend?: ExtendResolver;
  decodingNames?: string[];
  signals?: SignalEntry[];
  onOpenExtended?: (name: string) => void;
  selectedFieldIndex?: number | null;
  onSelectedFieldIndexChange?: (index: number | null) => void;
  hideDetailPanel?: boolean;
};

export function MessageEditor({
  decoding,
  onChange,
  resolveExtend,
  decodingNames,
  signals,
  onOpenExtended,
  selectedFieldIndex: controlledIndex,
  onSelectedFieldIndexChange,
  hideDetailPanel,
}: Props) {
  const isControlled = controlledIndex !== undefined;
  const [internalIndex, setInternalIndex] = useState<number | null>(
    decoding.fields.length > 0 ? 0 : null,
  );
  const rawIndex = isControlled ? controlledIndex ?? null : internalIndex;
  const selectedFieldIndex =
    rawIndex != null && rawIndex >= 0 && rawIndex < decoding.fields.length ? rawIndex : -1;
  const setSelectedIndex = useCallback(
    (next: number | null) => {
      if (isControlled) {
        onSelectedFieldIndexChange?.(next);
      } else {
        setInternalIndex(next);
      }
    },
    [isControlled, onSelectedFieldIndexChange],
  );

  const layout = useMemo(() => computeLayout(decoding.fields, resolveExtend), [decoding.fields, resolveExtend]);
  const selectedField = selectedFieldIndex >= 0 ? decoding.fields[selectedFieldIndex] : null;

  const updateField = useCallback(
    (id: string, patch: Partial<Omit<MessageField, "id">>) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) => (f.id === id ? { ...f, ...patch } : f)),
      });
    },
    [decoding, onChange],
  );

  const removeField = useCallback(
    (id: string) => {
      onChange({
        ...decoding,
        fields: decoding.fields.filter((f) => f.id !== id),
      });
    },
    [decoding, onChange],
  );

  const moveField = useCallback(
    (id: string, direction: -1 | 1) => {
      const index = decoding.fields.findIndex((f) => f.id === id);
      if (index < 0) return;
      const target = index + direction;
      if (target < 0 || target >= decoding.fields.length) return;
      const next = decoding.fields.slice();
      const [item] = next.splice(index, 1);
      next.splice(target, 0, item);
      onChange({ ...decoding, fields: next });
    },
    [decoding, onChange],
  );

  const addField = useCallback(() => {
    const id = nextId("field");
    const newIndex = decoding.fields.length;
    onChange({
      ...decoding,
      fields: [
        ...decoding.fields,
        {
          id,
          name: "Field",
          tag: "field",
          length: "8",
          format: "decimal",
          states: [],
          extra: {},
        },
      ],
    });
    setSelectedIndex(newIndex);
  }, [decoding, onChange, setSelectedIndex]);

  const updateState = useCallback(
    (fieldId: string, stateId: string, patch: Partial<Omit<MessageFieldState, "id">>) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) =>
          f.id === fieldId
            ? { ...f, states: f.states.map((s) => (s.id === stateId ? { ...s, ...patch } : s)) }
            : f,
        ),
      });
    },
    [decoding, onChange],
  );

  const addState = useCallback(
    (fieldId: string) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) =>
          f.id === fieldId
            ? { ...f, states: [...f.states, { id: nextId("state"), name: "", value: "" }] }
            : f,
        ),
      });
    },
    [decoding, onChange],
  );

  const removeState = useCallback(
    (fieldId: string, stateId: string) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) =>
          f.id === fieldId ? { ...f, states: f.states.filter((s) => s.id !== stateId) } : f,
        ),
      });
    },
    [decoding, onChange],
  );

  return (
    <div className="space-y-2">
      <div className="flex flex-wrap items-center gap-1.5">
        <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Long</span>
        <input
          value={decoding.long_name ?? ""}
          onChange={(event) => onChange({ ...decoding, long_name: event.target.value || undefined })}
          placeholder="Internet Control Message Protocol"
          className="h-6 min-w-[160px] flex-1 border border-border bg-background/70 px-1.5 text-[11px] outline-none transition-colors focus:border-primary/40"
        />
        <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Tag</span>
        <input
          value={decoding.tag ?? ""}
          onChange={(event) => onChange({ ...decoding, tag: event.target.value || undefined })}
          placeholder="icmp"
          className="h-6 w-24 border border-border bg-background/70 px-1.5 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
        />
        <span className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Type</span>
        <select
          value={decoding.type ?? ""}
          onChange={(event) => {
            const next = event.target.value;
            onChange({ ...decoding, type: next === "" ? undefined : next });
          }}
          className="h-6 border border-border bg-background/70 px-1 text-[11px] outline-none transition-colors focus:border-primary/40"
        >
          <option value="">{VARIABLE_TYPE_LABEL}</option>
          <option value="group">group</option>
          <option value="hook">hook</option>
          <option value="derived-message">derived-message</option>
          <option value="lua">lua</option>
        </select>
      </div>

      {decoding.fields.length === 0 && (decoding.length || decoding.format) ? (
        <div className="border border-dashed border-amber-400/40 bg-amber-500/5 px-3 py-2 text-[11px] text-amber-200">
          This decoding has no fields but defines <code className="font-mono">length</code>/<code className="font-mono">format</code>.
          It should probably be a <strong>Signal Template</strong>. Save the protocol to migrate automatically.
        </div>
      ) : null}

      <div className={`grid gap-2 ${hideDetailPanel ? "" : "lg:grid-cols-[minmax(0,1fr)_360px]"}`}>
        <div className="border border-border bg-background/40 p-2">
          <div className="mb-2 flex items-center justify-between gap-2">
            <div className="text-[10px] font-semibold uppercase tracking-[0.18em] text-muted-foreground">
              Packet Layout
            </div>
            <div className="flex items-center gap-2">
              <div className="text-[10px] text-muted-foreground tabular-nums">
                {layout.totalBits} bit{layout.totalBits === 1 ? "" : "s"}
                {layout.hasVariable ? " · variable" : ""}
              </div>
              <Button type="button" size="sm" variant="outline" className="h-7 gap-1.5 px-2 text-[10px]" onClick={addField}>
                <Plus className="h-3.5 w-3.5" />
                Add Signal
              </Button>
            </div>
          </div>
          {layout.rows.length === 0 ? (
            <div className="border border-dashed border-border px-3 py-6 text-center text-[11px] text-muted-foreground">
              No signals yet. Click <strong>Add Signal</strong> to start building the packet.
            </div>
          ) : (
            <>
              <BitDiagram
                layout={layout}
                selectedFieldIndex={selectedFieldIndex}
                onSelect={(idx) => setSelectedIndex(idx)}
                decodingNames={decodingNames}
                onOpenExtended={onOpenExtended}
              />
              <FieldLegend fields={decoding.fields} />
            </>
          )}
        </div>

        {hideDetailPanel ? null : (
          <FieldDetailPanel
            field={selectedField}
            fieldIndex={selectedFieldIndex}
            totalFields={decoding.fields.length}
            paletteClass={selectedFieldIndex >= 0 ? paletteFor(selectedFieldIndex) : ""}
            resolveExtend={resolveExtend}
            decodingNames={decodingNames}
            signals={signals}
            onChange={(patch) => selectedField && updateField(selectedField.id, patch)}
            onRemove={() => selectedField && removeField(selectedField.id)}
            onMove={(dir) => selectedField && moveField(selectedField.id, dir)}
            onAddState={() => selectedField && addState(selectedField.id)}
            onUpdateState={(stateId, patch) => selectedField && updateState(selectedField.id, stateId, patch)}
            onRemoveState={(stateId) => selectedField && removeState(selectedField.id, stateId)}
            onOpenExtended={onOpenExtended}
          />
        )}
      </div>
    </div>
  );
}

type FieldDetailPanelProps = {
  field: MessageField | null;
  fieldIndex: number;
  totalFields: number;
  paletteClass: string;
  resolveExtend?: ExtendResolver;
  decodingNames?: string[];
  signals?: SignalEntry[];
  onChange: (patch: Partial<Omit<MessageField, "id">>) => void;
  onRemove: () => void;
  onMove: (direction: -1 | 1) => void;
  onAddState: () => void;
  onUpdateState: (stateId: string, patch: Partial<Omit<MessageFieldState, "id">>) => void;
  onRemoveState: (stateId: string) => void;
  onOpenExtended?: (name: string) => void;
};

function FieldDetailPanel({
  field,
  fieldIndex,
  totalFields,
  paletteClass,
  resolveExtend,
  decodingNames,
  signals,
  onChange,
  onRemove,
  onMove,
  onAddState,
  onUpdateState,
  onRemoveState,
  onOpenExtended,
}: FieldDetailPanelProps) {
  if (!field) {
    return (
      <div className="flex min-h-[280px] flex-col items-center justify-center border border-dashed border-border bg-card/20 p-4 text-center text-[12px] text-muted-foreground">
        <div className="mb-1.5 text-[11px] font-semibold uppercase tracking-[0.18em]">No signal selected</div>
        <p className="leading-5">Click a cell in the packet layout to edit its signal.</p>
      </div>
    );
  }
  const bits = fieldLengthBits(field, resolveExtend);
  const extendInfo = field.extend && resolveExtend ? resolveExtend(field.extend) : null;
  const defaultFormat = extendInfo?.format ?? "decimal";
  const defaultType = extendInfo?.type ?? "";
  const formatValue = field.format ?? defaultFormat;
  const typeValue = field.type ?? defaultType;
  const formatOptions = Array.from(new Set<string>([defaultFormat, ...FORMATS]));
  const typeOptions = Array.from(new Set<string>([defaultType, ...TYPES]));
  const labelForType = (t: string) => (t === "" ? VARIABLE_TYPE_LABEL : t);
  const effectiveType = typeValue === "" ? "variable" : typeValue;
  const isVariable = effectiveType === "variable";
  const isGroup = effectiveType === "group";
  const isHook = effectiveType === "hook";
  const showLength = isVariable || isHook;
  const showFormat = isVariable || isGroup;
  const showStates = isVariable;
  const showValue = isVariable;
  const showEndian = isVariable;
  const showSummary = isVariable;
  const aliasesText = (field.aliases ?? []).join(", ");
  return (
    <div className="border border-border bg-card/30">
      <div className="flex items-center gap-2 border-b border-border px-2 py-1.5">
        <span className={`h-2.5 w-2.5 shrink-0 border ${paletteClass}`} />
        <div className="min-w-0 flex-1">
          <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
            Signal #{fieldIndex + 1}
          </div>
          <div className="truncate text-[12px] text-foreground">{preferLong(field) || "unnamed"}</div>
        </div>
        <button
          type="button"
          onClick={() => onMove(-1)}
          disabled={fieldIndex <= 0}
          className="flex h-6 w-6 items-center justify-center text-muted-foreground hover:bg-accent/40 disabled:opacity-30"
          title="Move up"
        >
          ▲
        </button>
        <button
          type="button"
          onClick={() => onMove(1)}
          disabled={fieldIndex >= totalFields - 1}
          className="flex h-6 w-6 items-center justify-center text-muted-foreground hover:bg-accent/40 disabled:opacity-30"
          title="Move down"
        >
          ▼
        </button>
        <button
          type="button"
          onClick={onRemove}
          className="flex h-6 w-6 items-center justify-center text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
          title="Remove signal"
        >
          <Trash2 className="h-3.5 w-3.5" />
        </button>
      </div>

      <div className="space-y-2 px-2 py-2">
        <div>
          <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Name</label>
          <input
            value={field.name}
            onChange={(event) => onChange({ name: event.target.value })}
            placeholder="Field"
            className="mt-1 h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40"
          />
        </div>
        <div className="grid grid-cols-2 gap-2">
          <div>
            <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Tag</label>
            <input
              value={field.tag ?? ""}
              onChange={(event) => onChange({ tag: event.target.value || undefined })}
              placeholder="tag"
              className="mt-1 h-8 w-full border border-border bg-background/70 px-2 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
            />
          </div>
          <div>
            <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Type</label>
            <select
              value={typeValue}
              onChange={(event) => {
                const next = event.target.value;
                onChange({ type: next === defaultType || next === "" ? undefined : next });
              }}
              className="mt-1 h-8 w-full border border-border bg-background/70 px-1 text-[11px] outline-none transition-colors focus:border-primary/40"
            >
              {typeOptions.map((t) => (
                <option key={t || "_variable"} value={t}>
                  {labelForType(t)}
                  {t === defaultType ? (extendInfo?.type ? ` (from ${field.extend})` : " (default)") : ""}
                </option>
              ))}
            </select>
          </div>
          {showLength ? (
            <div>
              <div className="flex items-center gap-1">
                <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Length</label>
                <InfoBadge
                  label={
                    field.extend && !field.length.trim() && bits != null
                      ? `${bits} bit${bits === 1 ? "" : "s"} resolved from ${field.extend}`
                      : "Size in bits. Constant or expression (e.g. ^.data_length * 8)."
                  }
                />
              </div>
              <InlineExpressionEditor
                value={field.length}
                signals={signals}
                onChange={(next) => onChange({ length: next })}
                placeholder={field.extend ? `from ${field.extend}` : "8 or ^.data_length * 8"}
                warn={bits == null && !!field.length}
                warnTitle="Variable / expression length"
                className="mt-1"
              />
            </div>
          ) : null}
          {showFormat ? (
            <div>
              <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Format</label>
              <select
                value={formatValue}
                onChange={(event) => {
                  const next = event.target.value;
                  onChange({ format: next === defaultFormat ? undefined : next });
                }}
                className="mt-1 h-8 w-full border border-border bg-background/70 px-1 text-[11px] outline-none transition-colors focus:border-primary/40"
              >
                {formatOptions.map((fmt) => (
                  <option key={fmt} value={fmt}>
                    {fmt}
                    {fmt === defaultFormat ? (extendInfo?.format ? ` (from ${field.extend})` : " (default)") : ""}
                  </option>
                ))}
              </select>
            </div>
          ) : null}
          {showEndian ? (
            <div>
              <div className="flex items-center gap-1">
                <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Endian</label>
                <InfoBadge label="Byte order. Defaults to big-endian when omitted." />
              </div>
              <select
                value={field.endian ?? ""}
                onChange={(event) => {
                  const next = event.target.value;
                  onChange({ endian: next === "" ? undefined : (next as "big" | "little") });
                }}
                className="mt-1 h-8 w-full border border-border bg-background/70 px-1 text-[11px] outline-none transition-colors focus:border-primary/40"
              >
                <option value="">big (default)</option>
                <option value="little">little</option>
                <option value="big">big</option>
              </select>
            </div>
          ) : null}
        </div>
        <div className="grid grid-cols-2 gap-2">
          <div>
            <div className="flex items-center gap-1">
              <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Short name</label>
              <InfoBadge label="Optional short display label." />
            </div>
            <input
              value={field.short_name ?? ""}
              onChange={(event) => onChange({ short_name: event.target.value || undefined })}
              placeholder="src"
              className="mt-1 h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40"
            />
          </div>
          <div>
            <div className="flex items-center gap-1">
              <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Long name</label>
              <InfoBadge label="Optional human-readable description." />
            </div>
            <input
              value={field.long_name ?? ""}
              onChange={(event) => onChange({ long_name: event.target.value || undefined })}
              placeholder="Source Address"
              className="mt-1 h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40"
            />
          </div>
        </div>
        <div>
          <div className="flex items-center gap-1">
            <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Aliases</label>
            <InfoBadge label="Optional. Comma-separated alternative absolute tag paths (e.g. ip.proto, eth.payload)." />
          </div>
          <input
            value={aliasesText}
            onChange={(event) => {
              const list = event.target.value
                .split(",")
                .map((a) => a.trim())
                .filter((a) => a.length > 0);
              onChange({ aliases: list.length > 0 ? list : undefined });
            }}
            placeholder="ip.proto, eth.payload"
            className="mt-1 h-8 w-full border border-border bg-background/70 px-2 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
          />
        </div>
        <div>
          <div className="flex items-center gap-1">
            <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Extend</label>
            <InfoBadge label="Optional. Inherits fields and bit length from another decoding when no Bits is set." />
          </div>
          <div className="mt-1 flex items-stretch gap-1">
            <input
              list={decodingNames && decodingNames.length > 0 ? `extend-options-${field.id}` : undefined}
              value={field.extend ?? ""}
              onChange={(event) => onChange({ extend: event.target.value || undefined })}
              placeholder="DecodingName"
              className="h-8 w-full flex-1 border border-border bg-background/70 px-2 font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
            />
            {field.extend && onOpenExtended && decodingNames?.includes(field.extend) ? (
              <button
                type="button"
                onClick={() => onOpenExtended(field.extend!)}
                title={`Open decoding "${field.extend}"`}
                className="flex h-8 shrink-0 items-center gap-1 border border-border bg-background/70 px-2 text-[11px] text-foreground transition-colors hover:border-primary/40 hover:bg-accent/40"
              >
                <ExternalLink className="h-3 w-3" />
                Open
              </button>
            ) : null}
          </div>
          {decodingNames && decodingNames.length > 0 ? (
            <datalist id={`extend-options-${field.id}`}>
              {decodingNames.map((name) => (
                <option key={name} value={name} />
              ))}
            </datalist>
          ) : null}
        </div>
        <div>
          <div className="flex items-center gap-1">
            <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Enable expression</label>
            <InfoBadge label="Optional. Field is only decoded when this expression is true." />
          </div>
          <InlineExpressionEditor
            value={field.enable ?? ""}
            signals={signals}
            onChange={(next) => onChange({ enable: next || undefined })}
            placeholder="^.type == 3"
            className="mt-1"
          />
        </div>
        <div>
          <div className="flex items-center gap-1">
            <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Start (bit offset)</label>
            <InfoBadge label="Optional. Explicit bit offset — creates an overlay field that does not advance the buffer." />
          </div>
          <InlineExpressionEditor
            value={field.start ?? ""}
            signals={signals}
            onChange={(next) => onChange({ start: next || undefined })}
            placeholder="32"
            className="mt-1"
          />
        </div>
        {showValue ? (
          <div>
            <div className="flex items-center gap-1">
              <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">Value</label>
              <InfoBadge label="Optional. Computed value expression — overrides the parsed buffer value." />
            </div>
            <InlineExpressionEditor
              value={field.value ?? ""}
              signals={signals}
              onChange={(next) => onChange({ value: next || undefined })}
              placeholder="^.raw * 4"
              className="mt-1"
            />
          </div>
        ) : null}
        {showSummary ? (
          <label className="flex items-center gap-2 text-[11px] text-foreground/80">
            <input
              type="checkbox"
              checked={field.summary === true}
              onChange={(event) => onChange({ summary: event.target.checked ? true : undefined })}
              className="h-3.5 w-3.5"
            />
            <span>Include in summary output</span>
            <InfoBadge label="When checked, this field appears in the protocol's summary line." />
          </label>
        ) : null}
        {showStates ? (
          <div>
            <div className="mb-1 flex items-center justify-between">
              <label className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                Enumerated values ({field.states.length})
              </label>
              <Button type="button" size="sm" variant="outline" className="h-6 gap-1 px-2 text-[10px]" onClick={onAddState}>
                <Plus className="h-3 w-3" />
                Add value
              </Button>
            </div>
            {field.states.length === 0 ? (
              <div className="border border-dashed border-border px-3 py-2 text-center text-[10px] text-muted-foreground">
                No enumerated values.
              </div>
            ) : (
              <div className="max-h-64 space-y-1 overflow-y-auto pr-1">
                {field.states.map((state) => (
                  <div key={state.id} className="grid grid-cols-[80px_minmax(0,1fr)_24px] items-center gap-1.5">
                    <input
                      value={state.value}
                      onChange={(event) => onUpdateState(state.id, { value: event.target.value })}
                      placeholder="0"
                      className="h-7 w-full border border-border bg-background/70 px-2 text-right font-mono text-[11px] outline-none transition-colors focus:border-primary/40"
                    />
                    <input
                      value={state.name}
                      onChange={(event) => onUpdateState(state.id, { name: event.target.value })}
                      placeholder="Echo reply"
                      className="h-7 w-full border border-border bg-background/70 px-2 text-[11px] outline-none transition-colors focus:border-primary/40"
                    />
                    <button
                      type="button"
                      onClick={() => onRemoveState(state.id)}
                      className="flex h-7 w-6 items-center justify-center text-muted-foreground hover:bg-destructive/15 hover:text-destructive"
                    >
                      <Trash2 className="h-3 w-3" />
                    </button>
                  </div>
                ))}
              </div>
            )}
          </div>
        ) : null}
      </div>
    </div>
  );
}

type SharedFieldDetailPanelProps = {
  decoding: MessageDecoding;
  onChange: (next: MessageDecoding) => void;
  fieldIndex: number | null;
  resolveExtend?: ExtendResolver;
  decodingNames?: string[];
  signals?: SignalEntry[];
  onOpenExtended?: (name: string) => void;
  onClearSelection?: () => void;
};

export function SharedFieldDetailPanel({
  decoding,
  onChange,
  fieldIndex,
  resolveExtend,
  decodingNames,
  signals,
  onOpenExtended,
  onClearSelection,
}: SharedFieldDetailPanelProps) {
  const validIndex =
    fieldIndex != null && fieldIndex >= 0 && fieldIndex < decoding.fields.length ? fieldIndex : -1;
  const selectedField = validIndex >= 0 ? decoding.fields[validIndex] : null;

  const updateField = useCallback(
    (id: string, patch: Partial<Omit<MessageField, "id">>) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) => (f.id === id ? { ...f, ...patch } : f)),
      });
    },
    [decoding, onChange],
  );
  const removeField = useCallback(
    (id: string) => {
      onChange({
        ...decoding,
        fields: decoding.fields.filter((f) => f.id !== id),
      });
      onClearSelection?.();
    },
    [decoding, onChange, onClearSelection],
  );
  const moveField = useCallback(
    (id: string, direction: -1 | 1) => {
      const index = decoding.fields.findIndex((f) => f.id === id);
      if (index < 0) return;
      const target = index + direction;
      if (target < 0 || target >= decoding.fields.length) return;
      const next = decoding.fields.slice();
      const [item] = next.splice(index, 1);
      next.splice(target, 0, item);
      onChange({ ...decoding, fields: next });
    },
    [decoding, onChange],
  );
  const updateState = useCallback(
    (fieldId: string, stateId: string, patch: Partial<Omit<MessageFieldState, "id">>) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) =>
          f.id === fieldId
            ? { ...f, states: f.states.map((s) => (s.id === stateId ? { ...s, ...patch } : s)) }
            : f,
        ),
      });
    },
    [decoding, onChange],
  );
  const addState = useCallback(
    (fieldId: string) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) =>
          f.id === fieldId
            ? { ...f, states: [...f.states, { id: nextId("state"), name: "", value: "" }] }
            : f,
        ),
      });
    },
    [decoding, onChange],
  );
  const removeState = useCallback(
    (fieldId: string, stateId: string) => {
      onChange({
        ...decoding,
        fields: decoding.fields.map((f) =>
          f.id === fieldId ? { ...f, states: f.states.filter((s) => s.id !== stateId) } : f,
        ),
      });
    },
    [decoding, onChange],
  );

  return (
    <FieldDetailPanel
      field={selectedField}
      fieldIndex={validIndex}
      totalFields={decoding.fields.length}
      paletteClass={validIndex >= 0 ? paletteFor(validIndex) : ""}
      resolveExtend={resolveExtend}
      decodingNames={decodingNames}
      signals={signals}
      onChange={(patch) => selectedField && updateField(selectedField.id, patch)}
      onRemove={() => selectedField && removeField(selectedField.id)}
      onMove={(dir) => selectedField && moveField(selectedField.id, dir)}
      onAddState={() => selectedField && addState(selectedField.id)}
      onUpdateState={(stateId, patch) => selectedField && updateState(selectedField.id, stateId, patch)}
      onRemoveState={(stateId) => selectedField && removeState(selectedField.id, stateId)}
      onOpenExtended={onOpenExtended}
    />
  );
}


function BitDiagram({
  layout,
  selectedFieldIndex,
  onSelect,
  decodingNames,
  onOpenExtended,
}: {
  layout: Layout;
  selectedFieldIndex: number;
  onSelect: (index: number) => void;
  decodingNames?: string[];
  onOpenExtended?: (name: string) => void;
}) {
  const [hover, setHover] = useState<{
    fieldId: string;
    rowIndex: number;
    cellIndex: number;
    anchor: { left: number; top: number; right: number; bottom: number; width: number; height: number };
  } | null>(null);
  const closeTimerRef = useRef<number | null>(null);
  const cancelClose = useCallback(() => {
    if (closeTimerRef.current != null) {
      window.clearTimeout(closeTimerRef.current);
      closeTimerRef.current = null;
    }
  }, []);
  const scheduleClose = useCallback(() => {
    cancelClose();
    closeTimerRef.current = window.setTimeout(() => setHover(null), 120);
  }, [cancelClose]);
  const gutterWidth = 44;
  const rowWidth = ROW_BITS * 18;
  const bytesPerRow = ROW_BITS / 8;

  const fieldStats = useMemo(() => {
    const map = new Map<string, { totalBits: number; startBit: number; variable: boolean; cellCount: number }>();
    layout.rows.forEach((row) => {
      row.cells.forEach((cell) => {
        const absStart = row.rowIndex * ROW_BITS + cell.startBit;
        const existing = map.get(cell.field.id);
        if (existing) {
          existing.totalBits += cell.bits;
          existing.startBit = Math.min(existing.startBit, absStart);
          existing.variable = existing.variable || cell.variable;
          existing.cellCount += 1;
        } else {
          map.set(cell.field.id, {
            totalBits: cell.bits,
            startBit: absStart,
            variable: cell.variable,
            cellCount: 1,
          });
        }
      });
    });
    return map;
  }, [layout]);

  const hoveredCell = useMemo(() => {
    if (!hover) return null;
    const row = layout.rows[hover.rowIndex];
    if (!row) return null;
    return row.cells[hover.cellIndex] ?? null;
  }, [hover, layout]);

  return (
    <div className="relative">
      <div className="space-y-1 overflow-x-auto">
        <div className="flex font-mono text-[8px] text-muted-foreground" style={{ minWidth: `${gutterWidth + rowWidth}px` }}>
          <div className="flex h-3.5 shrink-0 items-center justify-end pr-2 text-[8px] uppercase tracking-wider" style={{ width: `${gutterWidth}px` }}>
            byte
          </div>
          <div className="flex" style={{ width: `${rowWidth}px` }}>
            {Array.from({ length: bytesPerRow }, (_, byteIdx) => (
              <div
                key={byteIdx}
                className="flex border-l border-border/40 first:border-l-0"
                style={{ width: `${8 * 18}px` }}
              >
                {Array.from({ length: 8 }, (_, bitIdx) => {
                  const bit = byteIdx * 8 + bitIdx;
                  return (
                    <div key={bit} className="flex h-3.5 w-[18px] items-center justify-center">
                      {bitIdx === 0 ? <span className="text-foreground/70">{bit}</span> : bitIdx % 4 === 0 ? bit : ""}
                    </div>
                  );
                })}
              </div>
            ))}
          </div>
        </div>
        {layout.rows.map((row) => (
          <BitRow
            key={row.rowIndex}
            row={row}
            selectedFieldIndex={selectedFieldIndex}
            hoveredFieldId={hover?.fieldId ?? null}
            fieldStats={fieldStats}
            onHover={(cellIndex, fieldId, rect) => {
              if (cellIndex == null || fieldId == null || !rect) {
                scheduleClose();
                return;
              }
              cancelClose();
              const anchor = {
                left: rect.left,
                top: rect.top,
                right: rect.right,
                bottom: rect.bottom,
                width: rect.width,
                height: rect.height,
              };
              setHover((prev) => {
                // Keep position stable when moving across cells of the same field.
                if (prev && prev.fieldId === fieldId) {
                  return { ...prev, rowIndex: row.rowIndex, cellIndex };
                }
                return {
                  fieldId,
                  rowIndex: row.rowIndex,
                  cellIndex,
                  anchor,
                };
              });
            }}
            onSelect={onSelect}
            gutterWidth={gutterWidth}
            rowWidth={rowWidth}
          />
        ))}
      </div>
      {hover && hoveredCell ? (
        <FieldHoverCard
          field={hoveredCell.field}
          fieldIndex={hoveredCell.fieldIndex}
          stats={fieldStats.get(hoveredCell.field.id) ?? { totalBits: hoveredCell.bits, startBit: 0, variable: hoveredCell.variable, cellCount: 1 }}
          anchor={hover.anchor}
          canOpenExtended={Boolean(hoveredCell.field.extend && decodingNames?.includes(hoveredCell.field.extend))}
          onOpenExtended={onOpenExtended}
          onCardEnter={cancelClose}
          onCardLeave={scheduleClose}
        />
      ) : null}
    </div>
  );
}

function BitRow({
  row,
  selectedFieldIndex,
  hoveredFieldId,
  fieldStats,
  onHover,
  onSelect,
  gutterWidth,
  rowWidth,
}: {
  row: LayoutRow;
  selectedFieldIndex: number;
  hoveredFieldId: string | null;
  fieldStats: Map<string, { totalBits: number; startBit: number; variable: boolean; cellCount: number }>;
  onHover: (cellIndex: number | null, fieldId: string | null, rect: DOMRect | null) => void;
  onSelect: (index: number) => void;
  gutterWidth: number;
  rowWidth: number;
}) {
  const startByte = (row.rowIndex * ROW_BITS) / 8;
  const lanes: LayoutCell[][] = Array.from({ length: row.laneCount }, () => []);
  row.cells.forEach((cell) => {
    const laneIdx = Math.min(cell.lane, row.laneCount - 1);
    lanes[laneIdx].push(cell);
  });
  lanes.forEach((laneCells) => laneCells.sort((a, b) => a.startBit - b.startBit));
  return (
    <div className="flex font-mono text-[10px]" style={{ minWidth: `${gutterWidth + rowWidth}px` }}>
      <div
        className="flex shrink-0 flex-col items-end justify-start pr-2 pt-1 text-[10px] text-muted-foreground"
        style={{ width: `${gutterWidth}px` }}
        title={`Byte offset ${startByte}`}
      >
        {startByte}
      </div>
      <div className="flex flex-col gap-px" style={{ width: `${rowWidth}px` }}>
        {lanes.map((laneCells, laneIdx) => {
          let cursor = 0;
          const items: React.ReactNode[] = [];
          laneCells.forEach((cell) => {
            if (cell.startBit > cursor) {
              items.push(
                <div
                  key={`gap-${cursor}`}
                  className="h-7 shrink-0"
                  style={{ width: `${(cell.startBit - cursor) * 18}px` }}
                />,
              );
            }
            const cellIndex = row.cells.indexOf(cell);
            const selected = cell.fieldIndex === selectedFieldIndex;
            const hovered = cell.field.id === hoveredFieldId;
            const stats = fieldStats.get(cell.field.id);
            const absStart = row.rowIndex * ROW_BITS + cell.startBit;
            const isFirstCellOfField = stats ? absStart === stats.startBit : true;
            items.push(
              <button
                type="button"
                key={`${cell.field.id}-${laneIdx}-${cell.startBit}`}
                onClick={() => onSelect(cell.fieldIndex)}
                onMouseEnter={(event) => onHover(cellIndex, cell.field.id, event.currentTarget.getBoundingClientRect())}
                onMouseLeave={() => onHover(null, null, null)}
                onFocus={(event) => onHover(cellIndex, cell.field.id, event.currentTarget.getBoundingClientRect())}
                onBlur={() => onHover(null, null, null)}
                className={`relative flex h-7 shrink-0 items-center justify-center overflow-hidden border px-1 text-center transition-all ${paletteFor(cell.fieldIndex)} ${cell.variable ? "border-dashed" : ""} ${cell.anchored ? "ring-1 ring-inset ring-white/20" : ""} ${selected ? "ring-2 ring-primary/70 ring-offset-0 brightness-125" : ""} ${hovered && !selected ? "brightness-125 ring-1 ring-primary/40" : ""}`}
                style={{ width: `${cell.bits * 18}px` }}
                title={
                  cell.anchored
                    ? `${preferLong(cell.field) || "(unnamed)"} (anchored @ start ${cell.field.start})`
                    : preferLong(cell.field) || undefined
                }
              >
                <span className="truncate">
                  {cellLabelFor(cell.field, cell.bits * 18) || "—"}
                </span>
                {isFirstCellOfField ? (
                  <FieldBadges
                    field={cell.field}
                    variable={cell.variable}
                    anchored={cell.anchored}
                    cellWidthPx={cell.bits * 18}
                  />
                ) : null}
              </button>,
            );
            cursor = cell.startBit + cell.bits;
          });
          if (cursor < ROW_BITS) {
            items.push(
              <div
                key={`gap-end-${cursor}`}
                className="h-7 shrink-0"
                style={{ width: `${(ROW_BITS - cursor) * 18}px` }}
              />,
            );
          }
          return (
            <div key={laneIdx} className="flex">
              {items}
            </div>
          );
        })}
      </div>
    </div>
  );
}

type FieldFlag = {
  key: string;
  icon: React.ComponentType<{ className?: string }>;
  label: string;
  className: string;
};

function getFieldFlags(field: MessageField, variable: boolean, anchored: boolean): FieldFlag[] {
  const flags: FieldFlag[] = [];
  if (variable) {
    flags.push({
      key: "variable",
      icon: Waves,
      label: `Variable length${field.length ? ` (${field.length})` : ""}`,
      className: "text-amber-200",
    });
  }
  if (anchored) {
    flags.push({
      key: "anchored",
      icon: Anchor,
      label: `Anchored at bit ${field.start}`,
      className: "text-cyan-200",
    });
  }
  if (field.enable) {
    flags.push({
      key: "enable",
      icon: GitBranch,
      label: `Conditional: ${field.enable}`,
      className: "text-fuchsia-200",
    });
  }
  if (field.type === "hook") {
    flags.push({ key: "hook", icon: Webhook, label: "Hook (protocol extension point)", className: "text-emerald-200" });
  } else if (field.type === "group") {
    flags.push({ key: "group", icon: Layers, label: "Group", className: "text-sky-200" });
  } else if (field.type === "derived-message") {
    flags.push({ key: "derived", icon: Layers, label: "Derived message", className: "text-indigo-200" });
  } else if (field.type === "lua") {
    flags.push({ key: "lua", icon: Layers, label: "Lua", className: "text-purple-200" });
  }
  if (field.extend) {
    flags.push({
      key: "extend",
      icon: Link2,
      label: `Extends ${field.extend}`,
      className: "text-blue-200",
    });
  }
  if (field.states.length > 0) {
    flags.push({
      key: "states",
      icon: List,
      label: `${field.states.length} enumerated state${field.states.length === 1 ? "" : "s"}`,
      className: "text-lime-200",
    });
  }
  if (field.endian) {
    flags.push({
      key: "endian",
      icon: ArrowLeftRight,
      label: `Endian: ${field.endian}`,
      className: "text-orange-200",
    });
  }
  return flags;
}

function FieldBadges({
  field,
  variable,
  anchored,
  cellWidthPx,
}: {
  field: MessageField;
  variable: boolean;
  anchored: boolean;
  cellWidthPx: number;
}) {
  const flags = getFieldFlags(field, variable, anchored);
  if (flags.length === 0) return null;
  // Width budget: leave room for the field name. Each badge is ~14px wide.
  // - <= 28px: tiny — show a single colored dot (no icon)
  // - <= 54px: 1 badge + overflow chip if needed
  // - <= 90px: up to 2 badges + overflow chip
  // -  > 90px: show all badges
  const tiny = cellWidthPx <= 28;
  const maxBadges = tiny ? 0 : cellWidthPx <= 54 ? 1 : cellWidthPx <= 90 ? 2 : flags.length;
  if (tiny) {
    const summary = flags.map((f) => f.label).join(" \u00b7 ");
    return (
      <span
        className={`pointer-events-none absolute right-0.5 top-0.5 h-1.5 w-1.5 rounded-full bg-white/80 ${flags[0].className}`}
        title={summary}
        style={{ backgroundColor: "currentColor" }}
      />
    );
  }
  const visible = flags.slice(0, maxBadges);
  const overflow = flags.slice(maxBadges);
  return (
    <span className="pointer-events-none absolute right-0.5 top-0.5 flex items-center gap-0.5">
      {visible.map((f) => {
        const Icon = f.icon;
        return (
          <span
            key={f.key}
            title={f.label}
            className={`inline-flex h-3 w-3 items-center justify-center rounded-sm bg-black/30 ${f.className}`}
          >
            <Icon className="h-2.5 w-2.5" />
          </span>
        );
      })}
      {overflow.length > 0 ? (
        <span
          title={overflow.map((f) => f.label).join(" \u00b7 ")}
          className="inline-flex h-3 items-center justify-center rounded-sm bg-black/40 px-0.5 text-[8px] font-semibold text-foreground/80"
        >
          +{overflow.length}
        </span>
      ) : null}
    </span>
  );
}

function FieldLegend({ fields }: { fields: MessageField[] }) {
  // Only surface badges that actually appear in this decoding to keep the legend focused.
  const present = useMemo(() => {
    const set = new Set<string>();
    for (const f of fields) {
      const variable = (() => {
        const raw = f.length.trim();
        if (raw === "") return Boolean(f.extend) ? false : true;
        const n = Number(raw);
        return Number.isNaN(n) || !Number.isFinite(n);
      })();
      const anchored = f.start != null && f.start.trim() !== "";
      for (const flag of getFieldFlags(f, variable, anchored)) set.add(flag.key);
    }
    return set;
  }, [fields]);
  // Static legend entries — order matters for readability.
  const entries: { key: string; icon: React.ComponentType<{ className?: string }>; label: string; className: string }[] = [
    { key: "variable", icon: Waves, label: "Variable length", className: "text-amber-200" },
    { key: "anchored", icon: Anchor, label: "Anchored (start)", className: "text-cyan-200" },
    { key: "enable", icon: GitBranch, label: "Conditional (enable)", className: "text-fuchsia-200" },
    { key: "hook", icon: Webhook, label: "Hook", className: "text-emerald-200" },
    { key: "group", icon: Layers, label: "Group", className: "text-sky-200" },
    { key: "extend", icon: Link2, label: "Extends template", className: "text-blue-200" },
    { key: "states", icon: List, label: "Enumerated states", className: "text-lime-200" },
    { key: "endian", icon: ArrowLeftRight, label: "Custom endian", className: "text-orange-200" },
  ];
  const visible = entries.filter((e) => present.has(e.key));
  if (visible.length === 0) return null;
  return (
    <div className="mt-2 flex flex-wrap items-center gap-x-3 gap-y-1 border-t border-border/40 pt-1.5 text-[10px] text-muted-foreground">
      <span className="text-[9px] font-semibold uppercase tracking-[0.18em]">Legend</span>
      {visible.map((e) => {
        const Icon = e.icon;
        return (
          <span key={e.key} className="inline-flex items-center gap-1">
            <span className={`inline-flex h-3 w-3 items-center justify-center rounded-sm bg-black/30 ${e.className}`}>
              <Icon className="h-2.5 w-2.5" />
            </span>
            <span>{e.label}</span>
          </span>
        );
      })}
      <span className="inline-flex items-center gap-1">
        <span className="inline-block h-3 w-4 border border-dashed border-foreground/50" />
        <span>Variable-width cell</span>
      </span>
    </div>
  );
}

function FieldHoverCard({
  field,
  fieldIndex,
  stats,
  anchor,
  canOpenExtended,
  onOpenExtended,
  onCardEnter,
  onCardLeave,
}: {
  field: MessageField;
  fieldIndex: number;
  stats: { totalBits: number; startBit: number; variable: boolean; cellCount: number };
  anchor: { left: number; top: number; right: number; bottom: number; width: number; height: number };
  canOpenExtended: boolean;
  onOpenExtended?: (name: string) => void;
  onCardEnter: () => void;
  onCardLeave: () => void;
}) {
  const cardWidth = 280;
  const cardHeight = 220;
  const margin = 6;
  const vw = typeof window === "undefined" ? 1200 : window.innerWidth;
  const vh = typeof window === "undefined" ? 800 : window.innerHeight;
  // Prefer below the cell; flip above if no room.
  const gap = 4;
  const placeBelow = anchor.bottom + cardHeight + margin <= vh || anchor.top - cardHeight - margin < 0;
  const top = placeBelow
    ? Math.min(anchor.bottom + gap, vh - cardHeight - margin)
    : Math.max(anchor.top - cardHeight - gap, margin);
  const left = Math.max(margin, Math.min(anchor.left, vw - cardWidth - margin));
  const accent = paletteFor(fieldIndex);
  const startByte = Math.floor(stats.startBit / 8);
  const startBitInByte = stats.startBit % 8;
  const endBit = stats.startBit + stats.totalBits - 1;
  const endByte = Math.floor(endBit / 8);
  const lengthBytes = stats.totalBits / 8;
  const rawLengthExpr = field.length.trim();
  const lengthIsExpression =
    rawLengthExpr !== "" && (Number.isNaN(Number(rawLengthExpr)) || !Number.isFinite(Number(rawLengthExpr)));
  const rows: { label: string; value: React.ReactNode }[] = [];
  rows.push({
    label: "Length",
    value: lengthIsExpression ? (
      <span className="font-mono text-foreground">{rawLengthExpr}</span>
    ) : (
      <span>
        <span className="text-foreground">{stats.totalBits}</span>
        <span className="text-muted-foreground"> bit{stats.totalBits === 1 ? "" : "s"}</span>
        {Number.isFinite(lengthBytes) && stats.totalBits % 8 === 0 ? (
          <span className="text-muted-foreground"> · {lengthBytes} byte{lengthBytes === 1 ? "" : "s"}</span>
        ) : null}
      </span>
    ),
  });
  rows.push({
    label: "Bit range",
    value: (
      <span className="text-foreground">
        {stats.startBit}
        <span className="text-muted-foreground"> – </span>
        {endBit}
      </span>
    ),
  });
  rows.push({
    label: "Byte range",
    value: (
      <span className="text-foreground">
        {startByte}
        {startBitInByte ? <span className="text-muted-foreground">.{startBitInByte}</span> : null}
        <span className="text-muted-foreground"> – </span>
        {endByte}
      </span>
    ),
  });
  if (field.type) rows.push({ label: "Type", value: <span className="text-foreground">{field.type}</span> });
  if (field.format) rows.push({ label: "Format", value: <span className="font-mono text-foreground">{field.format}</span> });
  if (field.endian) rows.push({ label: "Endian", value: <span className="text-foreground">{field.endian}</span> });
  if (field.extend) rows.push({ label: "Extends", value: <span className="font-mono text-foreground">{field.extend}</span> });
  if (field.value) rows.push({ label: "Value", value: <span className="font-mono text-foreground">{field.value}</span> });
  if (field.start) rows.push({ label: "Start", value: <span className="font-mono text-foreground">{field.start}</span> });
  if (field.enable) rows.push({ label: "Enable", value: <span className="font-mono text-foreground">{field.enable}</span> });
  if (field.short_name) rows.push({ label: "Short name", value: <span className="text-foreground">{field.short_name}</span> });
  if (field.tag) rows.push({ label: "Tag", value: <span className="font-mono text-foreground">{field.tag}</span> });
  if (field.states.length > 0) {
    rows.push({
      label: "States",
      value: <span className="text-foreground">{field.states.length}</span>,
    });
  }

  if (typeof document === "undefined") return null;
  return createPortal(
    <div
      role="tooltip"
      onMouseEnter={onCardEnter}
      onMouseLeave={onCardLeave}
      className="fixed z-[100] w-[280px] border border-border bg-popover/95 text-[11px] text-foreground shadow-xl backdrop-blur"
      style={{ left, top }}
    >
      <div className={`flex items-center gap-2 border-b border-border/60 px-2 py-1.5 ${accent}`}>
        <span className="truncate font-mono text-[12px] font-semibold text-foreground">
          {preferLong(field) || "(unnamed)"}
        </span>
        {stats.variable ? (
          <span className="ml-auto shrink-0 border border-border/60 bg-background/40 px-1 py-px font-mono text-[9px] uppercase tracking-wider">
            variable
          </span>
        ) : null}
      </div>
      {(() => {
        const flags = getFieldFlags(field, stats.variable, Boolean(field.start && field.start.trim()));
        if (flags.length === 0) return null;
        return (
          <div className="flex flex-wrap items-center gap-x-2 gap-y-1 border-b border-border/40 px-2 py-1">
            {flags.map((f) => {
              const Icon = f.icon;
              return (
                <span
                  key={f.key}
                  className="inline-flex items-center gap-1 text-[10px] text-muted-foreground"
                  title={f.label}
                >
                  <span className={`inline-flex h-3.5 w-3.5 items-center justify-center rounded-sm bg-black/30 ${f.className}`}>
                    <Icon className="h-2.5 w-2.5" />
                  </span>
                  <span className="truncate">{f.label}</span>
                </span>
              );
            })}
          </div>
        );
      })()}
      {(() => {
        const primary = preferLong(field);
        const sub = field.long_name && field.long_name !== primary ? field.long_name : null;
        if (!sub) return null;
        return (
          <div className="border-b border-border/40 px-2 py-1 text-[10px] text-muted-foreground">
            {sub}
          </div>
        );
      })()}
      <dl className="grid grid-cols-[80px_minmax(0,1fr)] gap-x-2 gap-y-1 px-2 py-1.5">
        {rows.map((r) => (
          <Fragment key={r.label}>
            <dt className="text-[10px] uppercase tracking-wider text-muted-foreground">{r.label}</dt>
            <dd className="truncate text-[11px]">{r.value}</dd>
          </Fragment>
        ))}
      </dl>
      {stats.cellCount > 1 ? (
        <div className="border-t border-border/40 px-2 py-1 text-[10px] text-muted-foreground">
          Spans {stats.cellCount} row{stats.cellCount === 1 ? "" : "s"}
        </div>
      ) : null}
      {canOpenExtended && field.extend && onOpenExtended ? (
        <div className="flex items-center justify-between gap-2 border-t border-border/60 bg-background/40 px-2 py-1.5">
          <span className="truncate text-[10px] text-muted-foreground">
            Extends <span className="font-mono text-foreground">{field.extend}</span>
          </span>
          <button
            type="button"
            onClick={() => onOpenExtended(field.extend!)}
            className="flex shrink-0 items-center gap-1 border border-border bg-background/70 px-2 py-0.5 text-[10px] font-medium text-foreground transition-colors hover:border-primary/40 hover:bg-accent/40"
          >
            <ExternalLink className="h-3 w-3" />
            Open
          </button>
        </div>
      ) : null}
    </div>,
    document.body,
  );
}

function InfoBadge({ label }: { label: string }) {
  const [open, setOpen] = useState(false);
  return (
    <span className="relative inline-flex">
      <button
        type="button"
        title={label}
        aria-label={label}
        onClick={(event) => {
          event.preventDefault();
          setOpen((v) => !v);
        }}
        onBlur={() => setOpen(false)}
        className="flex h-3.5 w-3.5 items-center justify-center text-muted-foreground/70 hover:text-foreground"
      >
        <Info className="h-3 w-3" />
      </button>
      {open ? (
        <span className="absolute left-1/2 top-full z-20 mt-1 -translate-x-1/2 whitespace-nowrap border border-border bg-popover px-2 py-1 text-[10px] text-foreground shadow-md">
          {label}
        </span>
      ) : null}
    </span>
  );
}

export function ExpressionEditor({
  value,
  onChange,
  placeholder,
  singleLine,
  warn,
  warnTitle,
  className,
  rows,
}: {
  value: string;
  onChange: (next: string) => void;
  placeholder?: string;
  singleLine?: boolean;
  warn?: boolean;
  warnTitle?: string;
  className?: string;
  rows?: number;
}) {
  return (
    <div
      className={`group relative flex w-full items-stretch overflow-hidden border bg-background/70 font-mono text-[11px] transition-colors focus-within:border-primary/40 ${warn ? "border-amber-500/40" : "border-border"} ${singleLine ? "h-8" : ""} ${className ?? ""}`}
      title={warn ? warnTitle : undefined}
    >
      <span
        aria-hidden
        className="flex select-none items-center border-r border-border/60 bg-muted/30 px-1.5 text-[10px] text-muted-foreground"
      >
        ƒx
      </span>
      <textarea
        value={value}
        onChange={(event) => {
          let next = event.target.value;
          if (singleLine) next = next.replace(/\r?\n/g, "");
          onChange(next);
        }}
        onKeyDown={(event) => {
          if (singleLine && event.key === "Enter") event.preventDefault();
        }}
        placeholder={placeholder}
        spellCheck={false}
        rows={singleLine ? 1 : (rows ?? 2)}
        className={`block w-full resize-none bg-transparent px-2 leading-[28px] outline-none placeholder:text-muted-foreground/60 ${singleLine ? "h-8 py-0" : "min-h-[28px] py-1"}`}
      />
    </div>
  );
}
