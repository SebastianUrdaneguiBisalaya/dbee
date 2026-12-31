import { Eye, EyeOff } from "lucide-react";
import { useState } from "react";

import { providerNames } from "#lib/ai";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "@dbee/ui/components/alert-dialog";
import { InputGroupButton } from "@dbee/ui/components/input-group";

import type { ConnectionId } from "../../ipc";
import { useAi } from "../../stores/ai";
import { useConnections } from "../../stores/connections";
import { useMessages } from "../../stores/locale";

/** Whether the model in use can ask to read the rows of a connection. */
export const useAnalysis = (id: ConnectionId | null) => {
  const provider = useAi((state) => state.choice?.provider);
  const allowed = useConnections(
    (state) => state.connections.find((connection) => connection.id === id)?.analysis,
  );
  return provider !== undefined && allowed === provider;
};

/** Shows the mode of a conversation. Turning analysis on explains what is sent. */
export function ModeSwitch({ connection }: { connection: ConnectionId | null }) {
  const provider = useAi((state) => state.choice?.provider);
  const setAnalysis = useConnections((state) => state.setAnalysis);
  const name = useConnections(
    (state) => state.connections.find(({ id }) => id === connection)?.name,
  );
  const analysis = useAnalysis(connection);
  const [asking, setAsking] = useState(false);
  const t = useMessages();
  const c = t.chat.analysis;
  const usable = connection !== null && provider !== undefined;

  return (
    <>
      <InputGroupButton
        role="switch"
        aria-checked={analysis}
        aria-label={c.title}
        title={analysis ? c.turnOff : c.privateHint}
        disabled={!usable}
        // A disabled control would dim the whole group.
        focusableWhenDisabled
        className="font-normal"
        variant={analysis ? "secondary" : "ghost"}
        onClick={() => {
          if (!usable) return;
          if (analysis) void setAnalysis(connection, null);
          else setAsking(true);
        }}
      >
        {analysis ? <Eye /> : <EyeOff />}
        {analysis ? c.on : c.off}
      </InputGroupButton>
      {asking && usable && (
        <AlertDialog open onOpenChange={setAsking}>
          <AlertDialogContent>
            <AlertDialogHeader>
              <AlertDialogTitle>{c.confirmTitle(name ?? "")}</AlertDialogTitle>
              <AlertDialogDescription>
                {c.confirmBody(providerNames[provider])}
              </AlertDialogDescription>
            </AlertDialogHeader>
            <ul className="flex list-disc flex-col gap-1.5 pl-5 text-sm">
              {c.points.map((point) => (
                <li key={point}>{point}</li>
              ))}
            </ul>
            <AlertDialogFooter>
              <AlertDialogCancel>{t.common.cancel}</AlertDialogCancel>
              <AlertDialogAction
                onClick={() => {
                  setAsking(false);
                  void setAnalysis(connection, provider);
                }}
              >
                {c.turnOn}
              </AlertDialogAction>
            </AlertDialogFooter>
          </AlertDialogContent>
        </AlertDialog>
      )}
    </>
  );
}
