import { useState } from "react";

import type { ChangeResult, ErrorMessage, Result } from "../backend/BackendClient";
import { useLayoutContract } from "../layout/contract";
import type { ChangeHandler } from "./Changes";

/**
 * The change the open dialog `dialog` makes: `send` sends it and is `busy` meanwhile. Accepted, the
 * dialog closes, the answer goes to `handleChange` and `send` gives it; blocked or an error, the
 * dialog stays open, `refusal` is the core's message until the next try, and `send` gives `null`.
 */
export function useDialogChange(dialog: string, handleChange: ChangeHandler) {
  const contract = useLayoutContract();
  const [refusal, setRefusal] = useState<string | null>(null);
  const [busy, setBusy] = useState(false);

  async function send(
    change: () => Promise<Result<ChangeResult, ErrorMessage>>,
  ): Promise<Result<ChangeResult, ErrorMessage> | null> {
    setBusy(true);
    setRefusal(null);
    try {
      const result = await change();
      if (result.status === "error") {
        setRefusal(result.error.message);
        return null;
      }
      if (result.data.status === "blocked") {
        setRefusal(result.data.message);
        return null;
      }
      contract.closeDialog(dialog);
      handleChange(result);
      return result;
    } finally {
      setBusy(false);
    }
  }

  return { busy, refusal, send };
}
