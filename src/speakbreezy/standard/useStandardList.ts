import { useCallback, useEffect, useState } from "react";
import { commands } from "@/bindings";
import { withItem, type ItemKind, type List } from "./list";

/**
 * The standard list and a way to turn its genres and items on or off. With
 * `preview` (Debug › Onboarding preview), changes are shown but not saved.
 * `loadFailed` is reading the list; `saveFailed` is the last switch.
 */
export function useStandardList(preview = false) {
  const [list, setList] = useState<List | null>(null);
  const [busy, setBusy] = useState(false);
  const [loadFailed, setLoadFailed] = useState<string | null>(null);
  const [saveFailed, setSaveFailed] = useState<string | null>(null);

  const load = useCallback(async () => {
    setLoadFailed(null);
    setSaveFailed(null);
    try {
      setList(await commands.standardList());
    } catch (e) {
      setLoadFailed(String(e));
    }
  }, []);

  useEffect(() => {
    void load();
  }, [load]);

  const set = async (kind: ItemKind, key: string, on: boolean) => {
    setSaveFailed(null);
    if (preview) {
      setList((l) => l && withItem(l, kind, key, on));
      return;
    }
    setBusy(true);
    try {
      const result = await commands.setStandardItem(kind, key, on);
      if (result.status === "ok") setList(result.data);
      else setSaveFailed(result.error);
    } catch (e) {
      setSaveFailed(String(e));
    } finally {
      setBusy(false);
    }
  };

  return { list, busy, loadFailed, saveFailed, set, reload: load };
}
