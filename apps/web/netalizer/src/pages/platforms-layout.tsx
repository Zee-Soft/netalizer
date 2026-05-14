import {
  ArrowLeft,
  ChevronDown,
  ChevronRight,
  FileArchive,
  Globe,
  Plus,
  RefreshCw,
  Trash2,
  Upload,
} from "lucide-react";import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
} from "react";
import { Outlet, useLocation, useNavigate, useSearchParams } from "react-router-dom";
import { AnalysisShell } from "@/features/analysis/components/analysis-shell";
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
  createPlatform,
  deleteGlobalProtocol,
  deleteProtocolDatabase,
  listGlobalProtocols,
  listProtocolDatabases,
  listVehicleContext,
  uploadGlobalProtocol,
} from "@/features/analysis/lib/parser-client";
import type {
  CreatePlatformInput,
  GlobalProtocolRecord,
  PlatformRecord,
  ProtocolDatabaseRecord,
} from "@/features/analysis/types/analysis";

const inputClass =
  "h-8 w-full border border-border bg-background/70 px-2 text-[12px] outline-none transition-colors focus:border-primary/40";
const textareaClass =
  "min-h-20 w-full border border-border bg-background/70 px-2 py-1.5 text-[12px] leading-5 outline-none transition-colors focus:border-primary/40";

const DEFAULT_PLATFORM_FORM: CreatePlatformInput = { name: "", slug: "", description: "" };

function slugify(value: string) {
  return value
    .toLowerCase()
    .trim()
    .replace(/[^a-z0-9]+/g, "-")
    .replace(/^-+|-+$/g, "");
}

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

function trimProtocolPathExtension(value: string) {
  return value.replace(/\.(yml|yaml|dbc|vsdb)$/i, "");
}

export type PlatformsOutletContext = {
  platforms: PlatformRecord[];
  databases: ProtocolDatabaseRecord[];
  globalProtocols: GlobalProtocolRecord[];
  refresh: () => Promise<void>;
  notify: (message: string) => void;
  setError: (message: string | null) => void;
};

export default function PlatformsLayout() {
  const navigate = useNavigate();
  const location = useLocation();
  const [searchParams] = useSearchParams();

  const [platforms, setPlatforms] = useState<PlatformRecord[]>([]);
  const [databases, setDatabases] = useState<ProtocolDatabaseRecord[]>([]);
  const [globalProtocols, setGlobalProtocols] = useState<GlobalProtocolRecord[]>([]);
  const [contextPending, setContextPending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const [platformDialogOpen, setPlatformDialogOpen] = useState(false);
  const [platformForm, setPlatformForm] =
    useState<CreatePlatformInput>(DEFAULT_PLATFORM_FORM);
  const [platformSaving, setPlatformSaving] = useState(false);

  const [expandedPlatforms, setExpandedPlatforms] = useState<Set<string>>(new Set());
  const [globalsExpanded, setGlobalsExpanded] = useState(true);

  const refresh = useCallback(async () => {
    setContextPending(true);
    setError(null);
    try {
      const [context, dbList, globals] = await Promise.all([
        listVehicleContext(),
        listProtocolDatabases(),
        listGlobalProtocols(),
      ]);
      setPlatforms(context.platforms);
      setDatabases(dbList);
      setGlobalProtocols(globals);
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to load platforms");
    } finally {
      setContextPending(false);
    }
  }, []);

  useEffect(() => {
    void refresh();
  }, [refresh]);

  // Auto-expand the platform that's currently selected (via query string).
  const selectedPlatformId = searchParams.get("platformId");
  const selectedDatabaseId = searchParams.get("databaseId");
  const selectedGlobalProtocolId = searchParams.get("globalProtocolId");

  useEffect(() => {
    if (!selectedPlatformId) return;
    setExpandedPlatforms((prev) => {
      if (prev.has(selectedPlatformId)) return prev;
      const next = new Set(prev);
      next.add(selectedPlatformId);
      return next;
    });
  }, [selectedPlatformId]);

  const databasesByPlatform = useMemo(() => {
    const map = new Map<string, ProtocolDatabaseRecord[]>();
    for (const db of databases) {
      if (!db.platformId) continue;
      const list = map.get(db.platformId) ?? [];
      list.push(db);
      map.set(db.platformId, list);
    }
    return map;
  }, [databases]);

  const submitPlatform = useCallback(async () => {
    if (!platformForm.name.trim()) {
      setError("Platform name is required.");
      return;
    }
    setPlatformSaving(true);
    setError(null);
    try {
      const created = await createPlatform({
        ...platformForm,
        name: platformForm.name.trim(),
        slug: (platformForm.slug?.trim() || slugify(platformForm.name)) as string,
      });
      setPlatformForm(DEFAULT_PLATFORM_FORM);
      setPlatformDialogOpen(false);
      await refresh();
      navigate(`/platforms?platformId=${created.id}`);
      setNotice("Platform created.");
    } catch (caught) {
      setError(caught instanceof Error ? caught.message : "Unable to create platform");
    } finally {
      setPlatformSaving(false);
    }
  }, [navigate, platformForm, refresh]);

  const togglePlatform = useCallback((platformId: string) => {
    setExpandedPlatforms((prev) => {
      const next = new Set(prev);
      if (next.has(platformId)) next.delete(platformId);
      else next.add(platformId);
      return next;
    });
  }, []);

  const onSelectPlatform = useCallback(
    (platformId: string) => {
      navigate(`/platforms?platformId=${platformId}`);
    },
    [navigate],
  );

  const onSelectDatabase = useCallback(
    (database: ProtocolDatabaseRecord) => {
      const params = new URLSearchParams();
      params.set("databaseId", database.id);
      if (database.platformId) params.set("platformId", database.platformId);
      navigate(`/platforms/editor?${params.toString()}`);
    },
    [navigate],
  );

  const onSelectGlobalProtocol = useCallback(
    (protocol: GlobalProtocolRecord) => {
      navigate(
        `/platforms/editor?globalProtocolId=${encodeURIComponent(protocol.id)}`,
      );
    },
    [navigate],
  );

  const onCreateProtocolForPlatform = useCallback(
    (platformId: string) => {
      navigate(`/platforms/editor?platformId=${platformId}`);
    },
    [navigate],
  );

  const handleUploadGlobal = useCallback(
    async (file: File) => {
      try {
        setError(null);
        await uploadGlobalProtocol(file);
        setNotice(`Uploaded ${file.name}`);
        await refresh();
      } catch (caught) {
        setError(caught instanceof Error ? caught.message : "Upload failed");
      }
    },
    [refresh],
  );

  const handleDeleteGlobal = useCallback(
    async (protocol: GlobalProtocolRecord) => {
      if (
        !window.confirm(
          `Delete global protocol "${protocol.name}"? This cannot be undone.`,
        )
      ) {
        return;
      }
      try {
        setError(null);
        await deleteGlobalProtocol(protocol.id);
        setNotice(`Deleted ${protocol.name}`);
        await refresh();
      } catch (caught) {
        setError(caught instanceof Error ? caught.message : "Delete failed");
      }
    },
    [refresh],
  );

  const handleDeleteDatabase = useCallback(
    async (database: ProtocolDatabaseRecord) => {
      if (
        !window.confirm(
          `Delete protocol "${database.name}"? This cannot be undone.`,
        )
      ) {
        return;
      }
      try {
        setError(null);
        await deleteProtocolDatabase(database.id);
        setNotice(`Deleted ${database.name}`);
        if (selectedDatabaseId === database.id) {
          const params = new URLSearchParams();
          if (database.platformId) params.set("platformId", database.platformId);
          navigate(
            params.toString().length > 0
              ? `/platforms?${params.toString()}`
              : "/platforms",
          );
        }
        await refresh();
      } catch (caught) {
        setError(caught instanceof Error ? caught.message : "Delete failed");
      }
    },
    [navigate, refresh, selectedDatabaseId],
  );

  const selectionSummary = useMemo(() => {
    if (selectedGlobalProtocolId) {
      const match = globalProtocols.find((p) => p.id === selectedGlobalProtocolId);
      return match ? match.name : "Global Protocol";
    }
    if (selectedDatabaseId) {
      const match = databases.find((d) => d.id === selectedDatabaseId);
      return match ? match.name : "Protocol";
    }
    if (selectedPlatformId) {
      const match = platforms.find((p) => p.id === selectedPlatformId);
      return match ? match.name : "Platform";
    }
    return location.pathname.startsWith("/platforms/editor") ? "Protocol Editor" : "Platforms";
  }, [
    databases,
    globalProtocols,
    location.pathname,
    platforms,
    selectedDatabaseId,
    selectedGlobalProtocolId,
    selectedPlatformId,
  ]);

  const outletContext: PlatformsOutletContext = useMemo(
    () => ({
      platforms,
      databases,
      globalProtocols,
      refresh,
      notify: (message: string) => setNotice(message),
      setError,
    }),
    [databases, globalProtocols, platforms, refresh],
  );

  const isEditorRoute = location.pathname.startsWith("/platforms/editor");
  const hasMobileSelection =
    isEditorRoute ||
    Boolean(
      selectedPlatformId || selectedDatabaseId || selectedGlobalProtocolId,
    );
  const handleMobileBack = useCallback(() => {
    navigate("/platforms");
  }, [navigate]);

  return (
    <AnalysisShell active="platforms" selectionSummary={selectionSummary}>
      <section className="flex h-full min-h-0 flex-col overflow-hidden">
        <div className="flex h-14 shrink-0 items-center justify-between gap-2 border-b border-border px-3 sm:px-4">
          <div className="flex min-w-0 items-center gap-2">
            {hasMobileSelection ? (
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-8 w-8 shrink-0 p-0 xl:hidden"
                onClick={handleMobileBack}
                aria-label="Back to platforms"
              >
                <ArrowLeft className="h-4 w-4" />
              </Button>
            ) : null}
            <div className="min-w-0">
              <div className="text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
                Platforms
              </div>
              <div className="truncate text-[12px] font-medium text-foreground">
                {selectionSummary}
              </div>
            </div>
          </div>
          <div className="flex shrink-0 items-center gap-1.5">
            <Button
              type="button"
              variant="outline"
              size="sm"
              className="h-8 gap-1.5 px-2 text-[11px] sm:px-3"
              onClick={() => void refresh()}
              disabled={contextPending}
              aria-label="Refresh"
            >
              <RefreshCw className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">
                {contextPending ? "Refreshing…" : "Refresh"}
              </span>
            </Button>
            <Button
              type="button"
              size="sm"
              className="h-8 gap-1.5 px-2 text-[11px] sm:px-3"
              onClick={() => setPlatformDialogOpen(true)}
              aria-label="New platform"
            >
              <Plus className="h-3.5 w-3.5" />
              <span className="hidden sm:inline">New platform</span>
            </Button>
          </div>
        </div>

        {error ? (
          <div className="border-b border-destructive/30 bg-destructive/10 px-3 py-2 text-[11px] text-red-300">
            {error}
          </div>
        ) : null}
        {notice ? (
          <div className="border-b border-primary/25 bg-primary/10 px-3 py-2 text-[11px] text-primary">
            {notice}
          </div>
        ) : null}

        <div className="flex min-h-0 flex-1 overflow-hidden">
          <div
            className={`min-h-0 flex-1 xl:flex xl:w-[300px] xl:flex-none ${
              hasMobileSelection ? "hidden" : "flex"
            }`}
          >
            <PlatformsTree
              platforms={platforms}
              databasesByPlatform={databasesByPlatform}
              globalProtocols={globalProtocols}
              expandedPlatforms={expandedPlatforms}
              globalsExpanded={globalsExpanded}
              selectedPlatformId={selectedPlatformId}
              selectedDatabaseId={selectedDatabaseId}
              selectedGlobalProtocolId={selectedGlobalProtocolId}
              contextPending={contextPending}
              onTogglePlatform={togglePlatform}
              onToggleGlobals={() => setGlobalsExpanded((v) => !v)}
              onSelectPlatform={onSelectPlatform}
              onSelectDatabase={onSelectDatabase}
              onSelectGlobalProtocol={onSelectGlobalProtocol}
              onCreateProtocolForPlatform={onCreateProtocolForPlatform}
              onUploadGlobal={handleUploadGlobal}
              onDeleteGlobal={handleDeleteGlobal}
              onDeleteDatabase={handleDeleteDatabase}
            />
          </div>

          <div
            className={`min-h-0 flex-1 flex-col overflow-hidden xl:flex ${
              hasMobileSelection ? "flex" : "hidden"
            }`}
          >
            <Outlet context={outletContext} />
          </div>
        </div>
      </section>

      <Dialog open={platformDialogOpen} onOpenChange={setPlatformDialogOpen}>
        <DialogPopup>
          <form
            onSubmit={(event) => {
              event.preventDefault();
              if (!platformSaving) void submitPlatform();
            }}
          >
          <DialogHeader>
            <DialogTitle>New platform</DialogTitle>
            <DialogDescription>
              A reusable platform that vehicles can reference. Each platform owns its own
              versions and platform-specific protocols.
            </DialogDescription>
          </DialogHeader>
          <DialogBody className="space-y-2">
            <input
              className={inputClass}
              placeholder="Platform name"
              value={platformForm.name}
              onChange={(event) =>
                setPlatformForm((c) => ({
                  ...c,
                  name: event.target.value,
                  slug:
                    !c.slug || c.slug === slugify(c.name)
                      ? slugify(event.target.value)
                      : c.slug,
                }))
              }
            />
            <input
              className={inputClass}
              placeholder="platform-slug"
              value={platformForm.slug ?? ""}
              onChange={(event) =>
                setPlatformForm((c) => ({ ...c, slug: event.target.value }))
              }
            />
            <textarea
              className={textareaClass}
              placeholder="Description (optional)"
              value={platformForm.description ?? ""}
              onChange={(event) =>
                setPlatformForm((c) => ({ ...c, description: event.target.value }))
              }
            />
          </DialogBody>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              onClick={() => setPlatformDialogOpen(false)}
            >
              Cancel
            </Button>
            <Button
              type="submit"
              className="gap-2"
              disabled={platformSaving}
            >
              <Plus className="h-4 w-4" />
              {platformSaving ? "Creating…" : "Create"}
            </Button>
          </DialogFooter>
          </form>
        </DialogPopup>
      </Dialog>
    </AnalysisShell>
  );
}

type PlatformsTreeProps = {
  platforms: PlatformRecord[];
  databasesByPlatform: Map<string, ProtocolDatabaseRecord[]>;
  globalProtocols: GlobalProtocolRecord[];
  expandedPlatforms: Set<string>;
  globalsExpanded: boolean;
  selectedPlatformId: string | null;
  selectedDatabaseId: string | null;
  selectedGlobalProtocolId: string | null;
  contextPending: boolean;
  onTogglePlatform: (platformId: string) => void;
  onToggleGlobals: () => void;
  onSelectPlatform: (platformId: string) => void;
  onSelectDatabase: (database: ProtocolDatabaseRecord) => void;
  onSelectGlobalProtocol: (protocol: GlobalProtocolRecord) => void;
  onCreateProtocolForPlatform: (platformId: string) => void;
  onUploadGlobal: (file: File) => Promise<void>;
  onDeleteGlobal: (protocol: GlobalProtocolRecord) => Promise<void>;
  onDeleteDatabase: (database: ProtocolDatabaseRecord) => Promise<void>;
};

function PlatformsTree({
  platforms,
  databasesByPlatform,
  globalProtocols,
  expandedPlatforms,
  globalsExpanded,
  selectedPlatformId,
  selectedDatabaseId,
  selectedGlobalProtocolId,
  contextPending,
  onTogglePlatform,
  onToggleGlobals,
  onSelectPlatform,
  onSelectDatabase,
  onSelectGlobalProtocol,
  onCreateProtocolForPlatform,
  onUploadGlobal,
  onDeleteGlobal,
  onDeleteDatabase,
}: PlatformsTreeProps) {
  const fileInputRef = useRef<HTMLInputElement | null>(null);
  const [uploading, setUploading] = useState(false);

  const handleFileChange = async (event: React.ChangeEvent<HTMLInputElement>) => {
    const file = event.target.files?.[0];
    event.target.value = "";
    if (!file) return;
    setUploading(true);
    try {
      await onUploadGlobal(file);
    } finally {
      setUploading(false);
    }
  };

  const isPlatformProtocolSelected = selectedDatabaseId !== null;
  const isPlatformOnlySelected =
    selectedPlatformId !== null && !isPlatformProtocolSelected;

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto border-b border-border xl:border-b-0 xl:border-r">
      <div className="flex h-8 shrink-0 items-center justify-between border-b border-border bg-card/20 px-3 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <span>Platforms</span>
        <span className="tabular-nums">{platforms.length}</span>
      </div>

      {contextPending && platforms.length === 0 ? (
        <div className="px-4 py-4 text-[11px] text-muted-foreground">Loading…</div>
      ) : platforms.length === 0 ? (
        <div className="px-4 py-6 text-center text-[11px] text-muted-foreground">
          No platforms yet. Create one to get started.
        </div>
      ) : (
        platforms.map((p) => {
          const isExpanded = expandedPlatforms.has(p.id);
          const dbs = databasesByPlatform.get(p.id) ?? [];
          const isPlatformActive = isPlatformOnlySelected && selectedPlatformId === p.id;
          return (
            <div key={p.id} className="border-b border-border last:border-b-0">
              <TreeRow
                indent={0}
                expandable
                expanded={isExpanded}
                onToggle={() => onTogglePlatform(p.id)}
                active={isPlatformActive}
                onClick={() => onSelectPlatform(p.id)}
                icon={null}
                title={p.name}
                subtitle={p.slug}
                trailing={
                  <div className="flex items-center gap-1">
                    <span className="text-[10px] tabular-nums text-muted-foreground">
                      {dbs.length}
                    </span>
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={(event) => {
                        event.stopPropagation();
                        onCreateProtocolForPlatform(p.id);
                      }}
                      className="h-6 w-6 p-0 text-muted-foreground hover:text-foreground"
                      aria-label={`Add protocol to ${p.name}`}
                      title="Add protocol"
                    >
                      <Plus className="h-3 w-3" />
                    </Button>
                  </div>
                }
              />
              {isExpanded ? (
                dbs.length === 0 ? (
                  <div className="px-9 py-1.5 text-[10px] text-muted-foreground">
                    No protocols yet.
                  </div>
                ) : (
                  dbs.map((db) => {
                    const active = selectedDatabaseId === db.id;
                    return (
                      <TreeRow
                        key={db.id}
                        indent={1}
                        expandable={false}
                        active={active}
                        onClick={() => onSelectDatabase(db)}
                        icon={
                          <FileArchive className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                        }
                        title={db.name}
                        subtitle={`${fileKindLabel(db.fileKind)} · v${db.platformVersionNumber}`}
                        trailing={
                          <Button
                            size="sm"
                            variant="ghost"
                            onClick={(event) => {
                              event.stopPropagation();
                              void onDeleteDatabase(db);
                            }}
                            className="h-6 w-6 p-0 text-muted-foreground hover:text-destructive"
                            aria-label={`Delete ${db.name}`}
                            title="Delete"
                          >
                            <Trash2 className="h-3 w-3" />
                          </Button>
                        }
                      />
                    );
                  })
                )
              ) : null}
            </div>
          );
        })
      )}

      <div className="flex h-8 shrink-0 items-center justify-between gap-2 border-y border-border bg-card/20 px-3 text-[10px] font-semibold uppercase tracking-[0.16em] text-muted-foreground">
        <button
          type="button"
          onClick={onToggleGlobals}
          className="flex flex-1 items-center gap-1.5 text-left"
        >
          {globalsExpanded ? (
            <ChevronDown className="h-3 w-3" />
          ) : (
            <ChevronRight className="h-3 w-3" />
          )}
          <span>Global Protocols</span>
          <span className="ml-auto tabular-nums">{globalProtocols.length}</span>
        </button>
        <Button
          size="sm"
          variant="ghost"
          disabled={uploading}
          onClick={() => fileInputRef.current?.click()}
          className="h-6 w-6 shrink-0 p-0 text-muted-foreground hover:text-foreground"
          aria-label="Upload global protocol"
          title="Upload"
        >
          <Upload className="h-3 w-3" />
        </Button>
        <input
          ref={fileInputRef}
          type="file"
          accept=".dbc,.vsdb,.yml,.yaml"
          className="hidden"
          onChange={handleFileChange}
        />
      </div>

      {globalsExpanded ? (
        globalProtocols.length === 0 ? (
          <div className="px-4 py-3 text-[10px] text-muted-foreground">
            No global protocols yet.
          </div>
        ) : (
          globalProtocols.map((p) => {
            const isBuiltin = p.id.startsWith("builtin:");
            const active = selectedGlobalProtocolId === p.id;
            return (
              <TreeRow
                key={p.id}
                indent={0}
                expandable={false}
                active={active}
                onClick={() => onSelectGlobalProtocol(p)}
                icon={
                  <Globe className="h-3.5 w-3.5 shrink-0 text-muted-foreground" />
                }
                title={
                  <span className="flex min-w-0 items-center gap-1.5">
                    <span className="truncate">{p.name}</span>
                    {isBuiltin ? (
                      <span className="shrink-0 border border-border px-1 py-px text-[8px] font-semibold uppercase tracking-wider text-muted-foreground">
                        Built-in
                      </span>
                    ) : null}
                  </span>
                }
                subtitle={`${fileKindLabel(p.fileKind)} · ${trimProtocolPathExtension(p.slug)}${
                  p.fileSize ? ` · ${formatBytes(p.fileSize)}` : ""
                }`}
                trailing={
                  !isBuiltin ? (
                    <Button
                      size="sm"
                      variant="ghost"
                      onClick={(event) => {
                        event.stopPropagation();
                        void onDeleteGlobal(p);
                      }}
                      className="h-6 w-6 p-0 text-muted-foreground hover:text-destructive"
                      aria-label={`Delete ${p.name}`}
                      title="Delete"
                    >
                      <Trash2 className="h-3 w-3" />
                    </Button>
                  ) : null
                }
              />
            );
          })
        )
      ) : null}
    </div>
  );
}

type TreeRowProps = {
  indent: number;
  expandable: boolean;
  expanded?: boolean;
  active?: boolean;
  onToggle?: () => void;
  onClick?: () => void;
  icon?: ReactNode;
  title: ReactNode;
  subtitle?: ReactNode;
  trailing?: ReactNode;
};

function TreeRow({
  indent,
  expandable,
  expanded,
  active,
  onToggle,
  onClick,
  icon,
  title,
  subtitle,
  trailing,
}: TreeRowProps) {
  const padding = 12 + indent * 16;
  return (
    <div
      className={`flex min-w-0 items-center gap-1.5 transition-colors hover:bg-accent/20 ${
        active ? "bg-primary/10" : ""
      }`}
      style={{ paddingLeft: padding, paddingRight: 8 }}
    >
      {expandable ? (
        <button
          type="button"
          onClick={onToggle}
          className="flex h-7 w-5 shrink-0 items-center justify-center text-muted-foreground hover:text-foreground"
          aria-label={expanded ? "Collapse" : "Expand"}
        >
          {expanded ? (
            <ChevronDown className="h-3 w-3" />
          ) : (
            <ChevronRight className="h-3 w-3" />
          )}
        </button>
      ) : (
        <span className="inline-block w-5 shrink-0" />
      )}
      <button
        type="button"
        onClick={onClick}
        className="flex min-w-0 flex-1 items-center gap-2 py-1.5 text-left"
      >
        {icon}
        <div className="min-w-0 flex-1">
          <div className="truncate text-[11.5px] font-medium text-foreground">
            {title}
          </div>
          {subtitle ? (
            <div className="truncate text-[10px] text-muted-foreground">
              {subtitle}
            </div>
          ) : null}
        </div>
      </button>
      {trailing ? <div className="ml-1 shrink-0">{trailing}</div> : null}
    </div>
  );
}
