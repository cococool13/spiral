import { useEffect, useState } from "react";
import type { ModuleId } from "../boot";
import { MODULES } from "../modules/registry";
import type { ModuleBundle } from "../modules/types";

export function useModuleBundle(id: ModuleId | null): ModuleBundle | null {
  const [bundle, setBundle] = useState<ModuleBundle | null>(null);

  useEffect(() => {
    setBundle(null);
    if (!id) return;
    let live = true;
    void MODULES[id].load().then((loaded) => {
      if (live) setBundle(loaded);
    });
    return () => {
      live = false;
    };
  }, [id]);

  return bundle;
}
