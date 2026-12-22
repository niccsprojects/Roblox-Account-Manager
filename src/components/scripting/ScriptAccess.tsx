import { useTr } from "../../i18n/text";
import { useConfirm } from "../../hooks/usePrompt";
import type { ManagedScript, ScriptPermissions } from "../../scripting/types";
import { Divider } from "../ui/Divider";
import { Toggle } from "../ui/Toggle";

interface AccessRow {
  key: keyof ScriptPermissions;
  label: string;
  description: string;
  needsTrust?: boolean;
}

const ROWS: AccessRow[] = [
  { key: "allowInvoke", label: "Run RAM commands", description: "Launch and edit accounts, control Auto Rejoin", needsTrust: true },
  { key: "allowHttp", label: "Use the internet", description: "Send and load data", needsTrust: true },
  { key: "allowWebSocket", label: "Keep a live connection", description: "Stay connected to a server", needsTrust: true },
  { key: "allowWindow", label: "See your accounts", description: "Names, status, selection and RAM's settings, no logins" },
  { key: "allowSettings", label: "Save its own values", description: "Without trust it can only read them" },
  { key: "allowModal", label: "Show messages", description: "Ask questions and show windows" },
  { key: "allowUi", label: "Show its own controls", description: "Buttons and fields next to the script" },
];

export function ScriptAccess({
  script,
  onChange,
}: {
  script: ManagedScript;
  onChange: (change: (script: ManagedScript) => Partial<ManagedScript>) => void;
}) {
  const t = useTr();
  const confirm = useConfirm();

  async function setTrusted(trusted: boolean) {
    if (
      trusted &&
      !(await confirm(t("A trusted script can use your accounts and the internet. Only trust scripts you know. Trust it?"), true))
    ) {
      return;
    }
    onChange(() => ({ trusted }));
  }

  return (
    <div className="w-[330px] px-3 py-2">
      <Toggle
        checked={script.trusted}
        onChange={(trusted) => void setTrusted(trusted)}
        label="Trust this script"
        description="Needed for commands, the internet and saving"
      />
      <Divider />
      {ROWS.map((row) => {
        const blocked = Boolean(row.needsTrust && !script.trusted);
        return (
          <Toggle
            key={row.key}
            checked={script.permissions[row.key] && !blocked}
            disabled={blocked}
            onChange={(allowed) =>
              onChange(({ permissions }) => ({ permissions: { ...permissions, [row.key]: allowed } }))
            }
            label={row.label}
            description={row.description}
          />
        );
      })}
    </div>
  );
}
