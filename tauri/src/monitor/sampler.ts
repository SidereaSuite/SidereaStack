// The readout of the machine's load (SIDEREA-259; Swift: `Monitor`): CPU, memory and the disk of the project, sampled every two seconds
// and only while it is shown and the window is visible. A window that is hidden or minimized asks for nothing, so the readout costs nothing
// then; it samples once more the moment the window comes back.

import type { Reading } from "../stack/types";

export const SAMPLE_INTERVAL_MS = 2000;

/** Starts sampling; the returned function stops it. `visible` tells whether the window is shown. */
export function startSampling(
  read: () => Promise<Reading>,
  show: (reading: Reading) => void,
  visible: () => boolean = () => typeof document === "undefined" || document.visibilityState === "visible",
  interval = SAMPLE_INTERVAL_MS,
): () => void {
  let stopped = false;
  let busy = false;
  const sample = async (): Promise<void> => {
    if (stopped || busy || !visible()) return;
    busy = true;
    try {
      const reading = await read();
      if (!stopped) show(reading);
    } catch {
      // A reading that failed is skipped; the next one tries again.
    } finally {
      busy = false;
    }
  };
  void sample();
  const timer = setInterval(() => void sample(), interval);
  const back = (): void => void sample();
  if (typeof document !== "undefined") document.addEventListener("visibilitychange", back);
  return () => {
    stopped = true;
    clearInterval(timer);
    if (typeof document !== "undefined") document.removeEventListener("visibilitychange", back);
  };
}
