import { lazy, Suspense, useEffect, useRef, type ReactNode } from "react";
import { StoreProvider, useStore } from "./store";
import { PromptProvider } from "./hooks/usePrompt";
import { PasswordScreen } from "./components/layout/PasswordScreen";
import { EncryptionSetupScreen } from "./components/layout/EncryptionSetupScreen";
import { AppErrorBoundary } from "./components/layout/AppErrorBoundary";
import { TitleBar } from "./components/layout/TitleBar";
import { ModalWindowControls } from "./components/layout/ModalWindowControls";
import { UpdateBanner } from "./components/layout/UpdateBanner";
import { Toolbar } from "./components/layout/Toolbar";
import { AccountList } from "./components/accounts/AccountList";
import { ContextMenu } from "./components/menus/ContextMenu";
import { DetailSidebar } from "./components/accounts/DetailSidebar";
import { StatusBar } from "./components/layout/StatusBar";
import { QuitGuard } from "./components/layout/QuitGuard";
import { IsolationProgressOverlay } from "./components/IsolationProgressOverlay";
import { useTr } from "./i18n/text";
import { Toasts } from "./components/ui/Toasts";
import { Modal, ModalTitle } from "./components/ui/Modal";
import { ENABLE_NEXUS } from "./featureFlags";

const SettingsDialog = lazy(() => import("./components/settings/SettingsDialog").then((m) => ({ default: m.SettingsDialog })));
const ServerListDialog = lazy(() => import("./components/server-list/ServerListDialog").then((m) => ({ default: m.ServerListDialog })));
const ImportDialog = lazy(() => import("./components/dialogs/ImportDialog").then((m) => ({ default: m.ImportDialog })));
const AccountFieldsDialog = lazy(() => import("./components/dialogs/AccountFieldsDialog").then((m) => ({ default: m.AccountFieldsDialog })));
const AccountUtilsDialog = lazy(() => import("./components/dialogs/AccountUtilsDialog").then((m) => ({ default: m.AccountUtilsDialog })));
const MissingAssetsDialog = lazy(() => import("./components/dialogs/MissingAssetsDialog").then((m) => ({ default: m.MissingAssetsDialog })));
const ThemeEditorDialog = lazy(() => import("./components/dialogs/ThemeEditorDialog").then((m) => ({ default: m.ThemeEditorDialog })));
const UpdateDialog = lazy(() => import("./components/dialogs/UpdateDialog").then((m) => ({ default: m.UpdateDialog })));
const NexusDialog = ENABLE_NEXUS ? lazy(() => import("./components/dialogs/NexusDialog").then((m) => ({ default: m.NexusDialog }))) : null;
const BottingDialog = lazy(() => import("./components/dialogs/BottingDialog").then((m) => ({ default: m.BottingDialog })));
const GeneratorDialog = lazy(() => import("./components/dialogs/GeneratorDialog").then((m) => ({ default: m.GeneratorDialog })));
const AfkDialog = lazy(() => import("./components/dialogs/AfkDialog").then((m) => ({ default: m.AfkDialog })));
const VersionsDialog = lazy(() => import("./components/dialogs/VersionsDialog").then((m) => ({ default: m.VersionsDialog })));
const InstalledBrowserNoticeDialog = lazy(() => import("./components/dialogs/InstalledBrowserNoticeDialog").then((m) => ({ default: m.InstalledBrowserNoticeDialog })));
const ScriptsDialog = lazy(() => import("./components/dialogs/ScriptsDialog").then((m) => ({ default: m.ScriptsDialog })));

function OnFirstOpen({ open, children }: { open: boolean; children: ReactNode }) {
  const opened = useRef(false);
  if (open) opened.current = true;
  return opened.current ? <Suspense fallback={null}>{children}</Suspense> : null;
}

function AppContent() {
  const t = useTr();
  const store = useStore();
  const hasCheckedForUpdatesRef = useRef(false);
  const errorLower = (store.error || "").toLowerCase();
  const showCloseRobloxAction =
    errorLower.includes("failed to enable multi roblox") ||
    (errorLower.includes("multi roblox") && errorLower.includes("close all roblox process"));
  const anyModalOpen =
    !!store.browserNotice ||
    store.afkDialogOpen ||
    store.settingsOpen ||
    store.versionsDialogOpen ||
    store.serverListOpen ||
    store.importDialogOpen ||
    store.accountFieldsOpen ||
    store.accountUtilsOpen ||
    !!store.missingAssets ||
    store.themeEditorOpen ||
    store.bottingDialogOpen ||
    store.generatorDialogOpen ||
    (ENABLE_NEXUS && store.nexusOpen) ||
    store.scriptsOpen ||
    store.updateDialogOpen ||
    !!store.modal;

  useEffect(() => {
    if (!store.initialized || store.needsPassword) return;
    if (hasCheckedForUpdatesRef.current) return;
    hasCheckedForUpdatesRef.current = true;
    store.checkForUpdates();
  }, [store.checkForUpdates, store.initialized, store.needsPassword]);

  if (!store.initialized) {
    return (
      <div className="theme-app flex h-screen items-center justify-center">
        <div className="text-sm theme-muted">{t("Loading...")}</div>
      </div>
    );
  }

  if (store.needsPassword) {
    return <PasswordScreen />;
  }

  if (store.encryptionSetupOpen) {
    return <EncryptionSetupScreen />;
  }

  return (
    <div className="theme-app flex h-screen flex-col">
      <ModalWindowControls visible={anyModalOpen} />
      <TitleBar controlsHidden={anyModalOpen} />
      <UpdateBanner />
      <Toolbar />

      {store.error && (
        <div className="mx-4 mt-2 rounded-lg bg-red-500/10 border border-red-500/20 px-4 py-2 text-sm text-red-400 flex items-center justify-between animate-fade-in">
          <span className="truncate">{store.error}</span>
          <div className="ml-2 flex items-center gap-2 shrink-0">
            {showCloseRobloxAction && (
              <button
                onClick={() => store.killAllRobloxProcesses()}
                className="px-2 py-1 rounded-md bg-red-500/20 border border-red-500/30 text-red-300 hover:bg-red-500/30 transition-colors animate-pulse"
              >
                {t("Close Roblox")}
              </button>
            )}
            <button
              onClick={() => store.setError(null)}
              className="text-red-500/60 hover:text-red-400 transition-colors"
            >
              <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
                <path d="M18 6 6 18M6 6l12 12" />
              </svg>
            </button>
          </div>
        </div>
      )}

      <div className="flex flex-1 min-h-0">
        <AccountList />
        {store.sidebarOpen && <DetailSidebar />}
      </div>

      <StatusBar />

      <ContextMenu />

      <Toasts />

      <OnFirstOpen open={store.settingsOpen}>
        <SettingsDialog
          open={store.settingsOpen}
          onClose={() => store.setSettingsOpen(false)}
          onSettingsChanged={store.reloadSettings}
          onRequestEncryptionSetup={() => {
            store.setSettingsOpen(false);
            store.openEncryptionSetupFromSettings();
          }}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.serverListOpen}>
        <ServerListDialog
          open={store.serverListOpen}
          onClose={() => store.setServerListOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.importDialogOpen}>
        <ImportDialog
          open={store.importDialogOpen}
          onClose={() => store.setImportDialogOpen(false)}
          defaultTab={store.importDialogTab}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.accountFieldsOpen}>
        <AccountFieldsDialog
          open={store.accountFieldsOpen}
          onClose={() => store.setAccountFieldsOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.accountUtilsOpen}>
        <AccountUtilsDialog
          open={store.accountUtilsOpen}
          onClose={() => store.setAccountUtilsOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={!!store.missingAssets}>
        <MissingAssetsDialog />
      </OnFirstOpen>

      <OnFirstOpen open={store.themeEditorOpen}>
        <ThemeEditorDialog
          open={store.themeEditorOpen}
          onClose={() => store.setThemeEditorOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.bottingDialogOpen}>
        <BottingDialog
          open={store.bottingDialogOpen}
          onClose={() => store.setBottingDialogOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.generatorDialogOpen}>
        <GeneratorDialog
          open={store.generatorDialogOpen}
          onClose={() => store.setGeneratorDialogOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.afkDialogOpen}>
        <AfkDialog
          open={store.afkDialogOpen}
          onClose={() => store.setAfkDialogOpen(false)}
        />
      </OnFirstOpen>

      <OnFirstOpen open={store.versionsDialogOpen}>
        <VersionsDialog
          open={store.versionsDialogOpen}
          onClose={() => store.setVersionsDialogOpen(false)}
        />
      </OnFirstOpen>
      <OnFirstOpen open={!!store.browserNotice}>
        <InstalledBrowserNoticeDialog
          browserName={store.browserNotice?.browserName ?? null}
          onContinue={() => void store.resolveBrowserNotice(false)}
          onUseBundled={() => void store.resolveBrowserNotice(true)}
          onClose={() => store.setBrowserNotice(null)}
        />
      </OnFirstOpen>

      <IsolationProgressOverlay />

      {NexusDialog && (
        <OnFirstOpen open={store.nexusOpen}>
          <NexusDialog
            open={store.nexusOpen}
            onClose={() => store.setNexusOpen(false)}
          />
        </OnFirstOpen>
      )}

      <Suspense fallback={null}>
        <ScriptsDialog
          open={store.scriptsOpen}
          onClose={() => store.setScriptsOpen(false)}
        />
      </Suspense>

      <OnFirstOpen open={store.updateDialogOpen}>
        <UpdateDialog />
      </OnFirstOpen>

      <Modal
        open={!!store.modal}
        onClose={store.closeModal}
        className="theme-panel theme-border rounded-xl p-5 max-w-2xl w-full mx-4 max-h-[80vh] flex flex-col shadow-2xl"
      >
        <div className="flex items-center justify-between mb-4">
          <ModalTitle className="text-sm font-semibold text-[var(--panel-fg)]">{store.modal?.title}</ModalTitle>
          <button
            onClick={store.closeModal}
            className="theme-muted hover:opacity-100 transition-opacity"
          >
            <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2">
              <path d="M18 6 6 18M6 6l12 12" />
            </svg>
          </button>
        </div>
        <pre className="theme-input text-xs font-mono rounded-lg p-4 overflow-auto flex-1">
          {store.modal?.content}
        </pre>
      </Modal>
    </div>
  );
}

function App() {
  return (
    <AppErrorBoundary>
      <StoreProvider>
        <PromptProvider>
          <AppContent />
          <QuitGuard />
        </PromptProvider>
      </StoreProvider>
    </AppErrorBoundary>
  );
}

export default App;
