import type { ReactNode } from "react";
import {
  Dialog,
  DialogBackdrop,
  DialogClose,
  DialogContent,
  DialogTitle,
  type DialogInitialFocus,
} from "@ui-sdk/react/dialog";

interface ModalProps {
  open: boolean;
  onClose: () => void;
  children: ReactNode;
  className?: string;
  backdropClassName?: string;
  initialFocus?: DialogInitialFocus;
  dismissible?: boolean;
}

export function Modal({
  open,
  onClose,
  children,
  className = "",
  backdropClassName = "bg-black/60 backdrop-blur-sm",
  initialFocus,
  dismissible,
}: ModalProps) {
  return (
    <Dialog
      open={open}
      dismissible={dismissible}
      onOpenChange={(next) => {
        if (!next) onClose();
      }}
    >
      <DialogBackdrop className={`fixed inset-0 ${backdropClassName}`} />
      <DialogContent
        initialFocus={initialFocus}
        className="fixed inset-0 flex items-center justify-center outline-none"
        onClick={(e) => {
          if (e.target === e.currentTarget && dismissible !== false) onClose();
        }}
      >
        <div className={className}>{children}</div>
      </DialogContent>
    </Dialog>
  );
}

export { DialogTitle as ModalTitle, DialogClose as ModalClose };
