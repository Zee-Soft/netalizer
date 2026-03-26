const STORAGE_KEY = "netalizer.savedSignals";

export interface SavedSignalDefinition {
  id: string;
  name: string;
  valueExpression: string;
  includeExpression: string;
  createdAt: string;
  updatedAt: string;
}

function canUseLocalStorage() {
  return typeof window !== "undefined" && typeof window.localStorage !== "undefined";
}

function nextId(prefix: string) {
  if (typeof crypto !== "undefined" && typeof crypto.randomUUID === "function") {
    return `${prefix}-${crypto.randomUUID()}`;
  }

  return `${prefix}-${Date.now()}-${Math.random().toString(36).slice(2, 10)}`;
}

export function createSavedSignalDefinition(): SavedSignalDefinition {
  const now = new Date().toISOString();
  return {
    id: nextId("signal"),
    name: "",
    valueExpression: "",
    includeExpression: "",
    createdAt: now,
    updatedAt: now,
  };
}

function normalizeSignalDefinition(
  signal: SavedSignalDefinition,
): SavedSignalDefinition {
  const createdAt =
    typeof signal.createdAt === "string" && signal.createdAt
      ? signal.createdAt
      : new Date().toISOString();
  const updatedAt =
    typeof signal.updatedAt === "string" && signal.updatedAt
      ? signal.updatedAt
      : createdAt;

  return {
    id: typeof signal.id === "string" && signal.id.trim() ? signal.id : nextId("signal"),
    name: typeof signal.name === "string" ? signal.name : "",
    valueExpression:
      typeof signal.valueExpression === "string" ? signal.valueExpression : "",
    includeExpression:
      typeof signal.includeExpression === "string" ? signal.includeExpression : "",
    createdAt,
    updatedAt,
  };
}

function readSavedSignals(): SavedSignalDefinition[] {
  if (!canUseLocalStorage()) {
    return [];
  }

  const raw = window.localStorage.getItem(STORAGE_KEY);
  if (!raw) {
    return [];
  }

  try {
    const parsed = JSON.parse(raw) as SavedSignalDefinition[];
    if (!Array.isArray(parsed)) {
      return [];
    }

    return parsed
      .filter((value) => value && typeof value.name === "string")
      .map(normalizeSignalDefinition)
      .sort((left, right) => right.updatedAt.localeCompare(left.updatedAt));
  } catch {
    window.localStorage.removeItem(STORAGE_KEY);
    return [];
  }
}

function writeSavedSignals(signals: SavedSignalDefinition[]) {
  if (!canUseLocalStorage()) {
    return;
  }

  window.localStorage.setItem(STORAGE_KEY, JSON.stringify(signals));
}

export function listSavedSignals() {
  return readSavedSignals();
}

export function saveSignalDefinition(signal: SavedSignalDefinition) {
  const trimmedName = signal.name.trim();
  if (!trimmedName) {
    throw new Error("Signal name is required");
  }

  const valueExpression = signal.valueExpression.trim();
  if (!valueExpression) {
    throw new Error("Value expression is required");
  }

  const now = new Date().toISOString();
  const current = readSavedSignals();
  const existing = current.find((candidate) => candidate.id === signal.id);

  const saved: SavedSignalDefinition = normalizeSignalDefinition({
    ...signal,
    name: trimmedName,
    valueExpression,
    includeExpression: signal.includeExpression.trim(),
    createdAt: existing?.createdAt ?? signal.createdAt ?? now,
    updatedAt: now,
  });

  const next = [saved, ...current.filter((candidate) => candidate.id !== saved.id)].sort(
    (left, right) => right.updatedAt.localeCompare(left.updatedAt),
  );

  writeSavedSignals(next);
  return saved;
}

export function deleteSignalDefinition(id: string) {
  const current = readSavedSignals();
  writeSavedSignals(current.filter((signal) => signal.id !== id));
}