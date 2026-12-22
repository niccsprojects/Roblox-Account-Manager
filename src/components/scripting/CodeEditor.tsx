import { useLayoutEffect, useRef } from "react";
import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap, type CompletionContext } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { javascript } from "@codemirror/lang-javascript";
import { HighlightStyle, bracketMatching, indentOnInput, syntaxHighlighting } from "@codemirror/language";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { Compartment, EditorState } from "@codemirror/state";
import { Decoration, EditorView, highlightActiveLine, keymap, lineNumbers } from "@codemirror/view";
import { tags } from "@lezer/highlight";
import { SCRIPT_COMMANDS, SCRIPT_FUNCTIONS } from "../../scripting/reference";

const theme = EditorView.theme(
  {
    "&": { height: "100%", fontSize: "12.5px", color: "var(--panel-fg)", backgroundColor: "transparent" },
    "&.cm-focused": { outline: "none" },
    ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.7" },
    ".cm-content": { padding: "10px 0", caretColor: "var(--panel-fg)" },
    ".cm-gutters": { backgroundColor: "transparent", color: "var(--panel-muted)", border: "none" },
    ".cm-lineNumbers .cm-gutterElement": { padding: "0 12px 0 16px" },
    ".cm-activeLine": { backgroundColor: "var(--row-hover)" },
    ".cm-cursor": { borderLeftColor: "var(--panel-fg)" },
    "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground": {
      backgroundColor: "var(--row-selected)",
    },
    ".cm-errorLine": { boxShadow: "inset 2px 0 0 #f87171" },
    ".cm-panels, .cm-tooltip": {
      backgroundColor: "var(--panel-bg)",
      color: "var(--panel-fg)",
      border: "1px solid var(--border-color)",
    },
    ".cm-tooltip": { borderRadius: "8px", overflow: "hidden" },
    ".cm-tooltip-autocomplete > ul > li[aria-selected]": {
      backgroundColor: "var(--row-selected)",
      color: "var(--panel-fg)",
    },
    ".cm-completionDetail": { color: "var(--panel-muted)", fontStyle: "normal" },
  },
  { dark: true }
);

const colors = HighlightStyle.define([
  { tag: [tags.keyword, tags.bool, tags.null], color: "var(--accent-color)" },
  { tag: [tags.string, tags.special(tags.string), tags.number], color: "#86c9a0" },
  { tag: tags.comment, color: "var(--panel-muted)", fontStyle: "italic" },
]);

function completeRam(context: CompletionContext) {
  const command = context.matchBefore(/ram\.invoke\(\s*["'][\w]*/);
  if (command) {
    return {
      from: command.from + command.text.search(/["']/) + 1,
      options: SCRIPT_COMMANDS.map((label) => ({ label, type: "text" })),
      validFor: /^\w*$/,
    };
  }
  const name = context.matchBefore(/ram[\w.]*/);
  if (!name) return null;
  return {
    from: name.from,
    options: SCRIPT_FUNCTIONS.map((entry) => ({ label: entry.name, detail: entry.description, type: "function" })),
    validFor: /^ram[\w.]*$/,
  };
}

function markLine(state: EditorState, line: number | null) {
  if (!line || line > state.doc.lines) return [];
  const mark = Decoration.line({ class: "cm-errorLine" }).range(state.doc.line(line).from);
  return EditorView.decorations.of(Decoration.set([mark]));
}

export default function CodeEditor({
  scriptId,
  value,
  errorLine,
  label,
  hint,
  onChange,
  onSave,
}: {
  scriptId: string;
  value: string;
  errorLine: number | null;
  label: string;
  hint: string;
  onChange: (value: string) => void;
  onSave: () => void;
}) {
  const parentRef = useRef<HTMLDivElement>(null);
  const viewRef = useRef<EditorView | null>(null);
  const errorRef = useRef(new Compartment());
  const handlersRef = useRef({ onChange, onSave });
  handlersRef.current = { onChange, onSave };

  useLayoutEffect(() => {
    const view = new EditorView({
      parent: parentRef.current!,
      state: EditorState.create({
        doc: value,
        extensions: [
          lineNumbers(),
          history(),
          bracketMatching(),
          closeBrackets(),
          indentOnInput(),
          highlightActiveLine(),
          highlightSelectionMatches(),
          javascript(),
          javascript().language.data.of({ autocomplete: completeRam }),
          autocompletion({ icons: false }),
          syntaxHighlighting(colors),
          theme,
          errorRef.current.of([]),
          EditorView.contentAttributes.of({ "aria-label": label, "aria-description": hint }),
          keymap.of([
            {
              key: "Mod-s",
              preventDefault: true,
              run: () => {
                handlersRef.current.onSave();
                return true;
              },
            },
            ...closeBracketsKeymap,
            ...defaultKeymap,
            ...searchKeymap,
            ...historyKeymap,
            ...completionKeymap,
            indentWithTab,
          ]),
          EditorView.updateListener.of((update) => {
            if (update.docChanged) handlersRef.current.onChange(update.state.doc.toString());
          }),
        ],
      }),
    });
    viewRef.current = view;
    return () => view.destroy();
  }, [scriptId]);

  useLayoutEffect(() => {
    const view = viewRef.current;
    if (view && view.state.doc.toString() !== value) {
      view.dispatch({ changes: { from: 0, to: view.state.doc.length, insert: value } });
    }
  }, [value]);

  useLayoutEffect(() => {
    const view = viewRef.current;
    if (!view) return;
    view.dispatch({ effects: errorRef.current.reconfigure(markLine(view.state, errorLine)) });
    if (errorLine && errorLine <= view.state.doc.lines) {
      view.dispatch({ effects: EditorView.scrollIntoView(view.state.doc.line(errorLine).from, { y: "nearest" }) });
    }
  }, [scriptId, errorLine]);

  return (
    <div
      ref={parentRef}
      className="h-full min-h-0"
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        event.stopPropagation();
      }}
    />
  );
}
