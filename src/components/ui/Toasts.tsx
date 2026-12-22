import { Toast, ToastRegion, ToastTitle, toast } from "@ui-sdk/react/toast";
import { useTr } from "../../i18n/text";

export function showToast(message: string, error: boolean) {
  if (error) toast.error(message);
  else toast(message);
}

export function Toasts() {
  const t = useTr();
  return (
    <ToastRegion
      aria-label={t("Notifications")}
      expanded
      className="fixed bottom-10 right-4 top-auto left-auto m-0 p-0 border-0 bg-transparent overflow-visible"
    >
      {() => (
        <Toast className="theme-panel theme-border border backdrop-blur-lg px-4 py-2 rounded-lg text-xs shadow-xl">
          <ToastTitle />
        </Toast>
      )}
    </ToastRegion>
  );
}
