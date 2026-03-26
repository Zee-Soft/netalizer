import { Binary, ChevronRight } from "lucide-react";
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { SignalEntry } from "@/features/analysis/components/expression-dialog/signal-catalog";

const TOKEN_RE = /[a-zA-Z0-9_.]/;
const CARET_MEASURE_PROPS = [
  "boxSizing",
  "width",
  "fontFamily",
  "fontSize",
  "fontWeight",
  "fontStyle",
  "letterSpacing",
  "textTransform",
  "textIndent",
  "textDecoration",
  "paddingTop",
  "paddingRight",
  "paddingBottom",
  "paddingLeft",
  "borderTopWidth",
  "borderRightWidth",
  "borderBottomWidth",
  "borderLeftWidth",
  "lineHeight",
  "whiteSpace",
  "overflowWrap",
  "wordBreak",
  "tabSize",
] as const;

type OperatorSnippet = {
  label: string;
  insertText: string;
  caretOffset?: number;
};

const OPERATOR_SNIPPETS: OperatorSnippet[] = [
  { label: "!", insertText: "!" },
  { label: "+", insertText: " + " },
  { label: "-", insertText: " - " },
  { label: "*", insertText: " * " },
  { label: "/", insertText: " / " },
  { label: "%", insertText: " % " },
  { label: "**", insertText: " ** " },
  { label: "&&", insertText: " && " },
  { label: "||", insertText: " || " },
  { label: "==", insertText: " == " },
  { label: "!=", insertText: " != " },
  { label: ">", insertText: " > " },
  { label: "<", insertText: " < " },
  { label: ">=", insertText: " >= " },
  { label: "<=", insertText: " <= " },
  { label: "( )", insertText: "()", caretOffset: 1 },
] as const;

type DropdownPosition = {
  top: number;
  left: number;
  width: number;
};

function getTokenAtCursor(text: string, cursor: number) {
  let start = cursor;
  let end = cursor;
  while (start > 0 && TOKEN_RE.test(text[start - 1])) start--;
  while (end < text.length && TOKEN_RE.test(text[end])) end++;
  return { token: text.slice(start, end), start, end };
}

function clamp(value: number, min: number, max: number) {
  return Math.min(Math.max(value, min), max);
}

function measureCaret(textarea: HTMLTextAreaElement, cursor: number) {
  const computed = window.getComputedStyle(textarea);
  const mirror = document.createElement("div");

  for (const property of CARET_MEASURE_PROPS) {
    mirror.style[property] = computed[property];
  }

  mirror.style.position = "absolute";
  mirror.style.visibility = "hidden";
  mirror.style.pointerEvents = "none";
  mirror.style.left = "-9999px";
  mirror.style.top = "0";
  mirror.style.whiteSpace = "pre-wrap";
  mirror.style.overflowWrap = "break-word";

  mirror.textContent = textarea.value.slice(0, cursor);
  const marker = document.createElement("span");
  marker.textContent = textarea.value.slice(cursor, cursor + 1) || "\u200b";
  mirror.appendChild(marker);
  document.body.appendChild(mirror);

  const lineHeight = Number.parseFloat(computed.lineHeight) || Number.parseFloat(computed.fontSize) * 1.4;
  const position = {
    left: marker.offsetLeft,
    top: marker.offsetTop,
    lineHeight,
  };

  document.body.removeChild(mirror);
  return position;
}

function scoreSuggestion(signal: SignalEntry, query: string) {
  const lowerPath = signal.path.toLowerCase();
  const lowerQuery = query.toLowerCase();
  if (!lowerQuery) return signal.count;

  const exactIndex = lowerPath.indexOf(lowerQuery);
  if (exactIndex === -1) return -1;

  let score = Math.max(0, 180 - exactIndex * 4);
  if (lowerPath === lowerQuery) score += 400;
  if (lowerPath.startsWith(lowerQuery)) score += 220;
  if (signal.protocol.toLowerCase() === lowerQuery) score += 140;
  if (lowerPath.split(".").some((segment) => segment.startsWith(lowerQuery))) score += 80;
  score += Math.min(signal.count, 25);
  return score;
}

function highlightMatch(text: string, query: string) {
  if (!query) return text;
  const lowerText = text.toLowerCase();
  const lowerQuery = query.toLowerCase();
  const matchIndex = lowerText.indexOf(lowerQuery);
  if (matchIndex === -1) return text;

  return (
    <>
      {text.slice(0, matchIndex)}
      <span className="rounded bg-primary/18 px-0.5 text-foreground">
        {text.slice(matchIndex, matchIndex + query.length)}
      </span>
      {text.slice(matchIndex + query.length)}
    </>
  );
}

interface ManualExpressionEditorProps {
  value: string;
  signals: SignalEntry[];
  onChange: (value: string) => void;
  placeholder?: string;
  validationState?: "idle" | "validating" | "invalid" | "valid";
  validationMessage?: string | null;
}

interface ExpressionSyntaxHelpButtonProps {
  validationMessage?: string | null;
  validationState?: "idle" | "validating" | "invalid" | "valid";
}

export function ExpressionSyntaxHelpButton({
  validationMessage = null,
  validationState = "idle",
}: Readonly<ExpressionSyntaxHelpButtonProps>) {
  const hasValidationError = validationState === "invalid";

  return (
    <div className="group relative">
      <button
        type="button"
        className={`inline-flex h-6 w-6 items-center justify-center rounded-full border bg-background/55 text-[11px] font-semibold transition-colors focus-visible:outline-none ${
          hasValidationError
            ? "border-destructive/60 text-destructive hover:border-destructive hover:text-destructive focus-visible:border-destructive"
            : "border-border text-muted-foreground hover:border-primary/25 hover:text-foreground focus-visible:border-primary/30 focus-visible:text-foreground"
        }`}
        aria-label="Expression syntax help"
      >
        !
      </button>
      <div className={`pointer-events-none absolute right-0 top-full z-40 mt-2 w-[320px] rounded-xl border p-3 opacity-0 shadow-2xl transition-opacity duration-150 group-hover:opacity-100 group-focus-within:opacity-100 ${
        hasValidationError
          ? "border-destructive/50 bg-destructive/10"
          : "border-border/90 bg-card/96"
      }`}>
        <div className={`text-[10px] font-semibold uppercase tracking-[0.16em] ${
          hasValidationError ? "text-destructive" : "text-muted-foreground"
        }`}>
          {hasValidationError ? "Hint · Invalid" : "Hint"}
        </div>
        <div className="mt-2 space-y-2">
          {hasValidationError && validationMessage ? (
            <div className="rounded-lg border border-destructive/40 bg-destructive/10 px-2.5 py-2 text-[11px] text-destructive">
              {validationMessage}
            </div>
          ) : null}
          <div className="space-y-1.5 text-[11px] text-muted-foreground">
            <p>
              Expression syntax: +, -, *, /, %, **, ==, !=, &&, ||, &gt;, &lt;, hex like 0x0800, paths like ipv4.protocol.
            </p>
            <p>
              Use field paths and operators together, for example <span className="font-mono text-foreground">udp.length * 8</span> or <span className="font-mono text-foreground">udp.dst_port == 67 && ipv4.protocol == 17</span>.
            </p>
            <p>
              Value expressions should return a number. Filter expressions should return <span className="font-mono text-foreground">true</span> or <span className="font-mono text-foreground">false</span>.
            </p>
          </div>
          <div className="flex flex-wrap items-center gap-2 text-[10px] text-muted-foreground">
            <span className="rounded border border-border bg-background/55 px-1.5 py-0.5 font-mono text-foreground">Tab</span>
            <span>accept</span>
            <span className="rounded border border-border bg-background/55 px-1.5 py-0.5 font-mono text-foreground">Esc</span>
            <span>dismiss</span>
          </div>
        </div>
      </div>
    </div>
  );
}

export function ManualExpressionEditor({
  value,
  signals,
  onChange,
  placeholder = "udp.dst_port == 30490 && someip.service_id == 0x1234",
  validationState = "idle",
  validationMessage = null,
}: Readonly<ManualExpressionEditorProps>) {
  const containerRef = useRef<HTMLDivElement | null>(null);
  const textareaRef = useRef<HTMLTextAreaElement | null>(null);
  const suggestionsRef = useRef<HTMLDivElement | null>(null);
  const [cursorPos, setCursorPos] = useState(0);
  const [suggestionIndex, setSuggestionIndex] = useState(0);
  const [suggestionsOpen, setSuggestionsOpen] = useState(false);
  const [dropdownPosition, setDropdownPosition] = useState<DropdownPosition | null>(null);
  const [isFocused, setIsFocused] = useState(false);

  const activeToken = useMemo(() => getTokenAtCursor(value, cursorPos).token, [cursorPos, value]);
  const popularSignals = useMemo(
    () =>
      [...signals]
        .sort(
          (left, right) =>
            (right.lastSeenOrder ?? -1) - (left.lastSeenOrder ?? -1) ||
            right.count - left.count ||
            left.path.localeCompare(right.path),
        )
        .slice(0, 6),
    [signals],
  );
  const hasValidationError = validationState === "invalid";

  const autocompleteSuggestions = useMemo(() => {
    if (!suggestionsOpen) return [];
    const query = activeToken.trim();
    if (query.length < 1) return [];
    return signals
      .map((signal) => ({ signal, score: scoreSuggestion(signal, query) }))
      .filter((entry) => entry.score >= 0 && entry.signal.path !== query)
      .sort(
        (left, right) =>
          right.score - left.score ||
          right.signal.count - left.signal.count ||
          left.signal.path.localeCompare(right.signal.path),
      )
      .map((entry) => entry.signal)
      .slice(0, 12);
  }, [activeToken, signals, suggestionsOpen]);

  const hasExactSignalMatch = useMemo(() => {
    const query = activeToken.trim().toLowerCase();
    if (query.length < 1) return false;
    return signals.some((signal) => signal.path.toLowerCase() === query);
  }, [activeToken, signals]);

  const updateDropdownPosition = useCallback(() => {
    const textarea = textareaRef.current;
    const container = containerRef.current;
    if (!textarea || !container || !suggestionsOpen) {
      setDropdownPosition(null);
      return;
    }

    const caret = measureCaret(textarea, textarea.selectionStart);
    const textareaRect = textarea.getBoundingClientRect();
    const containerRect = container.getBoundingClientRect();
    const width = clamp(textareaRect.width * 0.58, 300, 460);
    const left = clamp(
      caret.left - textarea.scrollLeft + 14,
      8,
      Math.max(8, textareaRect.width - width - 8),
    );
    const preferredTop = caret.top - textarea.scrollTop + caret.lineHeight + 12;
    const preferredAbove = caret.top - textarea.scrollTop - 220;
    const top = preferredTop + 220 > textarea.clientHeight && preferredAbove > 8
      ? preferredAbove
      : preferredTop;

    setDropdownPosition({
      top: top + (textareaRect.top - containerRect.top),
      left: left + (textareaRect.left - containerRect.left),
      width,
    });
  }, [suggestionsOpen]);

  const syncCursorAndSuggestions = useCallback((textarea: HTMLTextAreaElement) => {
    const position = textarea.selectionStart;
    setCursorPos(position);
    const { token } = getTokenAtCursor(textarea.value, position);
    if (token.length >= 1) {
      setSuggestionsOpen(true);
      setSuggestionIndex(0);
    } else {
      setSuggestionsOpen(false);
    }
  }, []);

  const replaceSelection = useCallback(
    (insertText: string, caretOffset = insertText.length) => {
      const textarea = textareaRef.current;
      if (!textarea) return;

      const selectionStart = textarea.selectionStart;
      const selectionEnd = textarea.selectionEnd;
      const nextValue =
        value.slice(0, selectionStart) + insertText + value.slice(selectionEnd);
      const nextCaret = selectionStart + caretOffset;

      onChange(nextValue);
      setCursorPos(nextCaret);
      setSuggestionsOpen(false);

      requestAnimationFrame(() => {
        const nextTextarea = textareaRef.current;
        if (!nextTextarea) return;
        nextTextarea.focus();
        nextTextarea.setSelectionRange(nextCaret, nextCaret);
      });
    },
    [onChange, value],
  );

  const acceptSuggestion = useCallback(
    (signalPath: string) => {
      const { start, end } = getTokenAtCursor(value, cursorPos);
      const newText = value.slice(0, start) + signalPath + value.slice(end);
      const newCaret = start + signalPath.length;
      onChange(newText);
      setSuggestionsOpen(false);

      requestAnimationFrame(() => {
        const textarea = textareaRef.current;
        if (!textarea) return;
        textarea.focus();
        textarea.setSelectionRange(newCaret, newCaret);
      });
    },
    [cursorPos, onChange, value],
  );

  useLayoutEffect(() => {
    if (!suggestionsOpen) {
      setDropdownPosition(null);
      return;
    }

    updateDropdownPosition();
  }, [cursorPos, suggestionsOpen, updateDropdownPosition, value]);

  useEffect(() => {
    if (!suggestionsOpen) return;

    function handleClickOutside(event: MouseEvent) {
      const textarea = textareaRef.current;
      const suggestions = suggestionsRef.current;
      if (
        textarea &&
        !textarea.contains(event.target as Node) &&
        suggestions &&
        !suggestions.contains(event.target as Node)
      ) {
        setSuggestionsOpen(false);
      }
    }

    document.addEventListener("mousedown", handleClickOutside);
    return () => document.removeEventListener("mousedown", handleClickOutside);
  }, [suggestionsOpen]);

  useEffect(() => {
    if (!suggestionsOpen) return;

    const textarea = textareaRef.current;
    if (!textarea) return;

    const handleScroll = () => updateDropdownPosition();
    const handleResize = () => updateDropdownPosition();

    textarea.addEventListener("scroll", handleScroll);
    window.addEventListener("resize", handleResize);
    return () => {
      textarea.removeEventListener("scroll", handleScroll);
      window.removeEventListener("resize", handleResize);
    };
  }, [suggestionsOpen, updateDropdownPosition]);

  return (
    <div className="space-y-3">
      <div className="rounded-xl border border-border bg-card p-2">
        <div ref={containerRef} className="relative">
          <textarea
            ref={textareaRef}
            placeholder={placeholder}
            value={value}
            onChange={(event) => {
              onChange(event.target.value);
              syncCursorAndSuggestions(event.target);
            }}
            onClick={(event) =>
              syncCursorAndSuggestions(event.target as HTMLTextAreaElement)
            }
            onFocus={(event) => {
              setIsFocused(true);
              syncCursorAndSuggestions(event.target);
            }}
            onBlur={() => setIsFocused(false)}
            onKeyDown={(event) => {
              if (!suggestionsOpen || autocompleteSuggestions.length === 0) return;
              if (event.key === "ArrowDown") {
                event.preventDefault();
                setSuggestionIndex((index) =>
                  index < autocompleteSuggestions.length - 1 ? index + 1 : 0,
                );
              } else if (event.key === "ArrowUp") {
                event.preventDefault();
                setSuggestionIndex((index) =>
                  index > 0 ? index - 1 : autocompleteSuggestions.length - 1,
                );
              } else if (event.key === "Enter" || event.key === "Tab") {
                event.preventDefault();
                acceptSuggestion(autocompleteSuggestions[suggestionIndex].path);
              } else if (event.key === "Escape") {
                event.preventDefault();
                setSuggestionsOpen(false);
              }
            }}
            aria-invalid={hasValidationError}
            className={`min-h-36 w-full resize-y rounded-xl border bg-background px-3 py-3 font-mono text-xs leading-6 text-foreground placeholder:text-muted-foreground/50 outline-none transition-colors ${
              hasValidationError
                ? "border-destructive/70 focus:border-destructive"
                : "border-border focus:border-primary/40"
            }`}
          />

        {suggestionsOpen && autocompleteSuggestions.length > 0 && dropdownPosition && (
          <div
            ref={suggestionsRef}
            className="absolute z-50 overflow-hidden rounded-xl border border-border bg-popover shadow-xl"
            style={{
              top: dropdownPosition.top,
              left: dropdownPosition.left,
              width: dropdownPosition.width,
            }}
          >
            <div className="flex items-center justify-between border-b border-border bg-muted/30 px-3 py-2">
              <div className="flex items-center gap-2 text-[10px] font-medium uppercase tracking-[0.14em] text-muted-foreground">
                <Binary className="h-3 w-3 text-primary" />
                Suggestions
              </div>
              <div className="text-[10px] text-muted-foreground">
                <span className="font-mono text-foreground">Enter</span> accept
              </div>
            </div>
            <div className="max-h-64 overflow-y-auto p-1">
            {autocompleteSuggestions.map((signal, index) => (
              <button
                key={signal.path}
                type="button"
                onMouseDown={(event) => {
                  event.preventDefault();
                  acceptSuggestion(signal.path);
                }}
                className={`flex w-full items-center gap-2 rounded-lg border px-2.5 py-2 text-left transition-colors ${
                  index === suggestionIndex
                    ? "border-primary/25 bg-primary/8 text-foreground"
                    : "border-transparent text-muted-foreground hover:border-border hover:bg-accent/40 hover:text-foreground"
                }`}
              >
                <span className="min-w-0 flex-1 truncate font-mono text-xs text-foreground">
                  {highlightMatch(signal.path, activeToken)}
                </span>
                <span className="shrink-0 rounded-full border border-border bg-background px-1.5 py-0.5 text-[9px] uppercase tracking-[0.12em] text-muted-foreground">
                  {signal.protocol}
                </span>
                <ChevronRight className="mt-0.5 h-3.5 w-3.5 shrink-0 text-muted-foreground/60" />
              </button>
            ))}
            </div>
          </div>
        )}

        {suggestionsOpen && autocompleteSuggestions.length === 0 && activeToken.trim() && dropdownPosition && !hasExactSignalMatch ? (
          <div
            ref={suggestionsRef}
            className="absolute z-50 rounded-xl border border-border bg-popover px-4 py-3 shadow-xl"
            style={{
              top: dropdownPosition.top,
              left: dropdownPosition.left,
              width: dropdownPosition.width,
            }}
          >
            <div className="flex items-center gap-2 text-xs font-medium text-foreground">
              <Binary className="h-3.5 w-3.5 text-muted-foreground" />
              No matching fields
            </div>
            <div className="mt-1 text-[11px] leading-5 text-muted-foreground">
              Try a protocol prefix like <span className="font-mono text-foreground">udp</span>, <span className="font-mono text-foreground">ipv4</span>, or <span className="font-mono text-foreground">someip</span>.
            </div>
          </div>
        ) : null}
        </div>
        {validationMessage ? (
          <div className={`mt-2 px-1 text-[11px] ${hasValidationError ? "text-destructive" : "text-muted-foreground"}`}>
            {validationMessage}
          </div>
        ) : null}
        {isFocused ? (
          <div className="mt-3 space-y-2 border-t border-border pt-3">
            <div className="flex flex-wrap items-center gap-1.5">
              {OPERATOR_SNIPPETS.map((snippet) => (
                <button
                  key={snippet.label}
                  type="button"
                  onMouseDown={(event) => {
                    event.preventDefault();
                    replaceSelection(snippet.insertText, snippet.caretOffset ?? snippet.insertText.length);
                  }}
                  className="inline-flex h-7 shrink-0 items-center rounded-lg border border-border bg-background px-2.5 font-mono text-[11px] text-muted-foreground transition-colors hover:border-primary/25 hover:text-foreground"
                >
                  {snippet.label}
                </button>
              ))}
            </div>
            <div className="flex flex-wrap items-center gap-1.5">
              {popularSignals.map((signal) => (
                <button
                  key={signal.path}
                  type="button"
                  onMouseDown={(event) => {
                    event.preventDefault();
                    replaceSelection(signal.path);
                  }}
                  className="inline-flex h-6 shrink-0 items-center rounded-full border border-border bg-background px-2.5 font-mono text-[10px] text-muted-foreground transition-colors hover:border-primary/25 hover:text-foreground"
                >
                  {signal.path}
                </button>
              ))}
            </div>
            {validationState === "validating" || hasValidationError ? (
              <div className="flex items-center justify-end gap-2 px-1">
                {validationState === "validating" ? (
                  <span className="text-[10px] font-medium uppercase tracking-[0.14em] text-muted-foreground">
                    Checking...
                  </span>
                ) : null}
                {hasValidationError ? (
                  <span className="text-[10px] font-medium uppercase tracking-[0.14em] text-destructive">
                    Invalid
                  </span>
                ) : null}
              </div>
            ) : null}
          </div>
        ) : null}
      </div>
    </div>
  );
}