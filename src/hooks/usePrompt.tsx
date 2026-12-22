import { useState, useCallback, createContext, useContext, useMemo } from "react";
import type { ReactNode } from "react";
import {
  AlertDialog,
  AlertDialogBackdrop,
  AlertDialogClose,
  AlertDialogContent,
  AlertDialogTitle,
  createConfirm,
} from "@ui-sdk/react/alert-dialog";
import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogTitle,
  createDialogController,
} from "@ui-sdk/react/dialog";
import { useTr } from "../i18n/text";
import { Checkbox } from "../components/ui/Checkbox";

interface ConfirmPayload {
  id: number;
  message: string;
  destructive: boolean;
  confirmLabel: string;
  cancelLabel: string;
  optOut?: { label: string; checked: boolean };
}

interface PromptPayload {
  id: number;
  message: string;
  defaultValue: string;
}

interface ConfirmWithOptOutOptions {
  destructive?: boolean;
  optOutLabel?: string;
  confirmLabel?: string;
  cancelLabel?: string;
}

interface DialogContext {
  prompt: (message: string, defaultValue?: string) => Promise<string | null>;
  confirm: (message: string, destructive?: boolean) => Promise<boolean>;
  confirmWithOptOut: (
    message: string,
    options?: ConfirmWithOptOutOptions
  ) => Promise<{ confirmed: boolean; dontShowAgain: boolean }>;
}

let seq = 0;
const ask = createConfirm<ConfirmPayload>();
const promptController = createDialogController<PromptPayload, string>();

const Ctx = createContext<DialogContext>({
  prompt: () => Promise.resolve(null),
  confirm: () => Promise.resolve(false),
  confirmWithOptOut: () =>
    Promise.resolve({ confirmed: false, dontShowAgain: false }),
});

export function usePrompt() {
  return useContext(Ctx).prompt;
}

export function useConfirm() {
  return useContext(Ctx).confirm;
}

export function useConfirmWithOptOut() {
  return useContext(Ctx).confirmWithOptOut;
}

const panelClass =
  "theme-modal-scope theme-panel theme-border fixed inset-0 m-auto h-fit bg-zinc-900 border border-zinc-800/80 rounded-xl shadow-2xl w-80 overflow-hidden";
const backdropClass = "fixed inset-0 bg-black/50 backdrop-blur-sm";
const messageClass = "text-[13px] font-normal text-zinc-300";
const cancelClass =
  "px-3.5 py-[5px] rounded-lg text-[12px] text-zinc-400 hover:text-zinc-200 hover:bg-zinc-800 transition-colors";

function primaryClass(destructive: boolean) {
  return destructive
    ? "px-3.5 py-[5px] rounded-lg text-[12px] text-zinc-100 bg-red-600 hover:bg-red-500 transition-colors"
    : "px-3.5 py-[5px] text-[12px] theme-btn !text-[var(--panel-fg)]";
}

function OptOut({ box }: { box: { label: string; checked: boolean } }) {
  const t = useTr();
  const [checked, setChecked] = useState(box.checked);
  return (
    <label className="mt-3 inline-flex items-center gap-2 text-[12px] text-zinc-400 cursor-pointer select-none">
      <Checkbox
        checked={checked}
        onChange={(next) => {
          box.checked = next;
          setChecked(next);
        }}
      />
      <span>{t(box.label)}</span>
    </label>
  );
}

function PromptForm({ payload }: { payload: PromptPayload }) {
  const t = useTr();
  const [value, setValue] = useState(payload.defaultValue);
  return (
    <form
      onSubmit={(e) => {
        e.preventDefault();
        promptController.close({ returnValue: value });
      }}
    >
      <div className="px-4 pt-4 pb-3">
        <DialogTitle className={`${messageClass} mb-3`}>{t(payload.message)}</DialogTitle>
        <input
          autoFocus
          value={value}
          onChange={(e) => setValue(e.target.value)}
          onFocus={(e) => e.currentTarget.select()}
          className="w-full px-3 py-[7px] bg-zinc-800/60 border border-zinc-700/50 rounded-lg text-[13px] text-zinc-100 placeholder-zinc-600 focus:outline-none focus:border-zinc-600 transition-colors"
        />
      </div>
      <div className="flex items-center justify-end gap-2 px-4 pb-3.5 pt-1">
        <DialogClose type="button" className={cancelClass}>
          {t("Cancel")}
        </DialogClose>
        <button type="submit" className={primaryClass(false)}>
          {t("OK")}
        </button>
      </div>
    </form>
  );
}

export function PromptProvider({ children }: { children: ReactNode }) {
  const t = useTr();

  const prompt = useCallback(async (message: string, defaultValue = "") => {
    const result = await promptController.open({ payload: { id: ++seq, message, defaultValue } });
    return typeof result.returnValue === "string" ? result.returnValue : null;
  }, []);

  const confirm = useCallback(
    (message: string, destructive = false) =>
      ask({ id: ++seq, message, destructive, confirmLabel: "Confirm", cancelLabel: "Cancel" }),
    []
  );

  const confirmWithOptOut = useCallback(
    async (message: string, options: ConfirmWithOptOutOptions = {}) => {
      const optOut = { label: options.optOutLabel || "Don't show this again", checked: false };
      const confirmed = await ask({
        id: ++seq,
        message,
        destructive: !!options.destructive,
        confirmLabel: options.confirmLabel || "Confirm",
        cancelLabel: options.cancelLabel || "Cancel",
        optOut,
      });
      return { confirmed, dontShowAgain: confirmed && optOut.checked };
    },
    []
  );

  const value = useMemo(() => ({ prompt, confirm, confirmWithOptOut }), [prompt, confirm, confirmWithOptOut]);

  return (
    <Ctx.Provider value={value}>
      {children}

      <AlertDialog controller={ask.controller}>
        <AlertDialogBackdrop className={backdropClass} />
        <AlertDialogContent<ConfirmPayload>
          className={panelClass}
          initialFocus={() => document.querySelector<HTMLElement>("[data-confirm-default]")}
        >
          {({ payload }) =>
            payload && (
              <>
                <div className={`px-4 pt-4 ${payload.optOut ? "pb-2.5" : "pb-3"}`}>
                  <AlertDialogTitle className={messageClass}>{t(payload.message)}</AlertDialogTitle>
                  {payload.optOut && <OptOut key={payload.id} box={payload.optOut} />}
                </div>
                <div className="flex items-center justify-end gap-2 px-4 pb-3.5 pt-1">
                  <AlertDialogClose className={cancelClass} data-confirm-default={payload.destructive || undefined}>{t(payload.cancelLabel)}</AlertDialogClose>
                  <AlertDialogClose
                    value="confirm"
                    className={primaryClass(payload.destructive)}
                    data-confirm-default={!payload.destructive || undefined}
                  >
                    {t(payload.confirmLabel)}
                  </AlertDialogClose>
                </div>
              </>
            )
          }
        </AlertDialogContent>
      </AlertDialog>

      <Dialog controller={promptController}>
        <DialogBackdrop className={backdropClass} />
        <DialogContent<PromptPayload> className={panelClass}>
          {({ payload }) => payload && <PromptForm key={payload.id} payload={payload} />}
        </DialogContent>
      </Dialog>
    </Ctx.Provider>
  );
}
