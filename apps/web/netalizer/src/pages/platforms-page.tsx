import { Copy, Eye, EyeOff, FileArchive, MoreVertical, Pencil, Plus } from "lucide-react";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { useNavigate, useOutletContext, useSearchParams } from "react-router-dom";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogBody,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogPopup,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  createPlatformVersion,
  duplicatePlatformVersion,
  listPlatformVersions,
  updatePlatformVersion,
} from "@/features/analysis/lib/parser-client";
import type {
  CreatePlatformVersionInput,
  PlatformRecord,
  PlatformVersionRecord,
  ProtocolDatabaseRecord,
} from "@/features/analysis/types/analysis";
import type { PlatformsOutletContext } from "@/pages/platforms-layout";

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const textareaClass =
  "min-h-20 w-full border border-border bg-background/70 px-2 py-1.5 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40";

const DEFAULT_VERSION_FORM: CreatePlatformVersionInput = { label: "", notes: "" };

function formatBytes(bytes: number) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  return `${(bytes / (1024 * 1024)).toFixed(1)} MB`;
}

function fileKindLabel(kind: string) {
  switch (kind) {
    case "andf":
      return "ANDF";
    case "vsdb":
      return "VSDB";
    default:
      return "DBC";
  }
}

export default function PlatformsIndexPage() {
  const navigate = useNavigate();
  const [searchParams, setSearchParams] = useSearchParams();
  const { platforms, databases, refresh, notify, setError } =
    useOutletContext<PlatformsOutletContext>();

  const platformId = searchParams.get("platformId");
  const versionFilter = searchParams.get("versionId");
  const selectedPlatform = useMemo(
    () => (platformId ? platforms.find((p) => p.id === platformId) ?? null : null),
    [platformId, platforms],
  );

  const [versions, setVersions] = useState<PlatformVersionRecord[]>([]);
  const [versionsLoading, setVersionsLoading] = useState(false);
  const [versionDialogOpen, setVersionDialogOpen] = useState(false);
  const [versionForm, setVersionForm] =
    useState<CreatePlatformVersionInput>(DEFAULT_VERSION_FORM);
  const [versionSaving, setVersionSaving] = useState(false);
  const [duplicatingVersionId, setDuplicatingVersionId] = useState<string | null>(null);
  const [duplicateSource, setDuplicateSource] = useState<PlatformVersionRecord | null>(null);
  const [duplicateForm, setDuplicateForm] =
    useState<CreatePlatformVersionInput>(DEFAULT_VERSION_FORM);
  const [editTarget, setEditTarget] = useState<PlatformVersionRecord | null>(null);
  const [editForm, setEditForm] = useState<CreatePlatformVersionInput>(DEFAULT_VERSION_FORM);
  const [editSaving, setEditSaving] = useState(false);

  useEffect(() => {
    if (!selectedPlatform) {
      setVersions([]);
      return;
    }
    let cancelled = false;
    void (async () => {
      setVersionsLoading(true);
      try {
        const result = await listPlatformVersions(selectedPlatform.id);
        if (cancelled) return;
        setVersions(result);
      } catch (caught) {
        if (cancelled) return;
        setError(caught instanceof Error ? caught.message : "Unable to load versions");
      } finally {
        if (!cancelled) setVersionsLoading(false);
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [selectedPlatform, setError]);

  const platformDatabases = useMemo(() => {
    if (!selectedPlatform) return [] as ProtocolDatabaseRecord[];
    const forPlatform = databases.filter((db) => db.platformId === selectedPlatform.id);
    if (!versionFilter) return forPlatform;
    return forPlatform.filter((db) => db.platformVersionId === versionFilter);
  }, [databases, selectedPlatform, versionFilter]);

  const updateVersionFilter = useCallback(
    (nextVersionId: string | null) => {
      setSearchParams(
        (prev) => {
          const next = new URLSearchParams(prev);
          if (nextVersionId) {
            next.set("versionId", nextVersionId);
          } else {
            next.delete("versionId");
          }
          return next;
        },
        { replace: true },
      );
    },
    [setSearchParams],
  );

  const submitVersion = useCallback(async () => {
    if (!selectedPlatform) return;
    setVersionSaving(true);
    setError(null);
    try {
      const created = await createPlatformVersion(selectedPlatform.id, {
        label: versionForm.label?.trim() || undefined,
        notes: versionForm.notes?.trim() || undefined,
      });
      setVersions((prev) => [created, ...prev]);
      setVersionForm(DEFAULT_VERSION_FORM);
      setVersionDialogOpen(false);
      notify(`Version v${created.versionNumber} created.`);
      void refresh();
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to create version");
    } finally {
      setVersionSaving(false);
    }
  }, [notify, refresh, selectedPlatform, setError, versionForm]);

  const handleDuplicateVersion = useCallback(
    (source: PlatformVersionRecord) => {
      setDuplicateSource(source);
      setDuplicateForm({
        label: source.label ? `${source.label} (copy)` : "",
        notes: source.notes ?? "",
      });
    },
    [],
  );

  const submitDuplicate = useCallback(async () => {
    if (!selectedPlatform || !duplicateSource) return;
    setDuplicatingVersionId(duplicateSource.id);
    setError(null);
    try {
      const created = await duplicatePlatformVersion(
        selectedPlatform.id,
        duplicateSource.id,
        {
          label: duplicateForm.label?.trim() || undefined,
          notes: duplicateForm.notes?.trim() || undefined,
        },
      );
      setVersions((prev) => [created, ...prev]);
      notify(
        `Duplicated v${duplicateSource.versionNumber} → v${created.versionNumber}.`,
      );
      updateVersionFilter(created.id);
      setDuplicateSource(null);
      setDuplicateForm(DEFAULT_VERSION_FORM);
      void refresh();
    } catch (caught) {
      setError(
        caught instanceof Error ? caught.message : "Unable to duplicate version",
      );
    } finally {
      setDuplicatingVersionId(null);
    }
  }, [
    duplicateForm,
    duplicateSource,
    notify,
    refresh,
    selectedPlatform,
    setError,
    updateVersionFilter,
  ]);

  const openEditVersion = useCallback((version: PlatformVersionRecord) => {
    setEditTarget(version);
    setEditForm({ label: version.label ?? "", notes: version.notes ?? "" });
  }, []);

  const submitEditVersion = useCallback(async () => {
    if (!selectedPlatform || !editTarget) return;
    setEditSaving(true);
    setError(null);
    try {
      const updated = await updatePlatformVersion(
        selectedPlatform.id,
        editTarget.id,
        {
          label: editForm.label?.trim() ? editForm.label.trim() : undefined,
          notes: editForm.notes?.trim() ? editForm.notes.trim() : undefined,
        },
      );
      setVersions((prev) =>
        prev.map((v) => (v.id === updated.id ? updated : v)),
      );
      notify(`Updated v${updated.versionNumber}.`);
      setEditTarget(null);
      setEditForm(DEFAULT_VERSION_FORM);
      void refresh();
    } catch (caught) {
      setError(
        caught instanceof Error ? caught.message : "Unable to update version",
      );
    } finally {
      setEditSaving(false);
    }
  }, [editForm, editTarget, notify, refresh, selectedPlatform, setError]);

  const editorHrefForPlatform = useCallback((id: string) => {
    const params = new URLSearchParams();
    params.set("platformId", id);
    return `/platforms/editor?${params.toString()}`;
  }, []);

  const openDatabase = useCallback(
    (database: ProtocolDatabaseRecord) => {
      const params = new URLSearchParams();
      params.set("databaseId", database.id);
      if (database.platformId) params.set("platformId", database.platformId);
      navigate(`/platforms/editor?${params.toString()}`);
    },
    [navigate],
  );

  if (!selectedPlatform) {
    return (
      <div className="flex flex-1 items-center justify-center px-4 py-10 text-center text-[11px] text-muted-foreground">
        Select a platform or protocol from the tree on the left, or create a new
        platform.
      </div>
    );
  }

  return (
    <>
      <PlatformDetailPane
        platform={selectedPlatform}
        versions={versions}
        versionsLoading={versionsLoading}
        databases={platformDatabases}
        versionFilter={versionFilter}
        duplicatingVersionId={duplicatingVersionId}
        onCreateVersion={() => {
          setVersionForm(DEFAULT_VERSION_FORM);
          setVersionDialogOpen(true);
        }}
        onDuplicateVersion={handleDuplicateVersion}
        onEditVersion={openEditVersion}
        onFilterByVersion={updateVersionFilter}
        onOpenEditor={() => navigate(editorHrefForPlatform(selectedPlatform.id))}
        onOpenDatabase={openDatabase}
      />

      <Dialog open={versionDialogOpen} onOpenChange={setVersionDialogOpen}>
        <DialogPopup>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (!versionSaving) void submitVersion();
            }}
          >
          <DialogHeader>
            <DialogTitle>New version of {selectedPlatform.name}</DialogTitle>
            <DialogDescription>
              Snapshot the current platform configuration so future edits can iterate
              without disturbing prior captures.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <input
              className={inputClass}
              placeholder="Label (optional, e.g. 2026.05)"
              value={versionForm.label ?? ""}
              onChange={(event) =>
                setVersionForm((c) => ({ ...c, label: event.target.value }))
              }
            />
            <textarea
              className={textareaClass}
              placeholder="Release notes (optional)"
              value={versionForm.notes ?? ""}
              onChange={(event) =>
                setVersionForm((c) => ({ ...c, notes: event.target.value }))
              }
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setVersionDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              className="gap-2"
              disabled={versionSaving}
            >
              <Plus className="h-4 w-4" />
              {versionSaving ? "Creating…" : "Create version"}
            </Button>
          </DialogFooter>
          </form>
        </DialogPopup>
      </Dialog>

      <Dialog
        open={duplicateSource !== null}
        onOpenChange={(open) => {
          if (!open) {
            setDuplicateSource(null);
            setDuplicateForm(DEFAULT_VERSION_FORM);
          }
        }}
      >
        <DialogPopup>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (duplicatingVersionId !== duplicateSource?.id) void submitDuplicate();
            }}
          >
          <DialogHeader>
            <DialogTitle>
              Duplicate v{duplicateSource?.versionNumber}
              {duplicateSource?.label ? ` (${duplicateSource.label})` : ""}
            </DialogTitle>
            <DialogDescription>
              Creates a new version with copies of every protocol currently in this version.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <input
              className={inputClass}
              placeholder="Label for the new version (optional)"
              value={duplicateForm.label ?? ""}
              onChange={(event) =>
                setDuplicateForm((c) => ({ ...c, label: event.target.value }))
              }
            />
            <textarea
              className={textareaClass}
              placeholder="Release notes (optional)"
              value={duplicateForm.notes ?? ""}
              onChange={(event) =>
                setDuplicateForm((c) => ({ ...c, notes: event.target.value }))
              }
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                setDuplicateSource(null);
                setDuplicateForm(DEFAULT_VERSION_FORM);
              }}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              className="gap-2"
              disabled={duplicatingVersionId === duplicateSource?.id}
            >
              <Copy className="h-4 w-4" />
              {duplicatingVersionId === duplicateSource?.id
                ? "Duplicating…"
                : "Duplicate"}
            </Button>
          </DialogFooter>
          </form>
        </DialogPopup>
      </Dialog>

      <Dialog
        open={editTarget !== null}
        onOpenChange={(open) => {
          if (!open) {
            setEditTarget(null);
            setEditForm(DEFAULT_VERSION_FORM);
          }
        }}
      >
        <DialogPopup>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (!editSaving) void submitEditVersion();
            }}
          >
          <DialogHeader>
            <DialogTitle>Edit v{editTarget?.versionNumber} details</DialogTitle>
            <DialogDescription>
              Update the label and notes shown for this version.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <input
              className={inputClass}
              placeholder="Label (optional)"
              value={editForm.label ?? ""}
              onChange={(event) =>
                setEditForm((c) => ({ ...c, label: event.target.value }))
              }
            />
            <textarea
              className={textareaClass}
              placeholder="Notes (optional)"
              value={editForm.notes ?? ""}
              onChange={(event) =>
                setEditForm((c) => ({ ...c, notes: event.target.value }))
              }
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => {
                setEditTarget(null);
                setEditForm(DEFAULT_VERSION_FORM);
              }}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              className="gap-2"
              disabled={editSaving}
            >
              <Pencil className="h-4 w-4" />
              {editSaving ? "Saving…" : "Save"}
            </Button>
          </DialogFooter>
          </form>
        </DialogPopup>
      </Dialog>
    </>
  );
}

type PlatformDetailPaneProps = {
  platform: PlatformRecord;
  versions: PlatformVersionRecord[];
  versionsLoading: boolean;
  databases: ProtocolDatabaseRecord[];
  versionFilter: string | null;
  duplicatingVersionId: string | null;
  onCreateVersion: () => void;
  onDuplicateVersion: (version: PlatformVersionRecord) => void;
  onEditVersion: (version: PlatformVersionRecord) => void;
  onFilterByVersion: (versionId: string | null) => void;
  onOpenEditor: () => void;
  onOpenDatabase: (database: ProtocolDatabaseRecord) => void;
};

function PlatformDetailPane({
  platform,
  versions,
  versionsLoading,
  databases,
  versionFilter,
  duplicatingVersionId,
  onCreateVersion,
  onDuplicateVersion,
  onEditVersion,
  onFilterByVersion,
  onOpenEditor,
  onOpenDatabase,
}: PlatformDetailPaneProps) {
  const activeVersion = versionFilter
    ? versions.find((v) => v.id === versionFilter) ?? null
    : null;
  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto">
      <div className="border-b border-border bg-card/20 px-4 py-3">
        <div className="flex items-start justify-between gap-3">
          <div className="min-w-0">
            <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
              Platform
            </div>
            <div className="mt-0.5 truncate text-[14px] font-semibold text-foreground">
              {platform.name}
            </div>
            <div className="mt-0.5 truncate text-[11px] text-muted-foreground">
              {platform.slug}
            </div>
            {platform.description ? (
              <div className="mt-2 text-[11px] text-foreground/85">
                {platform.description}
              </div>
            ) : null}
          </div>
        </div>
      </div>

      <div className="flex h-8 shrink-0 items-center justify-between border-b border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <span>Versions</span>
        <Button
          type="button"
          size="sm"
          variant="outline"
          className="h-6 gap-1 px-2 text-[10px]"
          onClick={onCreateVersion}
        >
          <Plus className="h-3 w-3" />
          New version
        </Button>
      </div>
      {versionsLoading ? (
        <div className="px-4 py-3 text-[11px] text-muted-foreground">Loading…</div>
      ) : versions.length === 0 ? (
        <div className="px-4 py-3 text-[11px] text-muted-foreground">
          No versions yet — creating one snapshots the current configuration.
        </div>
      ) : (
        versions.map((v, index) => {
          const isLatest = index === 0;
          const isFiltered = versionFilter === v.id;
          const isDuplicating = duplicatingVersionId === v.id;
          return (
            <div
              key={v.id}
              className={`flex flex-wrap items-center justify-between gap-x-3 gap-y-1 border-b border-border px-4 py-2 last:border-b-0 transition-colors ${
                isFiltered ? "bg-primary/10" : "hover:bg-accent/15"
              }`}
            >
              <button
                type="button"
                onClick={() => onFilterByVersion(isFiltered ? null : v.id)}
                aria-pressed={isFiltered}
                title={isFiltered ? "Clear version filter" : "Show protocols for this version"}
                className="flex min-w-0 flex-1 items-center gap-2 text-left"
              >
                <div className="min-w-0 flex-1">
                  <div className="flex items-center gap-2">
                    <span className="text-[12px] font-medium text-foreground">
                      v{v.versionNumber}
                    </span>
                    {v.label ? (
                      <span className="text-[11px] text-muted-foreground">{v.label}</span>
                    ) : null}
                    {isLatest ? (
                      <span className="border border-primary/40 bg-primary/15 px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-primary">
                        Latest
                      </span>
                    ) : null}
                    {isFiltered ? (
                      <span className="border border-primary/50 bg-primary px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-primary-foreground">
                        Selected
                      </span>
                    ) : null}
                  </div>
                  {v.notes ? (
                    <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                      {v.notes}
                    </div>
                  ) : null}
                </div>
              </button>
              <div className="flex shrink-0 items-center gap-2">
                <span className="hidden text-[10px] text-muted-foreground sm:inline">
                  {new Date(v.createdAt).toLocaleString()}
                </span>
                <VersionRowMenu
                  version={v}
                  isFiltered={isFiltered}
                  isDuplicating={isDuplicating}
                  onToggleFilter={() => onFilterByVersion(isFiltered ? null : v.id)}
                  onDuplicate={() => onDuplicateVersion(v)}
                  onEdit={() => onEditVersion(v)}
                />
              </div>
            </div>
          );
        })
      )}

      <div className="flex h-8 shrink-0 items-center justify-between gap-2 border-y border-border bg-card/20 px-4 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <div className="flex items-center gap-2">
          <span>Platform Protocols</span>
          {activeVersion ? (
            <span className="flex items-center gap-1 border border-primary/40 bg-primary/10 px-1.5 py-px text-[9px] uppercase tracking-[0.14em] text-primary">
              v{activeVersion.versionNumber}
              {activeVersion.label ? ` · ${activeVersion.label}` : ""}
              <button
                type="button"
                className="ml-1 text-primary/80 hover:text-primary"
                onClick={() => onFilterByVersion(null)}
                aria-label="Clear version filter"
              >
                ×
              </button>
            </span>
          ) : null}
        </div>
        <div className="flex items-center gap-2">
          <span className="tabular-nums">{databases.length}</span>
          <Button
            type="button"
            size="sm"
            variant="outline"
            className="h-6 gap-1 px-2 text-[10px]"
            onClick={onOpenEditor}
          >
            <Plus className="h-3 w-3" />
            New protocol
          </Button>
        </div>
      </div>
      {databases.length === 0 ? (
        <div className="px-4 py-3 text-[11px] text-muted-foreground">
          {activeVersion
            ? `No protocols associated with v${activeVersion.versionNumber} yet.`
            : "No platform-specific protocols yet."}{" "}
          <button
            type="button"
            className="text-primary underline-offset-2 hover:underline"
            onClick={onOpenEditor}
          >
            Create one
          </button>
          .
        </div>
      ) : (
        databases.map((database) => (
          <button
            key={database.id}
            type="button"
            onClick={() => onOpenDatabase(database)}
            className="flex w-full items-center justify-between gap-3 border-b border-border px-4 py-2 text-left last:border-b-0 transition-colors hover:bg-accent/20"
          >
            <div className="min-w-0 flex-1">
              <div className="flex items-center gap-2">
                <FileArchive className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                <span className="truncate text-[12px] font-medium text-foreground">
                  {database.name}
                </span>
                {database.fileName && database.fileName !== database.name ? (
                  <span className="truncate text-[10px] text-muted-foreground">
                    {database.fileName}
                  </span>
                ) : null}
              </div>
              <div className="mt-0.5 truncate text-[10px] text-muted-foreground">
                {fileKindLabel(database.fileKind)} · v{database.platformVersionNumber}
                {database.platformVersionLabel
                  ? ` (${database.platformVersionLabel})`
                  : ""}{" "}
                · {formatBytes(database.fileSize)}
                <span className="hidden sm:inline">
                  {" · "}
                  {new Date(database.uploadedAt).toLocaleString()}
                </span>
              </div>
            </div>
            <span className="h-7 shrink-0 rounded border border-border px-2.5 text-[10px] leading-7 text-foreground">
              Open
            </span>
          </button>
        ))
      )}
    </div>
  );
}

type VersionRowMenuProps = {
  version: PlatformVersionRecord;
  isFiltered: boolean;
  isDuplicating: boolean;
  onToggleFilter: () => void;
  onDuplicate: () => void;
  onEdit: () => void;
};

function VersionRowMenu({
  version,
  isFiltered,
  isDuplicating,
  onToggleFilter,
  onDuplicate,
  onEdit,
}: VersionRowMenuProps) {
  const [open, setOpen] = useState(false);
  const containerRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!open) return;
    const handlePointer = (event: MouseEvent) => {
      if (!containerRef.current?.contains(event.target as Node)) {
        setOpen(false);
      }
    };
    const handleKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") setOpen(false);
    };
    window.addEventListener("mousedown", handlePointer);
    window.addEventListener("keydown", handleKey);
    return () => {
      window.removeEventListener("mousedown", handlePointer);
      window.removeEventListener("keydown", handleKey);
    };
  }, [open]);

  const close = () => setOpen(false);
  const run = (fn: () => void) => () => {
    close();
    fn();
  };

  return (
    <div className="relative" ref={containerRef}>
      <Button
        type="button"
        size="sm"
        variant="ghost"
        className="h-6 w-6 p-0 text-muted-foreground hover:text-foreground"
        onClick={() => setOpen((v) => !v)}
        aria-label={`Actions for v${version.versionNumber}`}
        aria-haspopup="menu"
        aria-expanded={open}
        title="More actions"
      >
        <MoreVertical className="h-3.5 w-3.5" />
      </Button>
      {open ? (
        <div
          role="menu"
          className="absolute right-0 top-full z-20 mt-1 w-52 border border-border bg-popover py-1 text-[12px] shadow-md"
        >
          <MenuItem
            icon={isFiltered ? <EyeOff className="h-3.5 w-3.5" /> : <Eye className="h-3.5 w-3.5" />}
            label={isFiltered ? "Clear filter" : "View protocols of this version"}
            onClick={run(onToggleFilter)}
          />
          <MenuItem
            icon={<Copy className="h-3.5 w-3.5" />}
            label={isDuplicating ? "Duplicating…" : "Duplicate version"}
            disabled={isDuplicating}
            onClick={run(onDuplicate)}
          />
          <MenuItem
            icon={<Pencil className="h-3.5 w-3.5" />}
            label="Edit details"
            onClick={run(onEdit)}
          />
        </div>
      ) : null}
    </div>
  );
}

function MenuItem({
  icon,
  label,
  onClick,
  disabled,
}: {
  icon: React.ReactNode;
  label: string;
  onClick: () => void;
  disabled?: boolean;
}) {
  return (
    <button
      type="button"
      role="menuitem"
      onClick={onClick}
      disabled={disabled}
      className="flex w-full items-center gap-2 px-3 py-1.5 text-left text-foreground transition-colors hover:bg-accent/40 disabled:cursor-not-allowed disabled:opacity-50"
    >
      <span className="text-muted-foreground">{icon}</span>
      <span className="flex-1 truncate">{label}</span>
    </button>
  );
}
