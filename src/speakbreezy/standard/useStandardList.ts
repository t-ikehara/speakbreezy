import { useCallback, useEffect, useState } from "react";
import { commands } from "@/bindings";
import { withItem, type ItemKind, type List } from "./list";

/**
 * The standard list and a way to turn its genres and items on or off. With
 * `preview` (Debug › Onboarding preview), changes are shown but not saved.
 */
export function useStandardList(preview = false) {
  const [list, setList] = useState<List | null>(null);
  const [busy, setBusy] = useState(false);
  const [failed, setFailed] = useState<string | null>(null);

  const load = useCallback(async () => {
    try {
      setList(await commands.standardList());
    } catch (e) {
      setFailed(String(e));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const set = async (kind: ItemKind, key: string, on: boolean) => {
    setFailed(null);
    if (preview) {
      setList((l) => l && withItem(l, kind, key, on));
      return;
    }
    setBusy(true);
    try {
      const result = await commands.setStandardItem(kind, key, on);
      if (result.status === "ok") setList(result.data);
      else setFailed(result.error);
    } catch (e) {
      setFailed(String(e));
    } finally {
      setBusy(false);
    }
  };

  return { list, busy, failed, set, reload: load };
}
